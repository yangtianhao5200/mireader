//! Aeris UI device pages, router transitions, dialogs and component animations.

use core::{
    ffi::{c_void, CStr},
    ptr::{addr_of_mut, null_mut},
};

use aeris_ui::{
    device::{
        anim, assets,
        cards::{
            self as card_ui, CardOptions, Choice, JumpCardOptions, JumpIndicator,
            StatusCardOptions, StatusKind,
        },
        confirmation_overlay, dialog, display_profile,
        header::{HeaderBar, HeaderOptions, HeaderStyle, RouteTitle},
        lv::{self, Font, Obj},
        page::{self, ButtonOptions, ButtonStyle},
        progress_bar::{ProgressBar, ProgressBarOptions},
        router::{Route, RouteError, RouteLayers, RouteMode, Router, SwipeBack, SystemRoutes},
        stepped_slider::SteppedSlider,
        text_block::{self, TextBlockOptions, TextBlockStyle},
    },
    geometry::Rect,
    theme::Color,
};
use canopus_target_private::*;

use crate::{
    app::{self, app},
    layout,
    model::{copy_cstr, FixedStr},
};

const ROUTE_HOME: u16 = 0;
const ROUTE_LIBRARY: u16 = 1;
const ROUTE_READER: u16 = 2;
const ROUTE_TRANSFER: u16 = 3;
const ROUTE_SETTINGS: u16 = 4;

const CARD_W: i32 = 328;
const CARD_H: i32 = 98;
const CARD_PITCH: i32 = 106;
const STATUS_H: i32 = card_ui::STATUS_CARD_HEIGHT;
const LIB_WINDOW: usize = layout::LIBRARY_WINDOW;
const LIB_ROW_PITCH: i32 = layout::LIBRARY_ROW_PITCH;
const LIB_SCROLL_Y: i32 = layout::LIBRARY_TOP;
const LIB_SCROLL_H: i32 = layout::LIBRARY_HEIGHT;
// LVGL v9: LV_COORD_SET_SPEC(LV_COORD_MAX), with 32-bit coordinates.
// Native wrap + content height lets the firmware font measure its own lines.
const LV_SIZE_CONTENT: i32 = 0x3fff_ffff;
const READER_TEXT_W: i32 = layout::READER_TEXT_WIDTH;

pub static mut ROUTER: Router<5> = Router::new();

static mut CURRENT_ROUTE: u16 = 0xffff;
static mut ACTIVE_ROOT: Obj = null_mut();
static mut ACTIVE_OVERLAY: Obj = null_mut();
static mut TICKER: Obj = null_mut();
static mut FEEDBACK_TIMER: Obj = null_mut();
static mut LIB_UPDATING: bool = false;
static mut LIB_REBUILDING: bool = false;

#[derive(Copy, Clone)]
struct Feedback {
    style: confirmation_overlay::Style,
    title: &'static CStr,
    desc: Option<&'static CStr>,
}

static mut PENDING_FEEDBACK: Option<Feedback> = None;

fn router() -> &'static mut Router<5> {
    unsafe { &mut *addr_of_mut!(ROUTER) }
}

fn current_route(route: u16) {
    unsafe { CURRENT_ROUTE = route };
}

fn active_layers(layers: RouteLayers) {
    unsafe {
        ACTIVE_ROOT = layers.root;
        ACTIVE_OVERLAY = layers.overlay;
    }
}

fn cbytes<const N: usize>(text: &str) -> [u8; N] {
    let mut out = [0u8; N];
    copy_cstr(text, &mut out);
    out
}

impl From<layout::Area> for Rect {
    fn from(a: layout::Area) -> Self {
        Rect::new(a.x, a.y, a.w, a.h)
    }
}

fn push_route(route: Route) {
    if let Err(error) = router().push(route, RouteMode::Custom(SwipeBack::Interactive)) {
        if error != RouteError::Busy {
            overlay_feedback(
                confirmation_overlay::Style::Error,
                c"暂时无法打开",
                Some(c"请返回后重试。"),
            );
        }
    }
}

// ---- Overlay feedback ---------------------------------------------------

fn show_overlay_direct(fb: Feedback) {
    let (root, overlay) = unsafe { (ACTIVE_ROOT, ACTIVE_OVERLAY) };
    if root.is_null() || overlay.is_null() {
        return;
    }
    let options = confirmation_overlay::Options {
        description: fb.desc,
        first_stage_ms: 420,
        first_stage_tap: confirmation_overlay::FirstStageTap::Dismiss,
        timeout_ms: Some(3200),
    };
    let _ = unsafe {
        confirmation_overlay::show_with_options_in_layer(
            root,
            overlay,
            display_profile().viewport,
            fb.style,
            None,
            fb.title,
            options,
        )
    };
}

extern "C" fn feedback_timer_cb(_timer: Obj) {
    unsafe {
        if !FEEDBACK_TIMER.is_null() {
            lvx_timer_delete(FEEDBACK_TIMER);
            FEEDBACK_TIMER = null_mut();
        }
    }
    let pending = unsafe { (*addr_of_mut!(PENDING_FEEDBACK)).take() };
    if let Some(fb) = pending {
        show_overlay_direct(fb);
    }
}

fn cancel_feedback_timer() {
    unsafe {
        if !FEEDBACK_TIMER.is_null() {
            lvx_timer_delete(FEEDBACK_TIMER);
            FEEDBACK_TIMER = null_mut();
        }
        *addr_of_mut!(PENDING_FEEDBACK) = None;
    }
}

fn queue_feedback(
    style: confirmation_overlay::Style,
    title: &'static CStr,
    desc: Option<&'static CStr>,
    delay_ms: u32,
) {
    cancel_feedback_timer();
    let fb = Feedback { style, title, desc };
    if delay_ms == 0 {
        show_overlay_direct(fb);
        return;
    }
    unsafe {
        *addr_of_mut!(PENDING_FEEDBACK) = Some(fb);
        FEEDBACK_TIMER = lvx_timer_create(feedback_timer_cb, delay_ms, null_mut());
        if FEEDBACK_TIMER.is_null() {
            *addr_of_mut!(PENDING_FEEDBACK) = None;
            show_overlay_direct(fb);
        }
    }
}

fn overlay_feedback(
    style: confirmation_overlay::Style,
    title: &'static CStr,
    desc: Option<&'static CStr>,
) {
    if dialog::confirming() {
        queue_feedback(style, title, desc, 320);
    } else {
        show_overlay_direct(Feedback { style, title, desc });
    }
}

fn close_route_feedback(layers: RouteLayers) {
    cancel_feedback_timer();
    confirmation_overlay::hide(layers.root);
}

// ---- Animation ticker ---------------------------------------------------

fn stop_ticker() {
    unsafe {
        if !TICKER.is_null() {
            lvx_timer_delete(TICKER);
            TICKER = null_mut();
        }
    }
}

fn ensure_ticker() {
    unsafe {
        if TICKER.is_null() {
            TICKER = lvx_timer_create(tick_cb, 16, null_mut());
        }
    }
}

extern "C" fn tick_cb(_timer: Obj) {
    let now = anim::now_ms();
    let mut moving = false;
    if let Some(s) = settings_state() {
        if let Some(choice) = s.wake_choice.as_mut() {
            moving |= choice.draw(now);
        }
        if let Some(choice) = s.haptic_choice.as_mut() {
            moving |= choice.draw(now);
        }
        if let Some(slider) = s.slider.as_mut() {
            moving |= slider.draw(now);
        }
    }
    if !moving {
        stop_ticker();
    }
}

