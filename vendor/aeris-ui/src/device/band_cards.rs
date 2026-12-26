//! Shared layout measurements for the Band 11 card variants.

use canopus_target_private::*;

use crate::{geometry::Rect, theme::Color, Apx};

use super::{
    anim, cards, scroll_reveal,
    lv::{self, Font, Obj},
};

pub(super) const INSET: i32 = 14;
pub(super) const TEXT_INSET: i32 = INSET + 4;
pub(super) const PAD_Y: i32 = 12;
pub(super) const GAP: i32 = 8;
pub(super) const MIN_HEIGHT: i32 = 110;
pub(super) const RADIUS: u32 = 26;
pub(super) const CONTROL_SIZE: i32 = 32;
const TEXT_GAP: i32 = 2;

// Linoval Sans body glyph advances, in pixels at the Band 11 body size.
const BODY_FONT: &[u8] = include_bytes!("../../assets/linoval-regular-22.font");

pub(super) fn line_height() -> i32 {
    super::display_profile().viewport.apx(Apx::new(5))
}

fn advance(ch: char) -> i32 {
    if ch.is_ascii() && (' '..='~').contains(&ch) {
        i32::from(BODY_FONT[4 + 7 * (ch as usize - ' ' as usize)])
    } else {
        22
    }
}

pub(super) fn wrapped_height(value: &str, width: i32) -> i32 {
    wrapped_lines(value, width, advance) * line_height()
}

pub(super) fn wrapped_lines(value: &str, width: i32, advance: impl Fn(char) -> i32) -> i32 {
    let width = width.max(1);
    let value = &value[..value.floor_char_boundary(value.len().min(cards::TEXT_CAPACITY))];
    let mut lines = 0;
    // LVGL treats spaces and punctuation as individual break opportunities.
    // Keep their advances, including consecutive spaces, when fitting words.
    let is_break = |ch: char| {
        ch.is_ascii_whitespace()
            || " ,.;:-_)]}".contains(ch)
            || matches!(ch, '\u{2e80}'..='\u{9fff}' | '\u{ac00}'..='\u{d7af}' | '\u{f900}'..='\u{faff}')
    };
    for line in value.split('\n') {
        let mut rest = line.strip_suffix('\r').unwrap_or(line);
        lines += 1;
        let mut used = 0;
        while let Some(first) = rest.chars().next() {
            let end = if is_break(first) {
                first.len_utf8()
            } else {
                rest.find(is_break).unwrap_or(rest.len())
            };
            let (word, remaining) = rest.split_at(end);
            rest = remaining;
            let word_width = word.chars().map(&advance).sum::<i32>();
            if used > 0 && used + word_width > width {
                lines += 1;
                used = 0;
            }
            for ch in word.chars() {
                let pixels = advance(ch);
                if used > 0 && used + pixels > width {
                    lines += 1;
                    used = 0;
                }
                used += pixels;
            }
        }
    }
    lines
}

pub(super) struct Text<'a> {
    title: &'a str,
    subtitle: Option<&'a str>,
    width: i32,
    title_height: i32,
    subtitle_height: i32,
}

impl<'a> Text<'a> {
    pub(super) fn new(title: &'a str, subtitle: Option<&'a str>, width: i32) -> Self {
        Self {
            title,
            subtitle,
            width,
            title_height: wrapped_height(title, width),
            subtitle_height: subtitle.map_or(0, |value| wrapped_height(value, width)),
        }
    }

    pub(super) fn height(&self) -> i32 {
        self.title_height + self.subtitle.map_or(0, |_| TEXT_GAP + self.subtitle_height)
    }

    pub(super) unsafe fn mount(self, parent: Obj, x: i32, y: i32, subtitle_opacity: u32) -> Obj {
        unsafe {
            label(
                parent,
                self.title,
                Rect::new(x, y, self.width, self.title_height),
                Color::PrimaryText.resolve(),
            );
            self.subtitle.map_or(core::ptr::null_mut(), |value| {
                let color = if subtitle_opacity == 255 {
                    Color::SecondaryText.resolve_or(0xAAAAAA)
                } else {
                    Color::PrimaryText.resolve()
                };
                let detail = label(
                    parent,
                    value,
                    Rect::new(
                        x,
                        y + self.title_height + TEXT_GAP,
                        self.width,
                        self.subtitle_height,
                    ),
                    color,
                );
                lv::style(detail, lv::TEXT_OPA, subtitle_opacity);
                detail
            })
        }
    }
}

pub(super) unsafe fn label(parent: Obj, value: &str, bounds: Rect, color: u32) -> Obj {
    unsafe {
        let label = cards::text_apx(
            parent,
            value,
            bounds.x,
            bounds.y,
            bounds.w,
            bounds.h,
            color,
            Font::Small24,
            cards::CARD_TEXT_SIZE,
        );
        if !label.is_null() {
            lvx_label_set_long_mode(label, 0);
        }
        label
    }
}

pub(super) fn stacked_height(text: &Text<'_>, control_height: i32) -> i32 {
    MIN_HEIGHT.max(2 * PAD_Y + control_height + GAP + text.height())
}

pub(super) unsafe fn fill(card: Obj, width: i32, height: i32) {
    if !card.is_null() {
        unsafe { lvx_object_set_size(card, width, height) };
        lv::style(card, lv::RADIUS, RADIUS);
        lv::style(card, lv::IMAGE_OPA, 0);
        lv::style(card, lv::BG_COLOR, Color::PrimaryText.resolve());
        lv::style(card, lv::BG_OPA, 31);
    }
}

pub(super) unsafe fn surface(parent: Obj, area: Rect) -> Obj {
    unsafe {
        let card = lv::background(parent, area.w, area.h, Color::PrimaryText.resolve(), RADIUS);
        if !card.is_null() {
            lvx_object_align(card, 1, area.x, area.y);
            lvx_object_clear_flag(card, lv::SCROLLABLE);
            lv::style(card, lv::BG_OPA, 31);
            scroll_reveal::track(parent, card, area.w, area.h);
            anim::attach(card, area.w / 2, area.h / 2, anim::Feedback::Scale);
        }
        card
    }
}

pub(super) unsafe fn image(parent: Obj, path: &[u8], x: i32, y: i32) -> Obj {
    unsafe {
        let image = lv::image(parent, path, x, y);
        if !image.is_null() {
            lvx_object_clear_flag(image, lv::CLICKABLE | lv::SCROLLABLE);
        }
        image
    }
}
