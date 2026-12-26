//! 卡片文字、状态卡片和分层选择控件。

use super::{
    anim, assets, band_cards as band,
    lv::{self, Font, Obj},
};
use crate::card::{CardSpacing, Transition, REDMI_CARD_MIN_HEIGHT};
use crate::geometry::{DisplayProfile, Rect};
use crate::theme::{ButtonTheme, Color};
use canopus_target_private::*;

pub const WIDTH: i32 = 328;
pub const CARD_TEXT_PX: i32 = 25;
pub const CARD_TEXT_SIZE: crate::Apx = crate::Apx::new(4);
pub(super) const TEXT_CAPACITY: usize = 255;

pub fn card_text_px() -> i32 {
    super::display_profile().viewport.apx(CARD_TEXT_SIZE)
}
const NULL: Obj = core::ptr::null_mut();
pub const LINE_HEIGHT: i32 = 32;
pub const SECOND_LINE_Y: i32 = 16 + LINE_HEIGHT + 1;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CardOptions {
    pub show_subtitle: bool,
    pub dimmed: bool,
}

impl Default for CardOptions {
    fn default() -> Self {
        Self {
            show_subtitle: true,
            dimmed: false,
        }
    }
}

pub(super) fn apply_dimming(root: Obj, dimmed: bool) {
    if dimmed {
        super::scroll_reveal::opacity(root, 128);
    }
}

#[derive(Clone, Copy)]
enum ChoiceKind {
    Toggle,
    Radio,
    BandToggle,
    BandRadio,
}

#[derive(Clone, Copy)]
pub struct Choice {
    #[cfg(target_os = "emscripten")]
    card: Obj,
    on: Obj,
    off: Obj,
    thumb: Obj,
    transition: Transition,
    kind: ChoiceKind,
}

const EMPTY_CHOICE: Choice = Choice {
    #[cfg(target_os = "emscripten")]
    card: NULL,
    on: NULL,
    off: NULL,
    thumb: NULL,
    transition: Transition::new(false),
    kind: ChoiceKind::Toggle,
};

pub unsafe fn container(parent: Obj, x: i32, y: i32, width: i32, height: i32) -> Obj {
    unsafe {
        let object = lv::background(parent, width, height, 0, 0);
        if !object.is_null() {
            lvx_object_align(object, 1, x, y);
            lvx_object_clear_flag(object, lv::CLICKABLE | lv::SCROLLABLE);
            lv::style(object, lv::BG_OPA, 0);
        }
        object
    }
}

pub unsafe fn text_font(
    parent: Obj,
    value: &str,
    x: i32,
    y: i32,
    width: i32,
    height: i32,
    color: u32,
    font: Font,
    px: i32,
) -> Obj {
    // 固定文案在栈上补终止符，LVGL 会复制文本。
    let mut bytes = [0u8; TEXT_CAPACITY + 1];
    let length = value.floor_char_boundary(value.len().min(bytes.len() - 1));
    bytes[..length].copy_from_slice(&value.as_bytes()[..length]);
    unsafe {
        let object = lv::label(parent, &bytes, x, y, width, height, color, font);
        lv::style(object, 94, 1);
        lv::text_px(object, width, height, 1, font, px);
        object
    }
}

pub unsafe fn text(
    parent: Obj,
    value: &str,
    x: i32,
    y: i32,
    width: i32,
    height: i32,
    color: u32,
    medium: bool,
) -> Obj {
    let font = if medium {
        Font::Medium24
    } else {
        Font::Small24
    };
    unsafe {
        text_apx(
            parent,
            value,
            x,
            y,
            width,
            height,
            color,
            font,
            CARD_TEXT_SIZE,
        )
    }
}

pub unsafe fn text_apx(
    parent: Obj,
    value: &str,
    x: i32,
    y: i32,
    width: i32,
    height: i32,
    color: u32,
    font: Font,
    size: crate::Apx,
) -> Obj {
    let viewport = super::display_profile().viewport;
    let object = unsafe {
        text_font(
            parent,
            value,
            x,
            y,
            width,
            height,
            color,
            font,
            viewport.apx(size),
        )
    };
    lv::inspect_text_apx(object, viewport, size);
    object
}

pub unsafe fn pair_font(
    parent: Obj,
    title: &str,
    subtitle: &str,
    width: i32,
    secondary: u32,
    font: Font,
    px: i32,
) -> Obj {
    unsafe { pair_labels(parent, title, subtitle, width, secondary, font, px).0 }
}

unsafe fn pair_labels(
    parent: Obj,
    title: &str,
    subtitle: &str,
    width: i32,
    secondary: u32,
    font: Font,
    px: i32,
) -> (Obj, Obj) {
    unsafe {
        let label = text_font(
            parent,
            title,
            22,
            16,
            width,
            LINE_HEIGHT,
            Color::PrimaryText.resolve(),
            font,
            px,
        );
        let detail = text(
            parent,
            subtitle,
            22,
            SECOND_LINE_Y,
            width,
            LINE_HEIGHT,
            secondary,
            false,
        );
        if !detail.is_null() {
            lvx_label_set_long_mode(detail, 1);
        }
        (label, detail)
    }
}

pub unsafe fn pair(parent: Obj, title: &str, subtitle: &str, width: i32, secondary: u32) -> Obj {
    unsafe {
        let label = pair_font(
            parent,
            title,
            subtitle,
            width,
            secondary,
            Font::Medium24,
            card_text_px(),
        );
        lv::inspect_text_apx(label, super::display_profile().viewport, CARD_TEXT_SIZE);
        label
    }
}

unsafe fn card_labels(
    card: Obj,
    title: &str,
    subtitle: &str,
    width: i32,
    secondary: u32,
    options: CardOptions,
) -> (Obj, Obj) {
    if options.show_subtitle {
        return unsafe {
            let pair = pair_labels(
                card,
                title,
                subtitle,
                width,
                secondary,
                Font::Medium24,
                card_text_px(),
            );
            lv::inspect_text_apx(pair.0, super::display_profile().viewport, CARD_TEXT_SIZE);
            pair
        };
    }
    (
        unsafe {
            text(
                card,
                title,
                22,
                (lv::CARD_HEIGHT - LINE_HEIGHT) / 2,
                width,
                LINE_HEIGHT,
                Color::PrimaryText.resolve(),
                true,
            )
        },
        NULL,
    )
}

pub(super) fn default_width() -> i32 {
    if super::is_band_11() {
        super::display_profile().viewport.bounds().w - 8
    } else {
        WIDTH
    }
}