// ---- Route state structs ------------------------------------------------

struct HomeState {
    scroll: Obj,
    header: HeaderBar,
    status_card: Obj,
    jump_cards: [Obj; 3],
    jumps_built: bool,
    status_key: FixedStr<64>,
}

struct ReaderState {
    scroll: Obj,
    label: Obj,
    progress: Option<ProgressBar>,
    prev_btn: Obj,
    next_btn: Obj,
}

struct TransferState {
    scroll: Obj,
    header: HeaderBar,
    objects: [Obj; 8],
    object_count: usize,
    progress: Option<ProgressBar>,
    info_label: Obj,
    dirty: bool,
    rendered: bool,
    rendered_key: u64,
}

struct SettingsState {
    wake_choice: Option<Choice>,
    haptic_choice: Option<Choice>,
    slider: Option<SteppedSlider>,
    brightness_label: Obj,
}

struct LibraryState {
    layers: RouteLayers,
    scroll: Obj,
    toolbar: [Obj; 3],
    manage_done: Obj,
    rows: [Obj; LIB_WINDOW],
    row_indices: [usize; LIB_WINDOW],
    row_count: usize,
    row_managing: bool,
    spacer: Obj,
    empty: Obj,
    retry: Obj,
    path_label: Obj,
    offset: i32,
}

static mut HOME: Option<HomeState> = None;
static mut READER: Option<ReaderState> = None;
static mut TRANSFER: Option<TransferState> = None;
static mut SETTINGS: Option<SettingsState> = None;
static mut LIBRARY: Option<LibraryState> = None;

fn home_state() -> Option<&'static mut HomeState> {
    unsafe { (*addr_of_mut!(HOME)).as_mut() }
}
fn reader_state() -> Option<&'static mut ReaderState> {
    unsafe { (*addr_of_mut!(READER)).as_mut() }
}
fn transfer_state() -> Option<&'static mut TransferState> {
    unsafe { (*addr_of_mut!(TRANSFER)).as_mut() }
}
fn settings_state() -> Option<&'static mut SettingsState> {
    unsafe { (*addr_of_mut!(SETTINGS)).as_mut() }
}
fn library_state() -> Option<&'static mut LibraryState> {
    unsafe { (*addr_of_mut!(LIBRARY)).as_mut() }
}

// ---- Router callbacks ---------------------------------------------------

extern "C" fn go_back(_event: Obj) {
    let _ = router().pop();
}

extern "C" fn open_library_cb(_event: Obj) {
    app::prepare_library();
    push_route(LIBRARY_ROUTE);
}

extern "C" fn open_transfer_cb(_event: Obj) {
    push_route(TRANSFER_ROUTE);
}

extern "C" fn open_settings_cb(_event: Obj) {
    push_route(SETTINGS_ROUTE);
}

extern "C" fn home_continue_cb(_event: Obj) {
    if app::open_last_book().is_ok() {
        push_route(READER_ROUTE);
    } else {
        overlay_feedback(
            confirmation_overlay::Style::Error,
            c"无法打开书籍",
            Some(c"请检查文件是否存在，或编码是否为有效 UTF-8。"),
        );
    }
}

// ---- Home ---------------------------------------------------------------

fn home_status_key() -> FixedStr<64> {
    let a = app();
    let mut key = FixedStr::<64>::new();
    if !a.last_book.is_empty() {
        key.set(app::base_name(a.last_book.as_str()));
    }
    key
}

/// Updates only what changed on Home. The three jump cards are built once,
/// and the status card is replaced only when the last-book name changes.
/// Scroll offset stays owned by the native scroll container while the route
/// is paused under a child page, so returning never jumps back to the top.
unsafe fn render_home_cards() {
    let key = home_status_key();
    let Some(h) = home_state() else { return };
    let y = 4 + h.header.content_top();
    let has_last = !key.is_empty();

    if h.status_card.is_null() || h.status_key.as_str() != key.as_str() {
        if !h.status_card.is_null() {
            unsafe { lvx_object_delete(h.status_card) };
            h.status_card = null_mut();
        }
        let mut title = FixedStr::<32>::new();
        let mut subtitle = FixedStr::<96>::new();
        if has_last {
            title.set("继续阅读");
            subtitle.set(key.as_str());
        } else {
            title.set("欢迎使用墨阅");
            subtitle.set("从书库选一本 TXT 开始阅读");
        }
        let card = unsafe {
            card_ui::status_card_with_options(
                h.scroll,
                y,
                title.as_str(),
                subtitle.as_str(),
                StatusCardOptions {
                    kind: if has_last {
                        StatusKind::Success
                    } else {
                        StatusKind::Warning
                    },
                    show_subtitle: true,
                    show_disclosure_indicator: has_last,
                },
            )
        };
        if !card.is_null() {
            if has_last {
                unsafe {
                    lvx_object_add_flag(card, lv::CLICKABLE);
                    lv::bind(card, home_continue_cb, 0);
                }
            } else {
                unsafe { lvx_object_clear_flag(card, lv::CLICKABLE) };
            }
        }
        h.status_card = card;
        h.status_key = key;
    }

    if !h.jumps_built {
        let entries: [(&str, &str, LvxEventCallback); 3] = [
            ("书库", "书籍与文件夹", open_library_cb),
            ("接收书籍", "从 AstroBox 无线发送 TXT", open_transfer_cb),
            ("阅读设置", "亮屏、振动与亮度", open_settings_cb),
        ];
        let mut jump_y = y + STATUS_H + 8;
        for (i, (card_title, card_subtitle, cb)) in entries.into_iter().enumerate() {
            let (jump, _) = unsafe {
                card_ui::jump_card_in(
                    h.scroll,
                    Rect::new(4, jump_y, CARD_W, CARD_H),
                    card_title,
                    card_subtitle,
                    JumpCardOptions {
                        card: CardOptions {
                            show_subtitle: true,
                            dimmed: false,
                        },
                        indicator: JumpIndicator::Chevron,
                    },
                )
            };
            if !jump.is_null() {
                unsafe {
                    lvx_object_add_flag(jump, lv::CLICKABLE);
                    lv::bind(jump, cb, 0);
                }
                h.jump_cards[i] = jump;
            }
            jump_y += CARD_PITCH;
        }
        h.jumps_built = true;
    }
}

unsafe fn mount_home(layers: RouteLayers) -> Result<Option<RouteTitle>, i32> {
    let viewport = display_profile().viewport;
    let bounds = viewport.bounds();
    let scroll = unsafe { page::scroll_in(layers.body, Rect::new(0, 0, bounds.w, bounds.h)) };
    if scroll.is_null() {
        return Err(-1);
    }
    let header = unsafe {
        HeaderBar::new_for_viewport(
            layers.header,
            viewport,
            "墨阅",
            None,
            HeaderOptions {
                style: HeaderStyle::Top,
                large_title: false,
                on_left: Some(open_settings_cb),
                on_right: Some(open_transfer_cb),
            },
        )
    }
    .ok_or(-1)?;
    page::scroll_bars(scroll, Some(&header), None);
    lv::style(scroll, 17, 16); // allow the last control to clear the screen edge
    let title = header.route_title();
    unsafe {
        *addr_of_mut!(HOME) = Some(HomeState {
            scroll,
            header,
            status_card: null_mut(),
            jump_cards: [null_mut(); 3],
            jumps_built: false,
            status_key: FixedStr::new(),
        });
    }
    current_route(ROUTE_HOME);
    active_layers(layers);
    Ok(title)
}

