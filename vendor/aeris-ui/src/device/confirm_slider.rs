//! 可放入指定区域的滑动确认控件。

use canopus_target_private::*;

use crate::{
    confirm_slider::{Drag, SliderLayout, BAND_THUMB_SIZE, BAND_TRACK_BOUNDS, BAND_TRACK_HEIGHT},
    geometry::Rect,
    theme::{self, ButtonTheme, Color},
};

use super::{
    assets, band_cards as band, cards, dialog,
    lv::{self, Obj},
    page,
};

const EVENT_PRESSED: u32 = 1;
const EVENT_PRESSING: u32 = 2;
const EVENT_PRESS_LOST: u32 = 3;
const EVENT_RELEASED: u32 = 8;
const PRESS_LOCK: u32 = 1 << 13;

pub const STOCK_BOUNDS: Rect = Rect::new(0, 388, page::WIDTH, 88);
pub const BAND_11_BOUNDS: Rect = BAND_TRACK_BOUNDS;
pub const BAND_11_HEIGHT: i32 = BAND_TRACK_HEIGHT;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SlideActionStatus {
    #[default]
    Ready,
    Completed,
}

pub struct Slider {
    thumb: Obj,
    caption: Obj,
    layout: SliderLayout,
    drag: Drag,
    vertical: bool,
}

impl Slider {
    /// 素材须为 NUL 结尾的静态资源路径；父对象须在控件使用期间有效。
    /// 手环 11 使用竖向轨道和内置图标。全屏放置时使用 `BAND_11_BOUNDS`。
    pub unsafe fn create(
        parent: Obj,
        area: Rect,
        thumb_art: &'static [u8],
        caption: impl FnOnce(Obj, Rect) -> Obj,
        on_drag: LvxEventCallback,
    ) -> Option<Self> {
        if super::is_band_11() {
            return unsafe { Self::create_vertical(parent, area, on_drag, false) };
        }
        let layout = SliderLayout::measure(area)?;
        unsafe {
            let bounds = layout.track;
            let track = lv::background(parent, bounds.w, bounds.h, Color::PrimaryText.resolve(), 44);
            if track.is_null() {
                return None;
            }
            lvx_object_align(track, 1, bounds.x, bounds.y);
            lv::style(track, lv::BG_OPA, 63);
            lvx_object_clear_flag(track, lv::CLICKABLE | lv::SCROLLABLE);
            let caption = caption(parent, layout.caption);
            #[cfg(not(target_arch = "wasm32"))]
            let mut themed = [0; 96];
            #[cfg(not(target_arch = "wasm32"))]
            let thumb_art = if theme::compiled().is_some() {
                thumb_art
            } else {
                assets::horizontal_slider_path(thumb_art, &mut themed).unwrap_or(thumb_art)
            };
            let thumb = lv::image(parent, thumb_art, layout.thumb.x, layout.thumb.y);
            if caption.is_null() || thumb.is_null() {
                for object in [track, caption, thumb] {
                    if !object.is_null() {
                        lvx_object_delete(object);
                    }
                }
                return None;
            }
            lvx_object_clear_flag(caption, lv::CLICKABLE | lv::SCROLLABLE);
            bind_thumb(thumb, on_drag);
            Some(Self {
                thumb,
                caption,
                layout,
                drag: Drag::default(),
                vertical: false,
            })
        }
    }