pub(super) fn stacked_text<'a>(
    width: i32,
    title: &'a str,
    subtitle: &'a str,
    options: CardOptions,
) -> band::Text<'a> {
    band::Text::new(
        title,
        options
            .show_subtitle
            .then_some(subtitle)
            .filter(|value| !value.is_empty()),
        width - 2 * band::TEXT_INSET,
    )
}

/// Returns the row height for a toggle or single-choice card.
pub fn choice_height(width: i32, title: &str, subtitle: &str, options: CardOptions) -> i32 {
    if super::is_band_11() {
        band::stacked_height(
            &stacked_text(width, title, subtitle, options),
            band::CONTROL_SIZE,
        )
    } else if super::display_profile() == DisplayProfile::REDMI_WATCH {
        RedmiListRow::measure(width, title, subtitle, options).height
    } else {
        lv::CARD_HEIGHT
    }
}

/// Returns the row height for a toggle, accounting for its wider control.
pub fn toggle_height(width: i32, title: &str, subtitle: &str, options: CardOptions) -> i32 {
    if super::display_profile() == DisplayProfile::REDMI_WATCH {
        RedmiListRow::with_control(width, title, subtitle, options, Some(81)).height
    } else {
        choice_height(width, title, subtitle, options)
    }
}

pub(super) struct RedmiListRow {
    pub height: i32,
    pub indicator_x: i32,
    title_height: i32,
    subtitle_height: i32,
    text_x: i32,
    text_width: i32,
}

impl RedmiListRow {
    pub fn measure(width: i32, title: &str, subtitle: &str, options: CardOptions) -> Self {
        Self::with_control(width, title, subtitle, options, Some(40))
    }

    fn with_control(
        width: i32,
        title: &str,
        subtitle: &str,
        options: CardOptions,
        control: Option<i32>,
    ) -> Self {
        let viewport = DisplayProfile::REDMI_WATCH.viewport;
        let spacing = CardSpacing::for_viewport(viewport);
        let indicator_x = width - spacing.padding_x - control.unwrap_or(0);
        let text_x = spacing.padding_x + 4;
        let gap = if control.is_some() { spacing.gap } else { 0 };
        let text_width = (indicator_x - gap - 4 - text_x).max(1);
        let px = crate::TextSize::Body.pixels(viewport);
        let title_height = wrapped_text(title, text_width, px, false).1;
        let subtitle_height = if options.show_subtitle && !subtitle.is_empty() {
            wrapped_text(subtitle, text_width, px, false).1
        } else {
            0
        };
        let text_height = title_height + subtitle_height + 2 * i32::from(subtitle_height > 0);
        let height = (2 * spacing.padding_y + text_height).max(REDMI_CARD_MIN_HEIGHT);
        Self {
            height,
            indicator_x,
            title_height,
            subtitle_height,
            text_x,
            text_width,
        }
    }

    unsafe fn mount_choice(&self, card: Obj, width: i32, title: &str, subtitle: &str) -> i32 {
        let [_, y1, _, y2] = unsafe { lvx_object_coords(card) };
        let height = (y2 - y1 + 1).max(self.height);
        let spacing = CardSpacing::for_viewport(DisplayProfile::REDMI_WATCH.viewport);
        unsafe {
            lvx_object_set_size(card, width, height);
            lv::style(card, lv::RADIUS, spacing.radius);
            self.labels(card, height, title, subtitle);
        }
        height
    }

    pub unsafe fn labels(&self, card: Obj, height: i32, title: &str, subtitle: &str) -> (Obj, Obj) {
        let gap = 2 * i32::from(self.subtitle_height > 0);
        let y = (height - self.title_height - self.subtitle_height - gap) / 2;
        let heading = unsafe {
            text(
                card,
                title,
                self.text_x,
                y,
                self.text_width,
                self.title_height,
                Color::PrimaryText.resolve(),
                false,
            )
        };
        let detail = if self.subtitle_height == 0 {
            NULL
        } else {
            unsafe {
                text(
                    card,
                    subtitle,
                    self.text_x,
                    y + self.title_height + gap,
                    self.text_width,
                    self.subtitle_height,
                    Color::SecondaryText.resolve(),
                    false,
                )
            }
        };
        (heading, detail)
    }
}

impl Choice {
    #[deprecated(note = "Use Choice::toggle and CardOptions")]
    pub unsafe fn switch(card: Obj, title: &str, subtitle: &str, selected: bool) -> Self {
        unsafe { Self::toggle(card, title, subtitle, selected, CardOptions::default()) }
    }

    pub unsafe fn toggle(
        card: Obj,
        title: &str,
        subtitle: &str,
        checked: bool,
        options: CardOptions,
    ) -> Self {
        unsafe { Self::toggle_in(card, default_width(), title, subtitle, checked, options) }
    }

    pub unsafe fn toggle_in(
        card: Obj,
        width: i32,
        title: &str,
        subtitle: &str,
        checked: bool,
        options: CardOptions,
    ) -> Self {
        if super::is_band_11() {
            return unsafe {
                Self::band_choice(
                    card,
                    width,
                    title,
                    subtitle,
                    checked,
                    options,
                    ChoiceKind::BandToggle,
                )
            };
        }
        let mut entry = Self {
            #[cfg(target_os = "emscripten")]
            card,
            transition: Transition::new(checked),
            ..EMPTY_CHOICE
        };
        unsafe {
            let (control_x, height) = if super::display_profile() == DisplayProfile::REDMI_WATCH {
                let row = RedmiListRow::with_control(width, title, subtitle, options, Some(81));
                (
                    row.indicator_x,
                    row.mount_choice(card, width, title, subtitle),
                )
            } else {
                let (heading, detail) = card_labels(
                    card,
                    title,
                    subtitle,
                    (width - if width == WIDTH { 147 } else { 125 }).max(1),
                    Color::SecondaryText.resolve(),
                    options,
                );
                if width != WIDTH {
                    truncate_labels(heading, detail);
                }
                (width - 99, lv::CARD_HEIGHT)
            };
            apply_dimming(card, options.dimmed);
            let control = container(card, control_x, (height - 40) / 2, 81, 40);
            if !control.is_null() {
                lv::inspect_name(control, c"AerisUI.Switch");
                entry.off = lv::image(control, assets::CARD_SWITCH_OFF_BG, 0, 0);
                entry.on = lv::image(control, assets::CARD_SWITCH_ON_BG, 0, 0);
                entry.thumb = lv::image(control, assets::CARD_SWITCH_THUMB, 5, 5);
                if crate::theme::compiled().is_none() {
                    lv::recolor(entry.on, Color::Switch.resolve());
                }
                for object in [entry.off, entry.on, entry.thumb] {
                    if !object.is_null() {
                        lvx_object_clear_flag(object, lv::CLICKABLE | lv::SCROLLABLE);
                    }
                }
            }
        }
        lv::reload_value(card, i32::from(checked));
        render_choice(&entry);
        entry
    }