fn pause_home(layers: RouteLayers) {
    stop_ticker();
    close_route_feedback(layers);
    current_route(0xffff);
}

fn resume_home(layers: RouteLayers) {
    current_route(ROUTE_HOME);
    active_layers(layers);
    app::validate_last_book();
    unsafe { render_home_cards() };
}

fn destroy_home(layers: RouteLayers) {
    pause_home(layers);
    unsafe { *addr_of_mut!(HOME) = None };
}

// ---- Reader -------------------------------------------------------------

extern "C" fn reader_scroll_cb(event: Obj) {
    let cookie = unsafe { lvx_event_get_user_data(event) } as Obj;
    if !cookie.is_null() {
        let y = unsafe { lvx_object_scroll_y(cookie) };
        app().book.scroll = y;
    }
}

fn reader_steps() -> u32 {
    let a = app();
    if a.book.size == 0 {
        256
    } else {
        ((u64::from(a.book.end) * 256) / u64::from(a.book.size)).min(256) as u32
    }
}

unsafe fn update_reader_controls() {
    let (end, size, start) = {
        let a = app();
        (a.book.end, a.book.size, a.book.start)
    };
    let Some(r) = reader_state() else { return };
    if let Some(progress) = r.progress.as_mut() {
        progress.set(reader_steps());
    }
    if !r.prev_btn.is_null() {
        let on = start > 0;
        unsafe {
            lv::style(r.prev_btn, lv::OPA, if on { 255 } else { 120 });
            if on {
                lvx_object_add_flag(r.prev_btn, lv::CLICKABLE);
            } else {
                lvx_object_clear_flag(r.prev_btn, lv::CLICKABLE);
            }
        }
    }
    if !r.next_btn.is_null() {
        let on = end < size;
        unsafe {
            lv::style(r.next_btn, lv::OPA, if on { 255 } else { 120 });
            if on {
                lvx_object_add_flag(r.next_btn, lv::CLICKABLE);
            } else {
                lvx_object_clear_flag(r.next_btn, lv::CLICKABLE);
            }
        }
    }
}

fn reader_text_ptr() -> *const u8 {
    let a = app();
    if a.book.size == 0 {
        c"这是一本空书。请返回书库选择其他 TXT。".as_ptr().cast()
    } else if a.book.text().trim().is_empty() {
        c"本页只有空白，可继续翻页阅读。".as_ptr().cast()
    } else {
        a.book.text.as_ptr()
    }
}

unsafe fn reload_reader_label() {
    let Some(r) = reader_state() else { return };
    unsafe {
        let scroll = app().book.scroll;
        if !r.label.is_null() {
            lvx_label_set_text(r.label, reader_text_ptr());
            lvx_object_set_size(r.label, READER_TEXT_W, LV_SIZE_CONTENT);
        }
        lvx_object_scroll_to_y(r.scroll, scroll, 0);
        update_reader_controls();
    }
}

extern "C" fn reader_prev_cb(_event: Obj) {
    if app().book.start == 0 {
        return;
    }
    if app::prev_page().is_ok() {
        app::tick();
        unsafe { reload_reader_label() };
    } else {
        overlay_feedback(
            confirmation_overlay::Style::Error,
            c"无法翻到上一页",
            Some(c"文件可能已被移动或删除，请返回书库重试。"),
        );
    }
}

extern "C" fn reader_next_cb(_event: Obj) {
    let done = {
        let a = app();
        a.book.end >= a.book.size
    };
    if done {
        return;
    }
    if app::next_page().is_ok() {
        app::tick();
        unsafe { reload_reader_label() };
    } else {
        overlay_feedback(
            confirmation_overlay::Style::Error,
            c"无法翻到下一页",
            Some(c"文件可能已被移动或删除，请返回书库重试。"),
        );
    }
}

unsafe fn mount_reader(layers: RouteLayers) -> Result<Option<RouteTitle>, i32> {
    let viewport = display_profile().viewport;
    let title = {
        let a = app();
        let mut copy = FixedStr::<64>::new();
        copy.set(if a.book.name.is_empty() {
            "阅读"
        } else {
            a.book.name.as_str()
        });
        copy
    };
    let header = unsafe {
        HeaderBar::new_for_viewport(
            layers.header,
            viewport,
            title.as_str(),
            None,
            HeaderOptions {
                style: HeaderStyle::Navigation,
                large_title: false,
                on_left: Some(go_back),
                on_right: None,
            },
        )
    }
    .ok_or(-1)?;
    let scroll = unsafe { page::scroll_in(layers.body, layout::READER_SCROLL.into()) };
    if scroll.is_null() {
        return Err(-1);
    }
    let label = unsafe {
        let a = app();
        let label = lv::label(
            scroll,
            &a.book.text[..a.book.text().len().min(app::TEXT_MAX - 1) + 1],
            12,
            8,
            READER_TEXT_W,
            80,
            Color::PrimaryText.resolve(),
            Font::Small24,
        );
        if !label.is_null() {
            // Long-form text is left aligned, unlike centered component labels.
            // Keep the firmware atlas at 1:1 scale: transformed text height is
            // otherwise different from the height used by the scroll container.
            lv::text_px(label, READER_TEXT_W, 80, 1, Font::Small24, 24);
            lv::style(label, 94, 0); // LV_TEXT_ALIGN_LEFT
            lv::style(label, 92, 8); // native font line spacing
            lvx_label_set_long_mode(label, 0);
            lvx_object_set_size(label, READER_TEXT_W, LV_SIZE_CONTENT);
            lvx_label_set_text(label, reader_text_ptr());
            lvx_object_clear_flag(label, lv::CLICKABLE | lv::SCROLLABLE);
        }
        label
    };
    if label.is_null() {
        return Err(-1);
    }
    let progress = unsafe {
        ProgressBar::new_with_options(
            layers.body,
            layout::READER_PROGRESS.into(),
            0x2F2F2F,
            Color::Accent.resolve(),
            ProgressBarOptions {
                show_background: true,
                background_opacity: 32,
            },
        )
    };
    let prev_btn = unsafe {
        page::button_with_options(
            layers.body,
            layout::READER_PREV.into(),
            "上一页",
            reader_prev_cb,
            0,
            ButtonOptions {
                style: ButtonStyle::Regular,
                dimmed: false,
            },
        )
    };
    let next_btn = unsafe {
        page::button_with_options(
            layers.body,
            layout::READER_NEXT.into(),
            "下一页",
            reader_next_cb,
            0,
            ButtonOptions {
                style: ButtonStyle::Regular,
                dimmed: false,
            },
        )
    };
    unsafe {
        lvx_event_add(scroll, reader_scroll_cb, 12, scroll);
    }
    let title = header.route_title();
    unsafe {
        *addr_of_mut!(READER) = Some(ReaderState {
            scroll,
            label,
            progress,
            prev_btn,
            next_btn,
        });
    }
    current_route(ROUTE_READER);
    active_layers(layers);
    app::sync_reader_wake();
    unsafe {
        if let Some(r) = reader_state() {
            lvx_object_scroll_to_y(r.scroll, app().book.scroll, 0);
        }
        update_reader_controls();
    }
    Ok(title)
}

