//! 带滚动数字、进度环和操作按钮的计时卡。

use crate::{
    card::{CardSpacing, REDMI_CARD_MIN_HEIGHT},
    geometry::{DisplayProfile, Rect},
    theme::Color,
    Apx, TextSize,
};
use canopus_target_private::*;

use super::{
    anim, assets, band_cards as band,
    cards::{
        apply_dimming, container, default_width, text, text_apx, CardOptions, LINE_HEIGHT,
        SECOND_LINE_Y,
    },
    lv::{self, Font, Obj},
    progress_bar::{ProgressBar, ProgressBarOptions},
    progress_ring::Ring,
    rolling_number::RollingNumber,
};

const TIMER_BUTTON_Y: i32 = 14;
const EVENT_SHORT_CLICKED: u32 = 4;
const EVENT_LONG_PRESSED: u32 = 5;
const NULL: Obj = core::ptr::null_mut();
const BAND_BAR_HEIGHT: i32 = 12;

fn countdown_px() -> i32 {
    TextSize::Heading.pixels(super::display_profile().viewport)
}

fn band_title_line() -> i32 {
    super::display_profile().viewport.apx(Apx::from_halves(11))
}

/// Returns the height required by the action card on the active device.
pub fn height(show_subtitle: bool) -> i32 {
    if super::is_band_11() {
        2 * band::PAD_Y
            + band::GAP
            + 12
            + BAND_BAR_HEIGHT
            + band_title_line()
            + if show_subtitle {
                2 + band::line_height()
            } else {
                0
            }
    } else if super::display_profile() == DisplayProfile::REDMI_WATCH {
        let viewport = DisplayProfile::REDMI_WATCH.viewport;
        let spacing = CardSpacing::for_viewport(viewport);
        let controls = 70;
        let text = viewport.apx(Apx::from_halves(11))
            + if show_subtitle {
                2 + viewport.apx(Apx::new(5))
            } else {
                0
            };
        (2 * spacing.padding_y + text.max(controls)).max(REDMI_CARD_MIN_HEIGHT)
    } else {
        lv::CARD_HEIGHT
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum CardState {
    Ready,
    Paused,
    Running,
}

#[derive(Clone, Copy)]
pub struct CardActions {
    pub open: LvxEventCallback,
    pub menu: LvxEventCallback,
    pub toggle: LvxEventCallback,
    pub data: usize,
}

pub struct CountdownCard {
    pub root: Obj,
    button: Obj,
    time: Obj,
    rolling_time: Option<RollingNumber>,
    ring: Option<Ring>,
    bar: Option<ProgressBar>,
    displayed: [u8; 8],
    state: CardState,
}

impl CountdownCard {
    #[deprecated(note = "Use CountdownCard::new_with_options and CardOptions")]
    pub unsafe fn new(
        parent: Obj,
        y: i32,
        initial: [u8; 8],
        subtitle: &str,
        actions: CardActions,
    ) -> Option<Self> {
        unsafe {
            Self::new_with_options(
                parent,
                y,
                initial,
                subtitle,
                actions,
                CardOptions::default(),
            )
        }
    }

    pub unsafe fn new_with_options(
        parent: Obj,
        y: i32,
        initial: [u8; 8],
        subtitle: &str,
        actions: CardActions,
        options: CardOptions,
    ) -> Option<Self> {
        let profile = super::display_profile();
        let bounds = profile.viewport.scroll_bounds();
        let (x, width) = if profile == DisplayProfile::REDMI_WATCH {
            (bounds.x, bounds.w)
        } else {
            (4, default_width())
        };
        let show_subtitle = options.show_subtitle && (!super::is_band_11() || !subtitle.is_empty());
        let area = Rect::new(x, y, width, height(show_subtitle));
        unsafe { Self::new_in(parent, area, initial, subtitle, actions, options) }
    }

    /// Builds an action card at the given column width and position.
    ///
    /// # Safety
    /// Call on the UI thread with a live parent.
    pub unsafe fn new_in(
        parent: Obj,
        mut area: Rect,
        initial: [u8; 8],
        subtitle: &str,
        actions: CardActions,
        options: CardOptions,
    ) -> Option<Self> {
        if super::is_band_11() {
            return unsafe { Self::new_band(parent, area, initial, subtitle, actions, options) };
        }
        let viewport = super::display_profile().viewport;
        let redmi = viewport == DisplayProfile::REDMI_WATCH.viewport;
        let spacing = CardSpacing::for_viewport(viewport);
        area.h = area.h.max(height(options.show_subtitle));
        let (text_x, width, title_y, title_line, line, subtitle_y, button_x, button_y) = if redmi {
            let text_x = spacing.padding_y + 8;
            let button_x = area.w - spacing.padding_y - 70;
            let title_line = viewport.apx(Apx::from_halves(11));
            let line = viewport.apx(Apx::new(5));
            let text_height = title_line + if options.show_subtitle { line + 2 } else { 0 };
            let title_y = (area.h - text_height) / 2;
            (
                text_x,
                button_x - 5 - spacing.gap - 8 - text_x,
                title_y,
                title_line,
                line,
                title_y + title_line + 2,
                button_x,
                (area.h - 70) / 2,
            )
        } else {
            (
                22,
                area.w - 123,
                if options.show_subtitle {
                    16
                } else {
                    (area.h - LINE_HEIGHT) / 2
                },
                LINE_HEIGHT,
                LINE_HEIGHT,
                SECOND_LINE_Y,
                area.w - 84,
                TIMER_BUTTON_Y,
            )
        };
        if parent.is_null() || width <= 0 {
            return None;
        }
        unsafe {
            let card = lv::card_in(parent, area);
            if card.is_null() {
                return None;
            }
            lv::inspect_name(card, c"AerisUI.CountdownCard");
            apply_dimming(card, options.dimmed);
            let rolling_time = RollingNumber::fixed(
                card,
                Rect::new(text_x, title_y, width, title_line),
                countdown_text(&initial),
                countdown_px(),
                false,
            );
            let label = if rolling_time.is_none() {
                let text = core::str::from_utf8(&initial).unwrap_or_default();
                text_apx(
                    card,
                    text,
                    text_x,
                    title_y,
                    width,
                    title_line,
                    Color::PrimaryText.resolve(),
                    Font::Demibold32,
                    TextSize::Heading.apx(),
                )
            } else {
                NULL
            };
            if options.show_subtitle {
                let subtitle = text(
                    card,
                    subtitle,
                    text_x,
                    subtitle_y,
                    width,
                    line,
                    Color::SecondaryText.resolve(),
                    false,
                );
                if !subtitle.is_null() {
                    lvx_label_set_long_mode(subtitle, 1);
                }
            }
            let button = lv::image(card, assets::CARD_TIMER_START, button_x, button_y);
            if button.is_null() {
                lvx_object_delete(card);
                return None;
            }
            lvx_object_clear_flag(button, lv::CLICKABLE);
            lvx_event_add(card, actions.open, EVENT_SHORT_CLICKED, actions.data as Obj);
            lvx_event_add(card, actions.menu, EVENT_LONG_PRESSED, actions.data as Obj);
            add_timer_button_hit_area(card, actions, button_x, button_y);
            Some(Self {
                root: card,
                button,
                time: label,
                rolling_time,
                ring: Ring::card(button),
                bar: None,
                displayed: initial,
                state: CardState::Ready,
            })
        }
    }

    unsafe fn new_band(
        parent: Obj,
        area: Rect,
        initial: [u8; 8],
        subtitle: &str,
        actions: CardActions,
        options: CardOptions,
    ) -> Option<Self> {
        let width = area.w;
        let show_subtitle = options.show_subtitle && !subtitle.is_empty();
        let height = height(show_subtitle).max(area.h);
        let title_line = band_title_line();
        let line_height = band::line_height();
        let content_height = title_line + if show_subtitle { 2 + line_height } else { 0 };
        let button_x = width - 20 - 30;
        let text_width = button_x - 20 - 10;
        unsafe {
            let card = band::surface(parent, Rect::new(area.x, area.y, width, height));
            if card.is_null() {
                return None;
            }
            lv::inspect_name(card, c"AerisUI.CountdownCard");
            apply_dimming(card, options.dimmed);
            let rolling_time = RollingNumber::fixed(
                card,
                Rect::new(20, band::PAD_Y, text_width, title_line),
                countdown_text(&initial),
                countdown_px(),
                false,
            );
            let time = if rolling_time.is_none() {
                text_apx(
                    card,
                    core::str::from_utf8(&initial).unwrap_or_default(),
                    20,
                    band::PAD_Y,
                    text_width,
                    title_line,
                    Color::PrimaryText.resolve(),
                    Font::Medium28,
                    TextSize::Heading.apx(),
                )
            } else {
                NULL
            };
            if show_subtitle {
                let label = text(
                    card,
                    subtitle,
                    20,
                    band::PAD_Y + title_line + 2,
                    text_width,
                    line_height,
                    Color::SecondaryText.resolve_or(0xAAAAAA),
                    false,
                );
                if !label.is_null() {
                    lvx_label_set_long_mode(label, 1);
                }
            }
            let button = band::image(
                card,
                assets::BAND11_PLAY,
                button_x,
                band::PAD_Y + (content_height - 30) / 2,
            );
            let hit = container(card, button_x - 7, band::PAD_Y, 44, content_height.max(44));
            let bar = ProgressBar::new_with_options(
                card,
                Rect::new(
                    18,
                    height - band::PAD_Y - 6 - BAND_BAR_HEIGHT,
                    width - 36,
                    BAND_BAR_HEIGHT,
                ),
                0xFFFFFF,
                Color::Ring.resolve(),
                ProgressBarOptions::default(),
            );
            if button.is_null() || hit.is_null() || bar.is_none() {
                lvx_object_delete(card);
                return None;
            }
            lvx_event_add(card, actions.open, EVENT_SHORT_CLICKED, actions.data as Obj);
            lvx_event_add(card, actions.menu, EVENT_LONG_PRESSED, actions.data as Obj);
            lvx_object_add_flag(hit, lv::CLICKABLE);
            lvx_event_add(
                hit,
                actions.toggle,
                EVENT_SHORT_CLICKED,
                actions.data as Obj,
            );
            lvx_event_add(hit, actions.menu, EVENT_LONG_PRESSED, actions.data as Obj);
            Some(Self {
                root: card,
                button,
                time,
                rolling_time,
                ring: None,
                bar,
                displayed: initial,
                state: CardState::Ready,
            })
        }
    }

    pub fn render(
        &mut self,
        bytes: [u8; 8],
        state: CardState,
        ring_steps: u32,
        animate_digits: bool,
    ) -> bool {
        let mut moving = false;
        if self.state != state {
            let path = if self.bar.is_some() {
                match state {
                    CardState::Ready => assets::BAND11_PLAY,
                    CardState::Paused => assets::BAND11_RESUME,
                    CardState::Running => assets::BAND11_PAUSE,
                }
            } else {
                lv::style(self.button, 28, 0);
                lv::style(
                    self.button,
                    lv::BG_OPA,
                    if state == CardState::Ready { 0 } else { 128 },
                );
                lv::style(self.button, 12, 35);
                match state {
                    CardState::Ready => assets::CARD_TIMER_START,
                    CardState::Paused => assets::CARD_TIMER_PLAY,
                    CardState::Running => assets::CARD_TIMER_PAUSE,
                }
            };
            unsafe { lv::set_image_source(self.button, path) };
            self.state = state;
        }
        if bytes != self.displayed {
            if let Some(time) = &mut self.rolling_time {
                moving = time
                    .set(countdown_text(&bytes), anim::now_ms(), animate_digits)
                    .unwrap_or(false);
            } else if !self.time.is_null() {
                let mut label = [0; 9];
                label[..8].copy_from_slice(&bytes);
                unsafe { lvx_label_set_text(self.time, label.as_ptr()) };
            }
            self.displayed = bytes;
        } else if !animate_digits {
            self.finish();
        }
        let progress = if state == CardState::Ready {
            0
        } else {
            ring_steps
        };
        if let Some(ring) = &mut self.ring {
            ring.set(progress);
        }
        if let Some(bar) = &mut self.bar {
            bar.set(progress);
        }
        moving
    }

    /// 设置计时按钮进度环的 RGB 色值。
    pub fn set_ring_color(&self, color: u32) {
        if let Some(ring) = &self.ring {
            ring.set_color(color);
        }
        if let Some(bar) = &self.bar {
            bar.set_colors(0xFFFFFF, color);
        }
    }

    pub fn draw(&mut self, now: u32) -> bool {
        self.rolling_time
            .as_mut()
            .is_some_and(|time| time.draw(now))
    }

    pub fn finish(&mut self) {
        if let Some(time) = &mut self.rolling_time {
            time.finish();
        }
    }
}
fn countdown_text(bytes: &[u8; 8]) -> &[u8] {
    let end = bytes
        .iter()
        .position(|&byte| byte == 0)
        .unwrap_or(bytes.len());
    &bytes[..end]
}

unsafe fn add_timer_button_hit_area(card: Obj, actions: CardActions, x: i32, y: i32) {
    const BANDS: [(i32, i32); 13] = [
        (2, 20),
        (4, 30),
        (4, 42),
        (6, 52),
        (6, 60),
        (8, 66),
        (8, 68),
        (8, 66),
        (6, 60),
        (6, 52),
        (4, 42),
        (4, 30),
        (2, 20),
    ];
    let mut y = y + 1;
    for (height, width) in BANDS {
        let hit = unsafe { container(card, x + (70 - width) / 2, y, width, height) };
        if !hit.is_null() {
            unsafe {
                lvx_object_add_flag(hit, lv::CLICKABLE);
                lvx_event_add(
                    hit,
                    actions.toggle,
                    EVENT_SHORT_CLICKED,
                    actions.data as Obj,
                );
                lvx_event_add(hit, actions.menu, EVENT_LONG_PRESSED, actions.data as Obj);
            }
        }
        y += height;
    }
}