    unsafe fn create_vertical(
        parent: Obj,
        area: Rect,
        on_drag: LvxEventCallback,
        modal: bool,
    ) -> Option<Self> {
        if parent.is_null() {
            return None;
        }
        let layout = SliderLayout::measure_vertical(area)?;
        let accent = theme::resolved_accent_button();
        let fill = accent.fill;
        let foreground = accent.foreground;
        let track = layout.track;
        let bounds = layout.thumb;
        let cap = layout.caption;

        unsafe {
            let background =
                lv::background(parent, track.w, track.h, Color::PrimaryText.resolve(), 44);
            if background.is_null() {
                return None;
            }
            lvx_object_align(background, 1, track.x, track.y);
            lvx_object_clear_flag(background, lv::CLICKABLE | lv::SCROLLABLE);
            if modal {
                lvx_object_add_flag(background, lv::CLICKABLE);
            }
            lv::style(background, lv::BG_OPA, 31);
            let caption = cards::container(parent, cap.x, cap.y, cap.w, cap.h);
            let thumb = lv::background(parent, BAND_THUMB_SIZE, BAND_THUMB_SIZE, fill, 38);
            if caption.is_null() || thumb.is_null() {
                for object in [background, caption, thumb] {
                    if !object.is_null() {
                        lvx_object_delete(object);
                    }
                }
                return None;
            }
            let cancel = lv::image_with_role(caption, assets::ICON_X, 2, 2,
                theme::BitmapRole::FixedGray, 0x777777);
            if !cancel.is_null() {
                lvx_image_set_scale(cancel, 34 * 256 / 40, 34 * 256 / 40);
                lvx_object_clear_flag(cancel, lv::CLICKABLE | lv::SCROLLABLE);
            }
            lvx_object_align(thumb, 1, bounds.x, bounds.y);
            if ButtonTheme::default() == ButtonTheme::Glass {
                let art = assets::BAND11_SLIDE_GLASS;
                #[cfg(all(not(target_arch = "wasm32"), feature = "band-11"))]
                let mut themed_name = [0; b"band11-slide-glass-000000.bin\0".len()];
                #[cfg(all(not(target_arch = "wasm32"), feature = "band-11"))]
                let art = if theme::compiled().is_some() {
                    art
                } else {
                    assets::themed_slide_glass(&accent, &mut themed_name).unwrap_or(art)
                };
                band::image(thumb, art, 0, 0);
            }
            let arrow = lv::image_with_role(thumb, assets::BAND11_SLIDE_ARROW, 18, 18,
                theme::BitmapRole::Button, foreground);
            if !arrow.is_null() {
                lvx_object_clear_flag(arrow, lv::CLICKABLE | lv::SCROLLABLE);
            }
            bind_thumb(thumb, on_drag);
            Some(Self {
                thumb,
                caption,
                layout,
                drag: Drag::default(),
                vertical: true,
            })
        }
    }

    /// The resting appearance at either endpoint of the track.
    pub fn set_status(&mut self, status: SlideActionStatus) {
        self.drag.press(None);
        if status == SlideActionStatus::Completed {
            self.drag.distance = self.layout.travel;
        }
        self.paint();
    }

    pub fn reset(&mut self) {
        self.set_status(SlideActionStatus::Ready);
    }

    pub fn drag(&mut self, event: Obj) -> bool {
        if event.is_null() {
            return false;
        }
        let position =
            lv::touch_point(event).map(|[x, y]| if self.vertical { y.saturating_neg() } else { x });
        let mut confirmed = false;
        match unsafe { lvx_event_get_code(event) } {
            EVENT_PRESSED => self.drag.press(position),
            EVENT_PRESSING => self.drag.move_to(position, self.layout.travel),
            EVENT_RELEASED => confirmed = self.drag.release(position, self.layout.travel),
            EVENT_PRESS_LOST => self.drag.cancel(),
            _ => return false,
        }
        self.paint();
        confirmed
    }

    fn paint(&self) {
        let distance = self.drag.distance;
        unsafe {
            lvx_object_align(
                self.thumb,
                1,
                self.layout.thumb.x + if self.vertical { 0 } else { distance },
                self.layout.thumb.y - if self.vertical { distance } else { 0 },
            )
        };
        let opacity = 255 * (self.layout.travel - distance) as u32 / self.layout.travel as u32;
        lv::style(self.caption, lv::OPA, opacity);
        if self.vertical {
            unsafe { lvx_set_hidden(self.caption, u32::from(opacity == 0)) };
        }
    }
}

/// A full-screen Band 11 slide-action dialog.
pub struct SliderDialog {
    root: Obj,
    layers: dialog::Layers,
    slider: Slider,
}