fn pause_reader(layers: RouteLayers) {
    app::leave_reader();
    stop_ticker();
    close_route_feedback(layers);
    current_route(0xffff);
}

fn resume_reader(layers: RouteLayers) {
    current_route(ROUTE_READER);
    active_layers(layers);
    app::sync_reader_wake();
}

fn destroy_reader(layers: RouteLayers) {
    pause_reader(layers);
    unsafe { *addr_of_mut!(READER) = None };
}

// ---- Transfer -----------------------------------------------------------

unsafe fn transfer_delete_objects(t: &mut TransferState) {
    t.progress = None;
    t.info_label = null_mut();
    for object in &mut t.objects[..t.object_count] {
        if !object.is_null() {
            unsafe { lvx_object_delete(*object) };
            *object = null_mut();
        }
    }
    t.object_count = 0;
}

fn transfer_own(t: &mut TransferState, object: Obj) {
    if !object.is_null() && t.object_count < t.objects.len() {
        t.objects[t.object_count] = object;
        t.object_count += 1;
    }
}

fn transfer_steps() -> u32 {
    let a = app();
    if a.rx.total == 0 {
        0
    } else {
        ((u64::from(a.rx.received) * 256) / u64::from(a.rx.total)).min(256) as u32
    }
}

fn transfer_mix(hash: &mut u64, value: u64) {
    *hash ^= value;
    *hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
}

fn transfer_signature() -> u64 {
    let a = app();
    let listening = match app::remote_listening() {
        None => 0u64,
        Some(false) => 1,
        Some(true) => 2,
    };
    let mut hash = 0xcbf2_9ce4_8422_2325u64;
    transfer_mix(&mut hash, listening);
    transfer_mix(&mut hash, u64::from(a.rx.status));
    transfer_mix(&mut hash, u64::from(a.rx.fd >= 0));
    transfer_mix(&mut hash, u64::from(a.rx.total > 0));
    for byte in a.rx.name.as_str().as_bytes() {
        transfer_mix(&mut hash, u64::from(*byte));
    }
    transfer_mix(&mut hash, 0xff);
    for byte in a.note.as_str().as_bytes() {
        transfer_mix(&mut hash, u64::from(*byte));
    }
    transfer_mix(&mut hash, 0x1ff);
    hash
}

unsafe fn transfer_render_content() {
    let signature = transfer_signature();
    if let Some(t) = transfer_state() {
        if t.rendered && t.rendered_key == signature {
            return;
        }
    }
    let listening = app::remote_listening();
    let (kind, title, subtitle) = {
        let a = app();
        let mut title = FixedStr::<64>::new();
        let mut subtitle = FixedStr::<96>::new();
        if listening.is_none() {
            title.set("暂不可用");
            subtitle.set("固件未提供无线传书服务");
            (StatusKind::Error, title, subtitle)
        } else if a.rx.status != 0 {
            title.set("传输未完成");
            subtitle.set("请重新发送，原书保持不变");
            (StatusKind::Error, title, subtitle)
        } else if !a.note.is_empty() && a.rx.fd < 0 {
            title.set("已存入书库");
            subtitle.set(a.note.as_str());
            (StatusKind::Success, title, subtitle)
        } else if a.rx.fd >= 0 {
            title.set("正在接收");
            subtitle.set(a.rx.name.as_str());
            (StatusKind::Success, title, subtitle)
        } else if listening == Some(true) {
            title.set("已连接");
            subtitle.set("在 AstroBox 中选择 TXT 发送");
            (StatusKind::Success, title, subtitle)
        } else {
            title.set("等待连接");
            subtitle.set("请打开 AstroBox“墨阅传书”");
            (StatusKind::Warning, title, subtitle)
        }
    };
    let Some(t) = transfer_state() else { return };
    let saved_scroll = unsafe { lvx_object_scroll_y(t.scroll) }.max(0);
    unsafe { transfer_delete_objects(t) };
    // The private progress track/fill have their own tracked owning parent.
    let content = t.scroll;
    let mut y = 4 + t.header.content_top();
    let status = unsafe {
        card_ui::status_card_with_options(
            content,
            y,
            title.as_str(),
            subtitle.as_str(),
            StatusCardOptions {
                kind,
                show_subtitle: true,
                show_disclosure_indicator: false,
            },
        )
    };
    transfer_own(t, status);
    y += STATUS_H + 8;
    let active = app().rx.fd >= 0 && app().rx.total > 0;
    if active {
        let info = transfer_progress_text();
        let buf: [u8; 128] = cbytes(info.as_str());
        let label = unsafe {
            lv::label(
                content,
                &buf,
                16,
                y,
                304,
                32,
                Color::PrimaryText.resolve(),
                Font::Medium24,
            )
        };
        if !label.is_null() {
            unsafe {
                lvx_object_clear_flag(label, lv::CLICKABLE | lv::SCROLLABLE);
                lvx_label_set_long_mode(label, 1);
            }
            t.info_label = label;
            transfer_own(t, label);
        }
        y += 40;
        let bar_parent = unsafe { lv::background(content, 304, 8, 0, 0) };
        if !bar_parent.is_null() {
            unsafe {
                lvx_object_align(bar_parent, 1, 16, y);
                lv::style(bar_parent, lv::BG_OPA, 0);
                lvx_object_clear_flag(bar_parent, lv::CLICKABLE | lv::SCROLLABLE);
            }
            transfer_own(t, bar_parent);
            t.progress = unsafe {
                ProgressBar::new_with_options(
                    bar_parent,
                    Rect::new(0, 0, 304, 8),
                    Color::PrimaryText.resolve(),
                    Color::Accent.resolve(),
                    ProgressBarOptions::default(),
                )
            };
        }
        if let Some(bar) = t.progress.as_mut() {
            bar.set(transfer_steps());
        }
        y += 24;
    }
    // Put the action and active progress before explanatory copy.
    let button = unsafe {
        page::button_with_options(
            content,
            Rect::new(4, y, CARD_W, 68),
            if !app().note.is_empty() && app().rx.fd < 0 && app().rx.status == 0 {
                "前往书库"
            } else {
                "刷新状态"
            },
            transfer_refresh_cb,
            0,
            ButtonOptions {
                style: ButtonStyle::Regular,
                dimmed: false,
            },
        )
    };
    transfer_own(t, button);
    y += 76;
    let guide = unsafe {
        text_block::create(
            content,
            Rect::new(4, y, CARD_W, 238),
            "如何传书",
            "打开 AstroBox“墨阅传书”，选择 TXT 发送。工具会转换文件编码，接收完成后在书库中阅读。",
            TextBlockOptions::default(),
        )
    };
    if let Some(guide) = guide {
        transfer_own(t, guide);
    }
    unsafe { lvx_object_scroll_to_y(t.scroll, saved_scroll, 0) };
    t.rendered = true;
    t.rendered_key = signature;
}