    #[deprecated(note = "Use Choice::single_choice and CardOptions")]
    pub unsafe fn radio(card: Obj, title: &str, subtitle: &str, selected: bool) -> Self {
        unsafe { Self::single_choice(card, title, subtitle, selected, CardOptions::default()) }
    }

    pub unsafe fn single_choice(
        card: Obj,
        title: &str,
        subtitle: &str,
        selected: bool,
        options: CardOptions,
    ) -> Self {
        unsafe { Self::single_choice_in(card, default_width(), title, subtitle, selected, options) }
    }

    pub unsafe fn single_choice_in(
        card: Obj,
        width: i32,
        title: &str,
        subtitle: &str,
        selected: bool,
        options: CardOptions,
    ) -> Self {
        if super::is_band_11() {
            return unsafe {
                Self::band_choice(
                    card,
                    width,
                    title,
                    subtitle,
                    selected,
                    options,
                    ChoiceKind::BandRadio,
                )
            };
        }
        let redmi = super::display_profile() == DisplayProfile::REDMI_WATCH;
        let mut entry = Self {
            #[cfg(target_os = "emscripten")]
            card,
            transition: Transition::new(selected),
            kind: ChoiceKind::Radio,
            ..EMPTY_CHOICE
        };
        unsafe {
            let (indicator_x, height) = if redmi {
                let row = RedmiListRow::measure(width, title, subtitle, options);
                (row.indicator_x, row.mount_choice(card, width, title, subtitle))
            } else {
                let (heading, detail) = card_labels(
                    card,
                    title,
                    subtitle,
                    (width - 104).max(1),
                    Color::SecondaryText.resolve(),
                    options,
                );
                if width != WIDTH {
                    truncate_labels(heading, detail);
                }
                (width - 58, lv::CARD_HEIGHT)
            };
            apply_dimming(card, options.dimmed);
            entry.off = container(card, indicator_x, (height - 40) / 2, 40, 40);
            if !entry.off.is_null() {
                lv::inspect_name(entry.off, c"AerisUI.Radio");
                entry.on = lv::dot(entry.off, 0, 0, 40, 255);
                lv::style(entry.on, lv::BG_COLOR, Color::Accent.resolve());
                entry.thumb = lv::dot(entry.off, 10, 10, 20, 255);
                lv::style(entry.off, 28, 0xFFFFFF);
                lv::style(entry.off, lv::BG_OPA, 26);
                lv::style(entry.off, 12, 20);
            }
        }
        lv::reload_value(card, i32::from(selected));
        render_choice(&entry);
        entry
    }

    unsafe fn band_choice(
        card: Obj,
        width: i32,
        title: &str,
        subtitle: &str,
        selected: bool,
        options: CardOptions,
        kind: ChoiceKind,
    ) -> Self {
        let mut entry = Self {
            #[cfg(target_os = "emscripten")]
            card,
            transition: Transition::new(selected),
            kind,
            ..EMPTY_CHOICE
        };
        if card.is_null() || width <= 2 * band::TEXT_INSET {
            return entry;
        }
        let labels = stacked_text(width, title, subtitle, options);
        let height = band::stacked_height(&labels, band::CONTROL_SIZE);
        let top = (height - band::CONTROL_SIZE - band::GAP - labels.height()) / 2;
        unsafe {
            band::fill(card, width, height);
            lv::style(card, lv::TRANSFORM_PIVOT_X, (width / 2) as u32);
            super::scroll_reveal::set_resting_pivot_y(card, (height / 2) as u32);
            labels.mount(
                card,
                band::TEXT_INSET,
                top + band::CONTROL_SIZE + band::GAP,
                255,
            );
            match kind {
                ChoiceKind::BandToggle => {
                    let control = container(card, (width - 64) / 2, top, 64, 32);
                    lv::inspect_name(control, c"AerisUI.Switch");
                    if !control.is_null() {
                        entry.off = band::image(control, assets::BAND11_SWITCH_OFF, 0, 0);
                        entry.on = band::image(control, assets::BAND11_SWITCH_ON, 0, 0);
                        entry.thumb = band::image(control, assets::BAND11_SWITCH_THUMB, 4, 4);
                        if crate::theme::compiled().is_none() {
                            lv::recolor(entry.on, Color::Switch.resolve());
                        }
                    }
                }
                ChoiceKind::BandRadio => {
                    entry.off = lv::dot(card, (width - 32) / 2, top, 32, 26);
                    lv::inspect_name(entry.off, c"AerisUI.Radio");
                    if !entry.off.is_null() {
                        entry.on = lv::dot(entry.off, 0, 0, 32, 255);
                        lv::style(entry.on, lv::BG_COLOR, Color::Accent.resolve());
                        entry.thumb = lv::dot(entry.off, 7, 7, 18, 255);
                    }
                    for object in [entry.off, entry.on, entry.thumb] {
                        if !object.is_null() {
                            lvx_object_clear_flag(object, lv::CLICKABLE | lv::SCROLLABLE);
                        }
                    }
                }
                _ => unreachable!(),
            }
        }
        apply_dimming(card, options.dimmed);
        lv::reload_value(card, i32::from(selected));
        render_choice(&entry);
        entry
    }

    pub fn set_selected(&mut self, selected: bool) {
        self.transition = Transition::new(selected);
        #[cfg(target_os = "emscripten")]
        lv::reload_value(self.card, i32::from(selected));
        render_choice(self);
    }

    pub fn animate_to(&mut self, selected: bool) {
        self.transition.retarget(selected, anim::now_ms());
        #[cfg(target_os = "emscripten")]
        lv::reload_value(self.card, i32::from(selected));
    }

    pub fn draw(&mut self, now: u32) -> bool {
        let previous = self.transition.value;
        let moving = self.transition.sample(now);
        if previous != self.transition.value {
            render_choice(self);
        }
        moving
    }
}