impl SliderDialog {
    /// Mounts a hidden dialog inside a full-screen parent.
    ///
    /// # Safety
    /// The parent must remain valid while the dialog is in use. Call on the UI thread.
    pub unsafe fn new(parent: Obj, on_drag: LvxEventCallback) -> Option<Self> {
        unsafe { Self::new_in_layer(parent, parent, on_drag) }
    }

    /// Mounts the dialog in an overlay layer and captures the full page behind it.
    ///
    /// # Safety
    /// Both objects must remain live while the dialog is in use. Call on the UI thread.
    pub unsafe fn new_in_layer(root: Obj, parent: Obj, on_drag: LvxEventCallback) -> Option<Self> {
        if root.is_null() || parent.is_null() || !super::is_band_11() {
            return None;
        }
        unsafe {
            let layers = dialog::dismissible_layers(parent, super::display_profile().viewport)?;
            let Some(slider) =
                Slider::create_vertical(layers.content, BAND_11_BOUNDS, on_drag, true)
            else {
                lvx_object_delete(layers.surface);
                return None;
            };
            lv::inspect_name(layers.surface, c"AerisUI.ConfirmSliderDialog");
            dialog::bind_dismiss(layers, slider.caption);
            Some(Self {
                root,
                layers,
                slider,
            })
        }
    }

    /// Takes a backdrop snapshot and starts the entry transition.
    pub fn show(&mut self) -> bool {
        if dialog::is_active(self.layers) {
            return false;
        }
        self.slider.reset();
        dialog::try_open(self.root, self.layers)
    }

    /// Forwards the thumb's events. A successful slide triggers the exit transition.
    pub fn drag(&mut self, event: Obj) -> bool {
        let confirmed = dialog::accepts_input(self.layers) && self.slider.drag(event);
        if confirmed {
            self.dismiss();
        }
        confirmed
    }

    pub fn dismiss(&self) -> bool {
        dialog::close(self.layers)
    }

    /// Immediately hides the dialog when the owning view is paused.
    pub fn hide(&self) {
        dialog::hide(self.layers);
    }
}

unsafe fn bind_thumb(thumb: Obj, on_drag: LvxEventCallback) {
    unsafe {
        lvx_object_clear_flag(
            thumb,
            lv::SCROLLABLE | lv::SCROLL_CHAIN | lv::GESTURE_BUBBLE,
        );
        lv::inspect_name(thumb, c"AerisUI.ConfirmSlider");
        lvx_object_add_flag(thumb, lv::CLICKABLE | PRESS_LOCK);
        for event in [
            EVENT_PRESSED,
            EVENT_PRESSING,
            EVENT_PRESS_LOST,
            EVENT_RELEASED,
        ] {
            lvx_event_add(thumb, on_drag, event, core::ptr::null_mut());
        }
    }
}

pub unsafe fn caption_label(parent: Obj, area: Rect, text: &[u8], icon: &'static [u8]) -> Obj {
    unsafe {
        let caption = cards::container(parent, area.x, area.y, area.w, area.h);
        if !caption.is_null() {
            let color = Color::SecondaryText.resolve();
            let show_icon = area.w >= 120;
            let text_width = if show_icon { area.w - 42 - 6 } else { area.w };
            let line = band::line_height().min(area.h);
            let label = lv::label(
                caption,
                text,
                0,
                (area.h - line) / 2,
                text_width,
                line,
                color,
                lv::Font::Medium24,
            );
            if !label.is_null() {
                lvx_label_set_long_mode(label, LV_LABEL_LONG_SCROLL_CIRCULAR);
                lv::style(label, 94, 3);
            }
            if show_icon {
                let glyph = lv::image_with_role(caption, icon, area.w - 42, 0,
                    theme::BitmapRole::SecondaryText, color);
                if !glyph.is_null() {
                    lvx_object_clear_flag(glyph, lv::CLICKABLE | lv::SCROLLABLE);
                }
            }
        }
        caption
    }
}

pub unsafe fn caption_image(parent: Obj, area: Rect, art: &'static [u8]) -> Obj {
    // Stock image captions are 106 px wide and anchored to the end of the track.
    unsafe { lv::image(parent, art, area.right() - 106, area.y) }
}