fn transfer_progress_text() -> FixedStr<96> {
    let a = app();
    let mut info = FixedStr::<96>::new();
    let percent = if a.rx.total == 0 {
        0
    } else {
        ((u64::from(a.rx.received) * 100) / u64::from(a.rx.total)).min(100) as u32
    };
    app::push_u32(&mut info, percent);
    info.push_str("%   ");
    app::push_u32(&mut info, a.rx.received / 1024);
    info.push_str(" / ");
    app::push_u32(&mut info, a.rx.total.div_ceil(1024));
    info.push_str(" KiB");
    info
}

unsafe fn update_transfer_progress() {
    let info = transfer_progress_text();
    let Some(t) = transfer_state() else { return };
    if !t.info_label.is_null() {
        let buf: [u8; 128] = cbytes(info.as_str());
        unsafe { lvx_label_set_text(t.info_label, buf.as_ptr()) };
    }
    if let Some(bar) = t.progress.as_mut() {
        bar.set(transfer_steps());
    }
}

extern "C" fn transfer_refresh_cb(_event: Obj) {
    if !app().note.is_empty() && app().rx.fd < 0 && app().rx.status == 0 {
        app::prepare_library();
        push_route(LIBRARY_ROUTE);
    } else {
        unsafe { transfer_render_content() };
    }
}

pub fn transfer_event(kind: u8) {
    if unsafe { CURRENT_ROUTE } != ROUTE_TRANSFER {
        if let Some(t) = transfer_state() {
            t.dirty = true;
        }
        return;
    }
    unsafe {
        match kind {
            2 => update_transfer_progress(),
            3 => {
                transfer_render_content();
                overlay_feedback(
                    confirmation_overlay::Style::PrimarySoft,
                    c"传书完成",
                    Some(c"TXT 已通过 CRC32 校验并保存到书库。"),
                );
            }
            5 | 1 | 4 => transfer_render_content(),
            _ => {}
        }
        if let Some(t) = transfer_state() {
            t.dirty = false;
        }
    }
}

unsafe fn mount_transfer(layers: RouteLayers) -> Result<Option<RouteTitle>, i32> {
    let viewport = display_profile().viewport;
    let bounds = viewport.bounds();
    let scroll = unsafe { page::scroll_in(layers.body, Rect::new(0, 0, bounds.w, bounds.h)) };
    if scroll.is_null() {
        return Err(-1);
    }
    let header = unsafe {
        HeaderBar::new_for_viewport(
            layers.header,
            viewport,
            "接收书籍",
            Some(scroll),
            HeaderOptions {
                style: HeaderStyle::Navigation,
                large_title: false,
                on_left: Some(go_back),
                on_right: None,
            },
        )
    }
    .ok_or(-1)?;
    page::scroll_bars(scroll, Some(&header), None);
    lv::style(scroll, 17, 16); // allow the last control to clear the screen edge
    let title = header.route_title();
    unsafe {
        *addr_of_mut!(TRANSFER) = Some(TransferState {
            scroll,
            header,
            objects: [null_mut(); 8],
            object_count: 0,
            progress: None,
            info_label: null_mut(),
            dirty: false,
            rendered: false,
            rendered_key: 0,
        });
    }
    current_route(ROUTE_TRANSFER);
    active_layers(layers);
    unsafe {
        transfer_render_content();
        if let Some(t) = transfer_state() {
            t.dirty = false;
        }
    }
    Ok(title)
}

fn pause_transfer(layers: RouteLayers) {
    stop_ticker();
    close_route_feedback(layers);
    current_route(0xffff);
}

fn resume_transfer(layers: RouteLayers) {
    current_route(ROUTE_TRANSFER);
    active_layers(layers);
    let dirty = transfer_state().is_some_and(|t| t.dirty);
    if dirty {
        unsafe {
            transfer_render_content();
            update_transfer_progress();
        }
        if let Some(t) = transfer_state() {
            t.dirty = false;
        }
    }
}

fn destroy_transfer(layers: RouteLayers) {
    pause_transfer(layers);
    unsafe { *addr_of_mut!(TRANSFER) = None };
}

// ---- Settings -----------------------------------------------------------

fn fill_brightness_label<const N: usize>(out: &mut [u8; N], level: u8) -> usize {
    let mut s = FixedStr::<48>::new();
    s.set("当前亮度：");
    app::push_u32(&mut s, app::brightness_percent(level));
    s.push_str("%");
    copy_cstr(s.as_str(), out)
}

extern "C" fn toggle_wake_cb(_event: Obj) {
    let value = !app().wake;
    app::set_wake(value);
    if let Some(s) = settings_state() {
        if let Some(choice) = s.wake_choice.as_mut() {
            choice.animate_to(value);
        }
    }
    ensure_ticker();
}

extern "C" fn toggle_haptic_cb(_event: Obj) {
    let value = !app().haptic;
    app::set_haptic(value);
    if let Some(s) = settings_state() {
        if let Some(choice) = s.haptic_choice.as_mut() {
            choice.animate_to(value);
        }
    }
    if value {
        app::tick();
    }
    ensure_ticker();
}

extern "C" fn brightness_cb(event: Obj) {
    let changed = settings_state()
        .and_then(|s| s.slider.as_mut())
        .and_then(|slider| slider.handle_event(event));
    if let Some(level) = changed {
        app::set_brightness_level(level);
        if let Some(s) = settings_state() {
            if !s.brightness_label.is_null() {
                let mut buf = [0u8; 48];
                let len = fill_brightness_label(&mut buf, level);
                unsafe { lvx_label_set_text(s.brightness_label, buf.as_ptr()) };
                let _ = len;
            }
        }
        ensure_ticker();
    }
}