fn render_choice(entry: &Choice) {
    let amount = entry.transition.value;
    lv::style(entry.on, lv::OPA, (255 * amount / 1000) as u32);
    match entry.kind {
        ChoiceKind::Radio | ChoiceKind::BandRadio => {
            let (outer, inner) = if matches!(entry.kind, ChoiceKind::BandRadio) {
                (32, 18)
            } else {
                (40, 22)
            };
            let size = inner * amount / 1000;
            if !entry.thumb.is_null() {
                unsafe {
                    lvx_set_hidden(entry.thumb, u32::from(size == 0));
                    lvx_object_set_size(entry.thumb, size.max(1), size.max(1));
                    let offset = (outer - size) / 2;
                    lvx_object_align(entry.thumb, 1, offset, offset);
                }
            }
        }
        ChoiceKind::Toggle | ChoiceKind::BandToggle => {
            let travel = if matches!(entry.kind, ChoiceKind::BandToggle) {
                20
            } else {
                27
            };
            lv::style(entry.off, lv::OPA, (255 * (1000 - amount) / 1000) as u32);
            lv::style(
                entry.thumb,
                lv::TRANSLATE_X,
                (travel * amount / 1000) as u32,
            );
            lv::style(entry.thumb, lv::OPA, (153 + 102 * amount / 1000) as u32);
        }
    }
}

#[deprecated(note = "Use cards::switcher")]
pub unsafe fn stepper(parent: Obj, y: i32, on_step: LvxEventCallback) -> (Obj, Obj) {
    unsafe { switcher(parent, y, on_step) }
}

/// Returns the row and its current-value label. Click data 0 means previous, 1 means next.
pub unsafe fn switcher(parent: Obj, y: i32, on_step: LvxEventCallback) -> (Obj, Obj) {
    if super::is_band_11() {
        let width = default_width();
        let viewport = super::display_profile().viewport;
        let height = band::line_height() + 2 * band::PAD_Y;
        unsafe {
            let row = container(parent, 4, y, width, height);
            if row.is_null() {
                return (row, row);
            }
            lv::inspect_name(row, c"AerisUI.Stepper");
            let hit_width = 48;
            let label = lv::label(
                row,
                b"\0",
                hit_width,
                band::PAD_Y,
                width - 2 * hit_width,
                band::line_height(),
                Color::PrimaryText.resolve_or(0xDDDDDD),
                Font::Small24,
            );
            lv::text_apx_in(
                label,
                viewport,
                width - 2 * hit_width,
                band::line_height(),
                2,
                Font::Small24,
                CARD_TEXT_SIZE,
            );
            for (index, (x, art)) in [
                (band::INSET - 6, assets::EDITOR_STAGE_PREV),
                (
                    width - band::INSET + 6 - hit_width,
                    assets::EDITOR_STAGE_NEXT,
                ),
            ]
            .into_iter()
            .enumerate()
            {
                let hit = container(row, x, 0, hit_width, height);
                if !hit.is_null() {
                    lv::image_child(hit, art, (hit_width - 32) / 2, (height - 32) / 2);
                    anim::attach(hit, hit_width / 2, height / 2, anim::Feedback::Scale);
                    lv::bind(hit, on_step, index);
                }
            }
            return (row, label);
        }
    }
    unsafe {
        let row = container(parent, 4, y, 328, 65);
        lv::inspect_name(row, c"AerisUI.Stepper");
        if row.is_null() {
            return (row, row);
        }
        let label = lv::label(row, b"\0", 65, 16, 198, 33, 0xDDDDDD, Font::Small24);
        for (index, (x, image)) in [
            (1, assets::EDITOR_STAGE_PREV),
            (262, assets::EDITOR_STAGE_NEXT),
        ]
        .into_iter()
        .enumerate()
        {
            let hit = container(row, x, 0, 65, 65);
            if !hit.is_null() {
                lv::image_child(hit, image, 16, 16);
                anim::attach(hit, 32, 32, anim::Feedback::Scale);
                lv::bind(hit, on_step, index);
            }
        }
        (row, label)
    }
}

pub unsafe fn switch_row(list: Obj, y: i32, title: &str, on_click: LvxEventCallback) {
    unsafe {
        let row = lv::background(list, 328, 68, 0x1F1F1F, 34);
        lv::inspect_name(row, c"AerisUI.SwitchRow");
        if !row.is_null() {
            lvx_object_align(row, 1, 4, y);
            lvx_object_clear_flag(row, lv::SCROLLABLE);
            anim::attach(row, 164, 34, anim::Feedback::Scale);
            lv::label(
                row,
                title.as_bytes(),
                0,
                18,
                328,
                32,
                Color::PrimaryText.resolve(),
                Font::Medium24,
            );
            lv::bind(row, on_click, 0);
        }
    }
}