unsafe fn mount_settings(layers: RouteLayers) -> Result<Option<RouteTitle>, i32> {
    let viewport = display_profile().viewport;
    let bounds = viewport.bounds();
    let scroll = unsafe { page::scroll_in(layers.body, Rect::new(0, 0, bounds.w, bounds.h)) };
    if scroll.is_null() {
        return Err(-1);
    }
    let header = unsafe {
        HeaderBar::new_for_viewport(
            layers.header,
            viewport,
            "阅读设置",
            Some(scroll),
            HeaderOptions {
                style: HeaderStyle::Navigation,
                large_title: false,
                on_left: Some(go_back),
                on_right: None,
            },
        )
    }
    .ok_or(-1)?;
    page::scroll_bars(scroll, Some(&header), None);
    lv::style(scroll, 17, 16); // allow the last control to clear the screen edge
    let mut y = 4 + header.content_top();
    let (wake, haptic, level) = {
        let a = app();
        (a.wake, a.haptic, a.brightness_level)
    };
    let wake_card = unsafe { lv::card(scroll, 4, y) };
    let wake_choice = if !wake_card.is_null() {
        unsafe {
            lvx_object_add_flag(wake_card, lv::CLICKABLE);
            lv::bind(wake_card, toggle_wake_cb, 0);
            Some(Choice::toggle(
                wake_card,
                "阅读时保持亮屏",
                "仅阅读页生效",
                wake,
                CardOptions::default(),
            ))
        }
    } else {
        None
    };
    y += CARD_PITCH;
    let haptic_card = unsafe { lv::card(scroll, 4, y) };
    let haptic_choice = if !haptic_card.is_null() {
        unsafe {
            lvx_object_add_flag(haptic_card, lv::CLICKABLE);
            lv::bind(haptic_card, toggle_haptic_cb, 0);
            Some(Choice::toggle(
                haptic_card,
                "翻页振动",
                "轻微触感反馈",
                haptic,
                CardOptions::default(),
            ))
        }
    } else {
        None
    };
    y += CARD_PITCH;
    unsafe {
        let _ = text_block::create(
            scroll,
            Rect::new(4, y, CARD_W, 170),
            "屏幕亮度",
            "拖动滑块选择五档亮度，调整后立即生效并自动保存。",
            TextBlockOptions {
                style: TextBlockStyle::Standard,
                show_title: true,
                show_subtitle: true,
                icon: None,
            },
        );
    }
    y += 170 + 4;
    let slider = unsafe {
        SteppedSlider::create_in(
            scroll,
            Rect::new(4, y, CARD_W, SteppedSlider::height()),
            4,
            level,
            brightness_cb,
        )
    };
    y += SteppedSlider::height() + 4;
    let mut bright = [0u8; 48];
    let _ = fill_brightness_label(&mut bright, level);
    let brightness_label = unsafe {
        lv::label(
            scroll,
            &bright[..bright.iter().position(|&b| b == 0).unwrap_or(0) + 1],
            8,
            y,
            320,
            32,
            Color::SecondaryText.resolve(),
            Font::Small24,
        )
    };
    y += 36;
    unsafe {
        let _ = text_block::create(
            scroll,
            Rect::new(4, y, CARD_W, 170),
            "省电提示",
            "保持亮屏会增加耗电。离开阅读页后，将恢复系统的息屏策略。",
            TextBlockOptions {
                style: TextBlockStyle::Standard,
                show_title: true,
                show_subtitle: true,
                icon: None,
            },
        );
    }
    let title = header.route_title();
    unsafe {
        *addr_of_mut!(SETTINGS) = Some(SettingsState {
            wake_choice,
            haptic_choice,
            slider,
            brightness_label,
        });
    }
    current_route(ROUTE_SETTINGS);
    active_layers(layers);
    Ok(title)
}

fn snap_settings_state() {
    if let Some(s) = settings_state() {
        let (wake, haptic) = {
            let a = app();
            (a.wake, a.haptic)
        };
        if let Some(choice) = s.wake_choice.as_mut() {
            choice.set_selected(wake);
        }
        if let Some(choice) = s.haptic_choice.as_mut() {
            choice.set_selected(haptic);
        }
        if let Some(slider) = s.slider.as_mut() {
            slider.finish();
        }
    }
}

fn pause_settings(layers: RouteLayers) {
    snap_settings_state();
    stop_ticker();
    close_route_feedback(layers);
    current_route(0xffff);
}

fn resume_settings(layers: RouteLayers) {
    current_route(ROUTE_SETTINGS);
    active_layers(layers);
}

fn destroy_settings(layers: RouteLayers) {
    pause_settings(layers);
    unsafe { *addr_of_mut!(SETTINGS) = None };
}

// ---- Library ------------------------------------------------------------

fn library_toolbar_refresh() {
    let managing = app().managing;
    let cwd_empty = app().cwd.is_empty();
    let Some(lib) = library_state() else { return };
    // Create the toolbar once. Refreshes only restyle/toggle visibility so
    // deleting the very button that received the tap never tears the control
    // row apart or drops the click feedback mid-event.
    if lib.toolbar[0].is_null() {
        let labels: [&str; 3] = ["上级", "新建", "管理"];
        let callbacks: [LvxEventCallback; 3] = [library_up_cb, library_new_cb, library_manage_cb];
        for i in 0..3 {
            let x = 4 + i as i32 * 112;
            lib.toolbar[i] = unsafe {
                page::button_with_options(
                    lib.layers.body,
                    Rect::new(x, 98, 104, 68),
                    labels[i],
                    callbacks[i],
                    0,
                    ButtonOptions {
                        style: ButtonStyle::Regular,
                        dimmed: false,
                    },
                )
            };
        }
        lib.manage_done = unsafe {
            page::button_with_options(
                lib.layers.body,
                Rect::new(228, 98, 104, 68),
                "完成",
                library_manage_cb,
                0,
                ButtonOptions {
                    style: ButtonStyle::Regular,
                    dimmed: false,
                },
            )
        };
        if !lib.manage_done.is_null() {
            unsafe { lvx_set_hidden(lib.manage_done, 1) };
        }
    }
    unsafe {
        if !lib.toolbar[0].is_null() {
            lv::style(lib.toolbar[0], lv::OPA, if cwd_empty { 128 } else { 255 });
        }
        if !lib.toolbar[2].is_null() {
            lvx_set_hidden(lib.toolbar[2], u32::from(managing));
        }
        if !lib.manage_done.is_null() {
            lvx_set_hidden(lib.manage_done, u32::from(!managing));
        }
    }
}

unsafe fn library_render_rows() {
    if unsafe { LIB_UPDATING } {
        return;
    }
    unsafe { LIB_UPDATING = true };
    let (count, first, managing) = {
        let a = app();
        (a.count, a.item_first, a.managing)
    };
    let Some(lib) = library_state() else {
        unsafe { LIB_UPDATING = false };
        return;
    };
    let offset = lib.offset;
    let scroll = lib.scroll;
    let end = (first + LIB_WINDOW).min(count);
    let rebuild_details = lib.row_managing != managing;

    // Reuse every card that remains visible for the same mode. Scrolling one
    // row only creates one new card and deletes one old card.
    let mut kept_rows = [null_mut(); LIB_WINDOW];
    let mut kept_indices = [0usize; LIB_WINDOW];
    let mut kept_count = 0usize;
    for i in 0..lib.row_count {
        let card = lib.rows[i];
        let idx = lib.row_indices[i];
        if !card.is_null() && !rebuild_details && idx >= first && idx < end {
            kept_rows[kept_count] = card;
            kept_indices[kept_count] = idx;
            kept_count += 1;
        } else if !card.is_null() {
            unsafe { lvx_object_delete(card) };
        }
    }
    lib.rows = kept_rows;
    lib.row_indices = kept_indices;
    lib.row_count = kept_count;
    lib.row_managing = managing;

    if count > 0 {
        for idx in first..end {
            if (0..lib.row_count).any(|slot| lib.row_indices[slot] == idx) {
                continue;
            }
            let (name, is_dir) = {
                let a = app();
                let mut name = FixedStr::<64>::new();
                name.set(a.entries[idx].name.as_str());
                (name, a.entries[idx].is_dir)
            };
            let detail = match (managing, is_dir) {
                (true, true) => "文件夹 · 点按删除",
                (true, false) => "TXT · 点按删除",
                (false, true) => "文件夹 · 打开",
                (false, false) => "TXT · 阅读",
            };
            let y = offset + idx as i32 * LIB_ROW_PITCH;
            let (card, _) = unsafe {
                card_ui::jump_card_in(
                    scroll,
                    Rect::new(4, y, CARD_W, CARD_H),
                    name.as_str(),
                    detail,
                    JumpCardOptions {
                        card: CardOptions {
                            show_subtitle: true,
                            dimmed: false,
                        },
                        indicator: JumpIndicator::Chevron,
                    },
                )
            };
            if !card.is_null() {
                unsafe {
                    lvx_object_add_flag(card, lv::CLICKABLE);
                    lv::bind(card, library_item_cb, idx);
                }
                if lib.row_count < lib.rows.len() {
                    lib.rows[lib.row_count] = card;
                    lib.row_indices[lib.row_count] = idx;
                    lib.row_count += 1;
                } else {
                    unsafe { lvx_object_delete(card) };
                }
            }
        }
    }
    unsafe { LIB_UPDATING = false };
}

unsafe fn library_render_content(reset_scroll: bool) {
    if unsafe { LIB_REBUILDING } {
        return;
    }
    unsafe { LIB_REBUILDING = true };
    unsafe { library_render_content_inner(reset_scroll) };
    unsafe { LIB_REBUILDING = false };
}

unsafe fn library_render_content_inner(reset_scroll: bool) {
    let scroll = {
        let Some(lib) = library_state() else { return };
        let scroll = lib.scroll;
        unsafe {
            for i in 0..lib.row_count {
                if !lib.rows[i].is_null() {
                    lvx_object_delete(lib.rows[i]);
                    lib.rows[i] = null_mut();
                }
            }
            lib.row_count = 0;
            if !lib.spacer.is_null() {
                lvx_object_delete(lib.spacer);
                lib.spacer = null_mut();
            }
            if !lib.empty.is_null() {
                lvx_object_delete(lib.empty);
                lib.empty = null_mut();
            }
            if !lib.retry.is_null() {
                lvx_object_delete(lib.retry);
                lib.retry = null_mut();
            }
            if !lib.path_label.is_null() {
                lvx_object_delete(lib.path_label);
                lib.path_label = null_mut();
            }
        }
        scroll
    };
    let (count, cwd) = {
        let a = app();
        let mut cwd = FixedStr::<192>::new();
        cwd.set(a.cwd.as_str());
        (a.count, cwd)
    };
    let offset = layout::library_offset(!cwd.is_empty());
    if let Some(lib) = library_state() {
        lib.offset = offset;
    }
    if !cwd.is_empty() {
        let mut path = FixedStr::<220>::new();
        path.set("目录：/");
        path.push_str(cwd.as_str());
        let buf: [u8; 224] = cbytes(path.as_str());
        let label = unsafe {
            let label = lv::label(
                scroll,
                &buf[..path.as_str().len().min(221) + 1],
                8,
                4,
                320,
                32,
                Color::SecondaryText.resolve(),
                Font::Small24,
            );
            if !label.is_null() {
                lvx_label_set_long_mode(label, 1);
                lvx_object_clear_flag(label, lv::CLICKABLE | lv::SCROLLABLE);
            }
            label
        };
        if let Some(lib) = library_state() {
            lib.path_label = label;
        }
    }
    if count == 0 {
        app().list_scroll = 0;
        app().item_first = 0;
        unsafe { lvx_object_scroll_to_y(scroll, 0, 0) };
        let empty = unsafe {
            text_block::create(
                scroll,
                Rect::new(4, offset + 8, CARD_W, 204),
                if !app::library_loaded() {
                    "暂时无法读取"
                } else if cwd.is_empty() {
                    "书库还是空的"
                } else {
                    "文件夹为空"
                },
                if !app::library_loaded() {
                    "目录可能已被移动，或存储暂不可用。请重试，或返回上级目录。"
                } else {
                    "从首页“接收书籍”无线传书，也可点击“新建”整理文件夹。"
                },
                TextBlockOptions {
                    style: TextBlockStyle::Standard,
                    show_title: true,
                    show_subtitle: true,
                    icon: None,
                },
            )
        };
        if let Some(lib) = library_state() {
            lib.empty = empty.unwrap_or(null_mut());
            if !app::library_loaded() {
                lib.retry = unsafe {
                    page::button_with_options(
                        scroll,
                        Rect::new(4, offset + 220, CARD_W, 68),
                        "重新读取",
                        library_retry_cb,
                        0,
                        ButtonOptions::default(),
                    )
                };
            }
        }
        return;
    }
    let total = offset + count as i32 * LIB_ROW_PITCH;
    let spacer = unsafe {
        let spacer = lv::background(scroll, 1, total, 0, 0);
        if !spacer.is_null() {
            lvx_object_clear_flag(spacer, lv::CLICKABLE | lv::SCROLLABLE);
            lv::style(spacer, lv::BG_OPA, 0);
        }
        spacer
    };
    if let Some(lib) = library_state() {
        lib.spacer = spacer;
    }
    if reset_scroll {
        unsafe { lvx_object_scroll_to_y(scroll, 0, 0) };
        app().list_scroll = 0;
        app().item_first = 0;
        unsafe { library_render_rows() };
    } else {
        unsafe { library_render_rows() };
        let y = app().list_scroll;
        unsafe { lvx_object_scroll_to_y(scroll, y, 0) };
    }
}

extern "C" fn library_scroll_cb(event: Obj) {
    let cookie = unsafe { lvx_event_get_user_data(event) } as Obj;
    if cookie.is_null() || unsafe { LIB_UPDATING || LIB_REBUILDING } {
        return;
    }
    let y = unsafe { lvx_object_scroll_y(cookie) };
    if app::set_library_scroll(y) {
        unsafe { library_render_rows() };
    }
}

extern "C" fn library_retry_cb(_event: Obj) {
    let result = app::load_entries();
    library_toolbar_refresh();
    unsafe { library_render_content(true) };
    if result.is_err() {
        overlay_feedback(
            confirmation_overlay::Style::Error,
            c"仍无法读取",
            Some(c"请检查目录或返回上级重试。"),
        );
    }
}

extern "C" fn library_up_cb(_event: Obj) {
    if app().cwd.is_empty() {
        return;
    }
    match app::go_up() {
        Ok(true) => unsafe {
            library_toolbar_refresh();
            library_render_content(true);
        },
        Ok(false) => {}
        Err(_) => {
            library_toolbar_refresh();
            unsafe { library_render_content(true) };
            overlay_feedback(confirmation_overlay::Style::Error, c"无法读取书库", None);
        }
    }
}

extern "C" fn library_new_cb(_event: Obj) {
    let result = app::new_folder();
    if result.is_ok() {
        let _ = app::load_entries();
        unsafe {
            library_toolbar_refresh();
            library_render_content(true);
        }
    } else {
        overlay_feedback(
            confirmation_overlay::Style::Error,
            c"新建文件夹失败",
            Some(c"请检查存储空间或稍后重试。"),
        );
    }
}

extern "C" fn library_manage_cb(_event: Obj) {
    let a = app();
    a.managing = !a.managing;
    library_toolbar_refresh();
    unsafe { library_render_rows() };
}

fn open_delete_dialog(idx: usize) {
    if app::prepare_delete(idx).is_err() {
        overlay_feedback(confirmation_overlay::Style::Error, c"无法准备删除", None);
        return;
    }
    let Some(lib) = library_state() else { return };
    let path = {
        let a = app();
        let mut copy = FixedStr::<320>::new();
        copy.set(a.delete_path.as_str());
        copy
    };
    let is_dir = app().delete_is_dir;
    let message = if is_dir {
        "此操作不可撤销；文件夹必须为空。"
    } else {
        "此操作不可撤销；删除后无法恢复。"
    };
    let _ = unsafe {
        dialog::confirm_in(
            lib.layers.overlay,
            display_profile().viewport,
            "确认删除",
            &[path.as_str(), message],
            "永久删除",
            "取消",
            on_delete_confirm,
        )
    };
}