#[deprecated(note = "Use cards::status_card_with_options and StatusCardOptions")]
pub unsafe fn status_card(parent: Obj, y: i32, title: &str, subtitle: &str) -> Obj {
    let style = StatusCardStyle::from_theme();
    if super::is_band_11() || style == StatusCardStyle::Simple {
        return unsafe {
            status_card_in(
                parent,
                Rect::new(4, y, default_width(), lv::CARD_HEIGHT),
                title,
                subtitle,
                style,
                StatusCardOptions {
                    show_disclosure_indicator: false,
                    ..StatusCardOptions::default()
                },
            )
        };
    }
    unsafe {
        legacy_status_card(
            parent,
            y,
            title,
            subtitle,
            assets::CARD_STATUS_SUCCESS,
            0xC3E5E1,
        )
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum StatusKind {
    #[default]
    Success,
    Warning,
    Error,
}

impl StatusKind {
    fn color(self) -> Color {
        match self {
            Self::Success => Color::Success,
            Self::Warning => Color::Warning,
            Self::Error => Color::Error,
        }
    }

    fn glass_icon(self) -> &'static [u8] {
        match self {
            Self::Success => assets::STATUS_SUCCESS_ICON,
            Self::Warning => assets::STATUS_WARNING_ICON,
            Self::Error => assets::STATUS_ERROR_ICON,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum StatusCardStyle {
    #[default]
    Default,
    Simple,
}

impl StatusCardStyle {
    /// Selects the application-wide appearance set by `theme::apply`.
    pub fn from_theme() -> Self {
        match ButtonTheme::default() {
            ButtonTheme::Glass => Self::Default,
            ButtonTheme::Normal => Self::Simple,
        }
    }
}

pub const STATUS_CARD_HEIGHT: i32 = 128;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StatusCardOptions {
    pub kind: StatusKind,
    pub show_subtitle: bool,
    pub show_disclosure_indicator: bool,
}

impl Default for StatusCardOptions {
    fn default() -> Self {
        Self {
            kind: StatusKind::Success,
            show_subtitle: true,
            show_disclosure_indicator: true,
        }
    }
}

pub unsafe fn status_card_with_options(
    parent: Obj,
    y: i32,
    title: &str,
    subtitle: &str,
    options: StatusCardOptions,
) -> Obj {
    unsafe {
        status_card_with_style(
            parent,
            y,
            title,
            subtitle,
            StatusCardStyle::from_theme(),
            options,
        )
    }
}

/// Creates any of the six built-in status card styles. The caller owns click handling.
///
/// # Safety
/// Call on the UI thread with a valid parent object.
pub unsafe fn status_card_with_style(
    parent: Obj,
    y: i32,
    title: &str,
    subtitle: &str,
    style: StatusCardStyle,
    options: StatusCardOptions,
) -> Obj {
    let width = default_width();
    let height = if super::display_profile() == DisplayProfile::REDMI_WATCH {
        status_card_height(width, title, subtitle, style, options)
    } else {
        STATUS_CARD_HEIGHT
    };
    unsafe {
        status_card_in(
            parent,
            Rect::new(4, y, width, height),
            title,
            subtitle,
            style,
            options,
        )
    }
}

/// Places a status row in the available width. On REDMI Watch, the card can
/// grow beyond the assigned height when the text needs more room.
pub unsafe fn status_card_in(
    parent: Obj,
    area: Rect,
    title: &str,
    subtitle: &str,
    style: StatusCardStyle,
    options: StatusCardOptions,
) -> Obj {
    if super::is_band_11() {
        return unsafe { band_status_card(parent, area, title, subtitle, style, options) };
    }
    unsafe { wide_status_card(parent, area, title, subtitle, style, options, None) }
}

const STATUS_TEXT_X: i32 = 22;
const STATUS_ART_SIZE: i32 = 128;

// Keep only the line height and advances in firmware builds using system fonts.
const fn status_metrics(font: &[u8]) -> [u8; 101] {
    let mut metrics = [0; 101];
    metrics[0] = font[0];
    let mut glyph = 0;
    while glyph < 100 {
        metrics[glyph + 1] = font[4 + 7 * glyph];
        glyph += 1;
    }
    metrics
}

fn status_font_metrics(px: i32, medium: bool) -> &'static [u8; 101] {
    match (px, medium) {
        (27, true) => {
            const { &status_metrics(include_bytes!("../../assets/linoval-medium-27.font")) }
        }
        (27, false) => {
            const { &status_metrics(include_bytes!("../../assets/linoval-regular-27.font")) }
        }
        (30, true) => {
            const { &status_metrics(include_bytes!("../../assets/linoval-medium-30.font")) }
        }
        (30, false) => {
            const { &status_metrics(include_bytes!("../../assets/linoval-regular-30.font")) }
        }
        (_, true) => {
            const { &status_metrics(include_bytes!("../../assets/linoval-medium-25.font")) }
        }
        (_, false) => {
            const { &status_metrics(include_bytes!("../../assets/linoval-regular-25.font")) }
        }
    }
}

pub(super) fn wrapped_text(value: &str, width: i32, px: i32, medium: bool) -> (i32, i32) {
    let font = status_font_metrics(px, medium);
    let lines = band::wrapped_lines(value, width, |ch| match ch {
        ' '..='~' => i32::from(font[1 + ch as usize - 32]),
        '\t' => 2 * i32::from(font[1]),
        '\u{a0}' => i32::from(font[96]),
        '°' => i32::from(font[97]),
        '·' => i32::from(font[98]),
        '–' => i32::from(font[99]),
        '−' => i32::from(font[100]),
        _ => px,
    });
    (lines, lines * i32::from(font[0]))
}

struct WideStatusLayout {
    text_x: i32,
    text_width: i32,
    title_height: i32,
    detail_height: i32,
    height: i32,
    multiline: bool,
    center_icon: bool,
    icon_x: Option<i32>,
    disclosure: bool,
}

impl WideStatusLayout {
    fn measure(
        width: i32,
        title: &str,
        subtitle: &str,
        options: StatusCardOptions,
        medium: bool,
    ) -> Self {
        let viewport = super::display_profile().viewport;
        let redmi = viewport == DisplayProfile::REDMI_WATCH.viewport;
        let spacing = CardSpacing::for_viewport(viewport);
        let disclosure = options.show_disclosure_indicator && width >= 260;
        let text_x = if redmi {
            spacing.padding_x + 4
        } else {
            STATUS_TEXT_X
        };
        let icon_inset = if redmi {
            spacing.padding_x + 104 + 12
        } else {
            134
        };
        let icon_x = (width >= STATUS_ART_SIZE + 2 * text_x + 16)
            .then_some(width - icon_inset - if disclosure { 52 } else { 0 });
        let text_width = icon_x
            .map_or(width - 2 * text_x, |x| {
                x - 4 - text_x + if redmi { 12 - spacing.gap } else { 0 }
            })
            .max(1);
        let px = card_text_px();
        let measure = |value: &str, medium| {
            if value.is_empty() {
                return (0, 0);
            }
            wrapped_text(value, text_width, px, medium)
        };
        let (title_lines, title_height) = measure(title, medium);
        let (detail_lines, detail_height) =
            measure(if options.show_subtitle { subtitle } else { "" }, false);
        let multiline = title_lines + detail_lines > 2;
        let height = if redmi {
            let gap = 2 * i32::from(title_height > 0 && detail_height > 0);
            let text_height = title_height + detail_height + gap;
            (2 * spacing.padding_y + text_height).max(REDMI_CARD_MIN_HEIGHT)
        } else if multiline {
            STATUS_CARD_HEIGHT.max(title_height + detail_height + 2 + 2 * 12)
        } else {
            lv::CARD_HEIGHT
        };
        Self {
            text_x,
            text_width,
            title_height,
            detail_height,
            height,
            multiline,
            center_icon: redmi || multiline,
            icon_x,
            disclosure,
        }
    }
}

#[cfg(test)]
#[test]
fn wide_status_icon_layout_counts_visible_wrapped_lines() {
    let options = StatusCardOptions {
        show_disclosure_indicator: false,
        ..Default::default()
    };
    let measure = |title, subtitle, options| {
        WideStatusLayout::measure(WIDTH, title, subtitle, options, false)
    };
    let two = measure("Success", "Completed", options);
    assert!(!two.multiline);
    assert_eq!(two.height, lv::CARD_HEIGHT);
    assert!(!measure("First\nSecond", "", options).multiline);
    assert!(measure("First\nSecond", "Third", options).multiline);
    assert!(
        measure(
            "First",
            "This subtitle wraps onto several lines of text",
            options
        )
        .multiline
    );
    assert!(
        !measure(
            "First",
            "Second\nThird",
            StatusCardOptions {
                show_subtitle: false,
                ..options
            }
        )
        .multiline
    );
}

unsafe fn wide_status_icon(card: Obj, path: &[u8], x: i32, layout: &WideStatusLayout) {
    let y = if layout.center_icon {
        (layout.height - STATUS_ART_SIZE) / 2
    } else {
        0
    };
    let image = unsafe { lv::image(card, path, x, y) };
    if !image.is_null() {
        unsafe { lvx_object_clear_flag(image, lv::CLICKABLE | lv::SCROLLABLE) };
    }
}

unsafe fn wide_status_card(
    parent: Obj,
    area: Rect,
    title: &str,
    subtitle: &str,
    style: StatusCardStyle,
    options: StatusCardOptions,
    legacy: Option<(&[u8], u32)>,
) -> Obj {
    let mut layout = WideStatusLayout::measure(area.w, title, subtitle, options, legacy.is_some());
    let viewport = super::display_profile().viewport;
    let spacing = CardSpacing::for_viewport(viewport);
    let gap = 2 * i32::from(layout.title_height > 0 && layout.detail_height > 0);
    if viewport == DisplayProfile::REDMI_WATCH.viewport || layout.multiline {
        layout.height = layout.height.max(area.h);
    }
    let glass = style == StatusCardStyle::Default;
    let (simple_icon, stock_color, opacity) = match options.kind {
        StatusKind::Success => (assets::STATUS_SUCCESS_SIMPLE_ICON, 0x32BE61, 102),
        StatusKind::Warning => (assets::STATUS_WARNING_SIMPLE_ICON, 0xE2AB21, 89),
        StatusKind::Error => (assets::STATUS_ERROR_SIMPLE_ICON, 0xDB5038, 102),
    };
    let color = options.kind.color();
    // The original 98 px composites already contain the top-aligned, cropped symbol.
    let original_color = color.resolve() == color.default_rgb();
    let composite = legacy.filter(|_| !layout.multiline && original_color);
    unsafe {
        let card = if let Some((art, _)) = composite {
            lv::image(parent, art, area.x, area.y)
        } else {
            lv::background(
                parent,
                area.w,
                layout.height,
                color.hue_shift().rgb(stock_color),
                spacing.radius,
            )
        };
        if card.is_null() {
            return card;
        }
        lvx_object_align(card, 1, area.x, area.y);
        lv::inspect_name(card, c"AerisUI.StatusCard");
        super::scroll_reveal::track(parent, card, area.w, layout.height);
        lvx_object_clear_flag(card, lv::SCROLLABLE | lv::CLICKABLE);
        if composite.is_none() {
            lv::style(card, LV_STYLE_CLIP_CORNER, 1);
            if glass {
                draw_status_background(card, area.w, layout.height, options.kind);
            } else {
                lv::style(card, lv::BG_OPA, opacity);
            }
            if let Some(x) = layout.icon_x {
                let path = if glass {
                    options.kind.glass_icon()
                } else {
                    simple_icon
                };
                wide_status_icon(card, path, x, &layout);
            }
        }
        if layout.disclosure {
            lv::image_child(
                card,
                assets::STATUS_DISCLOSURE,
                area.w - 58,
                (layout.height - 40) / 2,
            );
        }
        let y = (layout.height - layout.title_height - layout.detail_height - gap) / 2;
        let primary = if legacy.is_some() {
            Color::PrimaryText.resolve()
        } else {
            0xFFFFFF
        };
        // The legacy subtitle colors are already composited against their stock
        // faces. On a new face, blend the text ink against each row at draw time.
        let stock_subtitle = match options.kind {
            StatusKind::Success => 0xC3E5E1,
            StatusKind::Warning => 0xFFE0B0,
            StatusKind::Error => 0xFFD2CE,
        };
        let (detail_color, detail_opacity) = match legacy {
            Some((_, secondary)) if original_color => (secondary, 255),
            Some((_, secondary)) if secondary != stock_subtitle => (secondary, 179),
            _ => (Color::SecondaryText.resolve_or(primary), 179),
        };
        for (value, top, height, color, medium, opacity) in [
            (
                title,
                y,
                layout.title_height,
                primary,
                legacy.is_some(),
                255,
            ),
            (
                subtitle,
                y + layout.title_height + gap,
                layout.detail_height,
                detail_color,
                false,
                detail_opacity,
            ),
        ] {
            if height > 0 {
                let label = text(
                    card,
                    value,
                    layout.text_x,
                    top,
                    layout.text_width,
                    height,
                    color,
                    medium,
                );
                if !label.is_null() {
                    lvx_label_set_long_mode(label, 0);
                    lv::style(label, lv::TEXT_OPA, opacity);
                }
            }
        }
        card
    }
}

const STATUS_ICON: i32 = 44;
const STATUS_MIN_HEIGHT: i32 = 118;
const DISCLOSURE_SIZE: i32 = 24;

fn band_status_text<'a>(
    width: i32,
    title: &'a str,
    subtitle: &'a str,
    options: StatusCardOptions,
) -> band::Text<'a> {
    let trailing = if options.show_disclosure_indicator {
        // The label's right inset can overlap the disclosure slot's empty left padding.
        DISCLOSURE_SIZE + band::GAP - 5
    } else {
        0
    };
    band::Text::new(
        title,
        options
            .show_subtitle
            .then_some(subtitle)
            .filter(|value| !value.is_empty()),
        width - 2 * band::TEXT_INSET - trailing,
    )
}

fn status_icon_gap(style: StatusCardStyle, options: StatusCardOptions) -> i32 {
    if style == StatusCardStyle::Default
        && options.kind == StatusKind::Error
        && options.show_disclosure_indicator
    {
        2 * band::GAP + 1
    } else {
        band::GAP
    }
}

/// Returns the height required by the status card's text and icon.
pub fn status_card_height(
    width: i32,
    title: &str,
    subtitle: &str,
    style: StatusCardStyle,
    options: StatusCardOptions,
) -> i32 {
    if super::is_band_11() {
        let text = band_status_text(width, title, subtitle, options);
        STATUS_MIN_HEIGHT
            .max(2 * band::PAD_Y + STATUS_ICON + status_icon_gap(style, options) + text.height())
    } else {
        WideStatusLayout::measure(width, title, subtitle, options, false).height
    }
}

unsafe fn band_status_card(
    parent: Obj,
    area: Rect,
    title: &str,
    subtitle: &str,
    style: StatusCardStyle,
    options: StatusCardOptions,
) -> Obj {
    if parent.is_null() || area.w <= 2 * band::TEXT_INSET + DISCLOSURE_SIZE + band::GAP {
        return NULL;
    }
    let height = status_card_height(area.w, title, subtitle, style, options);
    let labels = band_status_text(area.w, title, subtitle, options);
    let icon_gap = status_icon_gap(style, options);
    let top = (height - STATUS_ICON - icon_gap - labels.height()) / 2;
    let visual = match options.kind {
        StatusKind::Success => (
            assets::BAND11_STATUS_SUCCESS,
            assets::BAND11_STATUS_SUCCESS_SIMPLE,
            55,
            0x32BE61,
            102,
        ),
        StatusKind::Warning => (
            assets::BAND11_STATUS_WARNING,
            assets::BAND11_STATUS_WARNING_SIMPLE,
            58,
            0xE2AB21,
            89,
        ),
        StatusKind::Error => (
            assets::BAND11_STATUS_ERROR,
            assets::BAND11_STATUS_ERROR_SIMPLE,
            55,
            0xDB5038,
            102,
        ),
    };
    let (icon, simple_icon, icon_width, stock_color, opacity) = visual;
    let color = options.kind.color().hue_shift().rgb(stock_color);
    unsafe {
        let card = lv::background(parent, area.w, height, color, band::RADIUS);
        if card.is_null() {
            return card;
        }
        lvx_object_align(card, 1, area.x, area.y);
        lvx_object_clear_flag(card, lv::SCROLLABLE | lv::CLICKABLE);
        lv::inspect_name(card, c"AerisUI.StatusCard");
        super::scroll_reveal::track(parent, card, area.w, height);
        if style == StatusCardStyle::Simple {
            lv::style(card, lv::BG_OPA, opacity);
            lv::image_child(card, simple_icon, (area.w - 54) / 2, top - 5);
        } else {
            draw_status_background(card, area.w, height, options.kind);
            lv::image_child(card, icon, (area.w - icon_width) / 2, top - 5);
        }
        let text_y = top + STATUS_ICON + icon_gap;
        let text_height = labels.height();
        labels.mount(card, band::TEXT_INSET, text_y, 179);
        if options.show_disclosure_indicator {
            lv::image_child(
                card,
                assets::BAND11_CARET_RIGHT,
                area.w - band::INSET - DISCLOSURE_SIZE,
                text_y + (text_height - DISCLOSURE_SIZE) / 2,
            );
        }
        card
    }
}

unsafe fn draw_status_background(card: Obj, width: i32, height: i32, kind: StatusKind) {
    if let Some(stops) = kind.color().custom_status_gradient() {
        unsafe { draw_status_gradient(card, width, height, &stops) };
        return;
    }
    let original = match kind {
        StatusKind::Success => assets::STATUS_SUCCESS_BACKGROUND,
        StatusKind::Warning => assets::STATUS_WARNING_BACKGROUND,
        StatusKind::Error => assets::STATUS_ERROR_BACKGROUND,
    };
    let image = unsafe { lv::image(card, original, 0, 0) };
    if image.is_null() {
        return;
    }
    lv::style(card, lv::BG_OPA, 0);
    unsafe { lvx_object_clear_flag(image, lv::CLICKABLE | lv::SCROLLABLE) };
    if width != WIDTH || height != STATUS_CARD_HEIGHT {
        lv::style(card, LV_STYLE_CLIP_CORNER, 1);
        lv::style(image, lv::TRANSFORM_PIVOT_X, 0);
        lv::style(image, lv::TRANSFORM_PIVOT_Y, 0);
        unsafe {
            lvx_image_set_scale(
                image,
                (width * 256 + WIDTH - 1) / WIDTH,
                (height * 256 + STATUS_CARD_HEIGHT - 1) / STATUS_CARD_HEIGHT,
            );
        }
    }
}

unsafe fn draw_status_gradient(card: Obj, width: i32, height: i32, stops: &[u32; 9]) {
    lv::style(card, lv::BG_COLOR, stops[0]);
    lv::style(card, LV_STYLE_CLIP_CORNER, 1);
    let count = (stops.len() - 1) as i32;
    for (index, segment) in stops.windows(2).enumerate() {
        let index = index as i32;
        let y = height * index / count;
        let area = Rect::new(0, y, width, height * (index + 1) / count - y);
        unsafe { status_fill(card, area, segment[0], segment[1]) };
    }
}

unsafe fn status_fill(card: Obj, area: Rect, from: u32, to: u32) {
    if area.h <= 0 {
        return;
    }
    let fill = unsafe { lv::background(card, area.w, area.h, from, 0) };
    if !fill.is_null() {
        unsafe {
            lvx_object_align(fill, 1, area.x, area.y);
            lvx_object_clear_flag(fill, lv::SCROLLABLE | lv::CLICKABLE);
        }
        lv::style(fill, lv::BG_GRAD_COLOR, to);
        lv::style(fill, lv::BG_GRAD_DIR, 1);
    }
}

#[deprecated(note = "Use cards::status_card_with_options for built-in status styles")]
pub unsafe fn status_card_with(
    parent: Obj,
    y: i32,
    title: &str,
    subtitle: &str,
    art: &[u8],
    secondary: u32,
) -> Obj {
    unsafe { legacy_status_card(parent, y, title, subtitle, art, secondary) }
}

unsafe fn legacy_status_card(
    parent: Obj,
    y: i32,
    title: &str,
    subtitle: &str,
    art: &[u8],
    secondary: u32,
) -> Obj {
    let kind = match art {
        b"card-status-success.bin\0" => Some(StatusKind::Success),
        b"card-status-warning.bin\0" => Some(StatusKind::Warning),
        b"card-status-error.bin\0" => Some(StatusKind::Error),
        _ => None,
    };
    if let Some(kind) = kind.filter(|_| !super::is_band_11()) {
        return unsafe {
            wide_status_card(
                parent,
                Rect::new(4, y, WIDTH, lv::CARD_HEIGHT),
                title,
                subtitle,
                StatusCardStyle::Default,
                StatusCardOptions {
                    kind,
                    show_disclosure_indicator: false,
                    ..Default::default()
                },
                Some((art, secondary)),
            )
        };
    }
    let custom = kind.and_then(|kind| {
        kind.color()
            .custom_status_gradient()
            .map(|stops| (kind, stops))
    });
    unsafe {
        let card = if let Some((kind, stops)) = custom {
            let card = lv::background(parent, WIDTH, lv::CARD_HEIGHT, 0, 32);
            if !card.is_null() {
                lvx_object_align(card, 1, 4, y);
                draw_status_gradient(card, WIDTH, lv::CARD_HEIGHT, &stops);
                lv::image_child(
                    card,
                    kind.glass_icon(),
                    WIDTH - 134,
                    (lv::CARD_HEIGHT - STATUS_CARD_HEIGHT) / 2,
                );
            }
            card
        } else {
            lv::image(parent, art, 4, y)
        };
        lv::inspect_name(card, c"AerisUI.StatusCard");
        if !card.is_null() {
            super::scroll_reveal::track(parent, card, WIDTH, lv::CARD_HEIGHT);
            lvx_object_clear_flag(card, lv::SCROLLABLE);
            pair(card, title, subtitle, WIDTH - 152, secondary);
        }
        card
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum JumpIndicator {
    #[default]
    Chevron,
    UpDown,
    None,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct JumpCardOptions {
    pub card: CardOptions,
    pub indicator: JumpIndicator,
}

#[deprecated(note = "Use cards::jump_card_with_options and JumpCardOptions")]
pub unsafe fn jump_card(parent: Obj, y: i32, title: &str, subtitle: &str) -> Obj {
    unsafe { jump_card_with_options(parent, y, title, subtitle, JumpCardOptions::default()).0 }
}

#[deprecated(note = "Use cards::jump_card_with_options and JumpCardOptions")]
pub unsafe fn jump_card_with_detail(
    parent: Obj,
    y: i32,
    title: &str,
    subtitle: &str,
) -> (Obj, Obj) {
    unsafe { jump_card_with_options(parent, y, title, subtitle, JumpCardOptions::default()) }
}

/// Returns the card and its subtitle label, which is null when hidden.
pub unsafe fn jump_card_with_options(
    parent: Obj,
    y: i32,
    title: &str,
    subtitle: &str,
    options: JumpCardOptions,
) -> (Obj, Obj) {
    unsafe {
        jump_card_in(
            parent,
            Rect::new(4, y, default_width(), lv::CARD_HEIGHT),
            title,
            subtitle,
            options,
        )
    }
}

/// Places a jump card at the top of the area, using the device's row height.
///
/// # Safety
/// Call on the UI thread with a live parent.
pub unsafe fn jump_card_in(
    parent: Obj,
    area: Rect,
    title: &str,
    subtitle: &str,
    options: JumpCardOptions,
) -> (Obj, Obj) {
    if super::is_band_11() {
        let indicator = match options.indicator {
            JumpIndicator::Chevron => Some(assets::BAND11_CARET_RIGHT),
            JumpIndicator::UpDown => Some(assets::BAND11_CARET_UP_DOWN),
            JumpIndicator::None => None,
        };
        let trailing = if indicator.is_some() {
            DISCLOSURE_SIZE + band::GAP
        } else {
            0
        };
        if parent.is_null() || area.w <= 2 * band::TEXT_INSET + trailing {
            return (NULL, NULL);
        }
        let labels = band_jump_text(area.w, title, subtitle, options);
        let height = band::MIN_HEIGHT.max(2 * band::PAD_Y + labels.height());
        unsafe {
            let card = band::surface(parent, Rect::new(area.x, area.y, area.w, height));
            if card.is_null() {
                return (NULL, NULL);
            }
            lv::inspect_name(card, c"AerisUI.JumpCard");
            let text_y = (height - labels.height()) / 2;
            let detail = labels.mount(card, band::TEXT_INSET, text_y, 255);
            if let Some(art) = indicator {
                lv::image_child(
                    card,
                    art,
                    area.w - band::INSET - DISCLOSURE_SIZE,
                    (height - DISCLOSURE_SIZE) / 2,
                );
            }
            apply_dimming(card, options.card.dimmed);
            return (card, detail);
        }
    }
    let indicator = match options.indicator {
        JumpIndicator::Chevron => Some(assets::CARD_CHEVRON),
        JumpIndicator::UpDown => Some(assets::CARD_UP_DOWN),
        JumpIndicator::None => None,
    };
    if super::display_profile() == DisplayProfile::REDMI_WATCH {
        let row = RedmiListRow::with_control(
            area.w,
            title,
            subtitle,
            options.card,
            indicator.map(|_| 40),
        );
        if parent.is_null() || row.text_width <= 1 {
            return (NULL, NULL);
        }
        let height = area.h.max(row.height);
        unsafe {
            let card = lv::card_in(parent, Rect::new(area.x, area.y, area.w, height));
            if card.is_null() {
                return (NULL, NULL);
            }
            lv::inspect_name(card, c"AerisUI.JumpCard");
            let (_, detail) = row.labels(card, height, title, subtitle);
            if let Some(art) = indicator {
                lv::image_child(card, art, row.indicator_x, (height - 40) / 2);
            }
            apply_dimming(card, options.card.dimmed);
            return (card, detail);
        }
    }
    let trailing = if indicator.is_some() { 98 } else { 44 };
    if parent.is_null() || area.w <= trailing || area.h < lv::CARD_HEIGHT {
        return (NULL, NULL);
    }
    unsafe {
        let card = lv::card_in(parent, Rect::new(area.x, area.y, area.w, lv::CARD_HEIGHT));
        if card.is_null() {
            return (card, NULL);
        }
        lv::inspect_name(card, c"AerisUI.JumpCard");
        let (heading, detail) = card_labels(
            card,
            title,
            subtitle,
            area.w - trailing,
            Color::SecondaryText.resolve(),
            options.card,
        );
        if area.w != WIDTH {
            truncate_labels(heading, detail);
        }
        if let Some(art) = indicator {
            lv::image_child(card, art, area.w - 58, 29);
        }
        apply_dimming(card, options.card.dimmed);
        (card, detail)
    }
}

fn band_jump_text<'a>(
    width: i32,
    title: &'a str,
    subtitle: &'a str,
    options: JumpCardOptions,
) -> band::Text<'a> {
    let trailing = if options.indicator != JumpIndicator::None {
        DISCLOSURE_SIZE + band::GAP
    } else {
        0
    };
    band::Text::new(
        title,
        options
            .card
            .show_subtitle
            .then_some(subtitle)
            .filter(|value| !value.is_empty()),
        width - 2 * band::TEXT_INSET - trailing,
    )
}

/// Returns the row height needed for the current display and label widths.
pub fn jump_card_height(width: i32, title: &str, subtitle: &str, options: JumpCardOptions) -> i32 {
    if super::is_band_11() {
        band::MIN_HEIGHT
            .max(2 * band::PAD_Y + band_jump_text(width, title, subtitle, options).height())
    } else if super::display_profile() == DisplayProfile::REDMI_WATCH {
        let control = (options.indicator != JumpIndicator::None).then_some(40);
        RedmiListRow::with_control(width, title, subtitle, options.card, control).height
    } else {
        lv::CARD_HEIGHT
    }
}

unsafe fn truncate_labels(heading: Obj, detail: Obj) {
    for label in [heading, detail]
        .into_iter()
        .filter(|label| !label.is_null())
    {
        unsafe { lvx_label_set_long_mode(label, 1) };
    }
}