extern "C" fn on_delete_confirm(event: Obj) {
    let result = app::delete_prepared();
    dialog::dismiss(event);
    match result {
        Ok(()) => {
            unsafe { library_render_content(false) };
            queue_feedback(
                confirmation_overlay::Style::PrimarySoft,
                c"已删除",
                Some(c"书籍或空文件夹已从书库移除。"),
                340,
            );
        }
        Err(-38) => queue_feedback(
            confirmation_overlay::Style::Error,
            c"不支持删除文件夹",
            Some(c"当前固件未提供删除文件夹能力。"),
            340,
        ),
        Err(-39) => queue_feedback(
            confirmation_overlay::Style::Error,
            c"无法删除",
            Some(c"文件夹非空，请先删除或移走内部项目。"),
            340,
        ),
        Err(_) => queue_feedback(
            confirmation_overlay::Style::Error,
            c"删除失败",
            Some(c"原文件未被删除，请稍后重试。"),
            340,
        ),
    }
}

extern "C" fn library_item_cb(event: Obj) {
    let idx = unsafe { lvx_event_get_user_data(event) };
    let (valid, is_dir, managing) = {
        let a = app();
        (
            idx < a.count,
            a.entries.get(idx).is_some_and(|e| e.is_dir),
            a.managing,
        )
    };
    if !valid {
        return;
    }
    if managing {
        open_delete_dialog(idx);
        return;
    }
    if is_dir {
        match app::enter_entry(idx) {
            Ok(()) => unsafe {
                library_toolbar_refresh();
                library_render_content(true);
            },
            Err(_) => {
                library_toolbar_refresh();
                unsafe { library_render_content(true) };
                overlay_feedback(confirmation_overlay::Style::Error, c"无法读取书库", None);
            }
        }
    } else if app::open_entry(idx).is_ok() {
        push_route(READER_ROUTE);
    } else {
        overlay_feedback(
            confirmation_overlay::Style::Error,
            c"无法打开书籍",
            Some(c"请检查文件是否存在，或编码是否为有效 UTF-8。"),
        );
    }
}

unsafe fn mount_library(layers: RouteLayers) -> Result<Option<RouteTitle>, i32> {
    let viewport = display_profile().viewport;
    let header = unsafe {
        HeaderBar::new_for_viewport(
            layers.header,
            viewport,
            "书库",
            None,
            HeaderOptions {
                style: HeaderStyle::Navigation,
                large_title: false,
                on_left: Some(go_back),
                on_right: None,
            },
        )
    }
    .ok_or(-1)?;
    let scroll = unsafe {
        page::scroll_in(
            layers.body,
            Rect::new(0, LIB_SCROLL_Y, viewport.bounds().w, LIB_SCROLL_H),
        )
    };
    if scroll.is_null() {
        return Err(-1);
    }
    unsafe {
        lv::style(scroll, lv::BG_OPA, 0);
        lvx_event_add(scroll, library_scroll_cb, 12, scroll);
    }
    let title = header.route_title();
    unsafe {
        *addr_of_mut!(LIBRARY) = Some(LibraryState {
            layers,
            scroll,
            toolbar: [null_mut(); 3],
            manage_done: null_mut(),
            rows: [null_mut(); LIB_WINDOW],
            row_indices: [0; LIB_WINDOW],
            row_count: 0,
            row_managing: false,
            spacer: null_mut(),
            empty: null_mut(),
            retry: null_mut(),
            path_label: null_mut(),
            offset: 0,
        });
    }
    current_route(ROUTE_LIBRARY);
    active_layers(layers);
    if !app::library_loaded() {
        if app::load_entries().is_ok() {
            app::mark_library_loaded(true);
        } else {
            app::mark_library_loaded(false);
            overlay_feedback(confirmation_overlay::Style::Error, c"无法读取书库", None);
        }
    }
    library_toolbar_refresh();
    unsafe { library_render_content(true) };
    Ok(title)
}

fn pause_library(layers: RouteLayers) {
    stop_ticker();
    close_route_feedback(layers);
    dialog::hide_confirm();
    current_route(0xffff);
}

fn resume_library(layers: RouteLayers) {
    current_route(ROUTE_LIBRARY);
    active_layers(layers);
}

fn destroy_library(layers: RouteLayers) {
    pause_library(layers);
    unsafe {
        dialog::stop();
        *addr_of_mut!(LIBRARY) = None;
    }
}

// ---- Routes -------------------------------------------------------------

const HOME_ROUTE: Route = Route {
    id: ROUTE_HOME,
    mount: mount_home,
    pause: pause_home,
    resume: resume_home,
    destroy: destroy_home,
};
const LIBRARY_ROUTE: Route = Route {
    id: ROUTE_LIBRARY,
    mount: mount_library,
    pause: pause_library,
    resume: resume_library,
    destroy: destroy_library,
};
const READER_ROUTE: Route = Route {
    id: ROUTE_READER,
    mount: mount_reader,
    pause: pause_reader,
    resume: resume_reader,
    destroy: destroy_reader,
};
const TRANSFER_ROUTE: Route = Route {
    id: ROUTE_TRANSFER,
    mount: mount_transfer,
    pause: pause_transfer,
    resume: resume_transfer,
    destroy: destroy_transfer,
};
const SETTINGS_ROUTE: Route = Route {
    id: ROUTE_SETTINGS,
    mount: mount_settings,
    pause: pause_settings,
    resume: resume_settings,
    destroy: destroy_settings,
};

unsafe fn push_system(_context: Obj, _route: u16) -> i32 {
    -38
}

unsafe fn pop_system(context: Obj) -> i32 {
    if context.is_null() {
        return -1;
    }
    unsafe { activity_finish(context.cast::<firmware_page_descriptor>()) }
}

pub fn mount(root: Obj, page: *mut firmware_page_descriptor) -> Result<(), RouteError> {
    if root.is_null() || page.is_null() {
        return Err(RouteError::Inactive);
    }
    // Resource extraction is retried at each open. Missing bitmap assets do
    // not have a guaranteed text-only fallback; do not claim visual success.
    let _ = assets::ensure();
    assets::ensure_fonts();
    unsafe {
        Router::mount(
            addr_of_mut!(ROUTER),
            root,
            display_profile().viewport,
            HOME_ROUTE,
            Some(SystemRoutes {
                context: page.cast::<c_void>(),
                push: push_system,
                pop: pop_system,
            }),
        )
    }
}

pub fn resume() {
    router().resume();
}

pub fn pause() {
    router().pause();
}

pub fn destroy() {
    cancel_feedback_timer();
    stop_ticker();
    dialog::stop();
    router().destroy();
    unsafe {
        *addr_of_mut!(HOME) = None;
        *addr_of_mut!(LIBRARY) = None;
        *addr_of_mut!(READER) = None;
        *addr_of_mut!(TRANSFER) = None;
        *addr_of_mut!(SETTINGS) = None;
        ACTIVE_ROOT = null_mut();
        ACTIVE_OVERLAY = null_mut();
        CURRENT_ROUTE = 0xffff;
    }
}

pub fn system_back() -> bool {
    // Child routes and dialogs are still handled by the native Aeris router,
    // but Home always consumes the system back gesture instead of letting the
    // launcher close the app on a right swipe.
    let _ = router().system_back();
    true
}

pub fn shutdown() {
    destroy();
}
