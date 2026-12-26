//! 确认滑块的可用区域与拖动状态。

use crate::geometry::{DisplayProfile, Rect};

const THUMB_WIDTH: i32 = 104;
const END_SLOP: i32 = 5;
pub(crate) const BAND_TRACK_WIDTH: i32 = 88;
const BAND_DISPLAY: Rect = DisplayProfile::BAND_11.viewport.bounds();
const BAND_MARGIN: i32 = (BAND_DISPLAY.w - BAND_TRACK_WIDTH) / 2;
pub(crate) const BAND_TRACK_HEIGHT: i32 = BAND_DISPLAY.h - 2 * BAND_MARGIN;
pub(crate) const BAND_TRACK_BOUNDS: Rect = Rect::new(
    BAND_MARGIN,
    BAND_MARGIN,
    BAND_TRACK_WIDTH,
    BAND_TRACK_HEIGHT,
);
pub(crate) const BAND_THUMB_SIZE: i32 = 76;

pub(crate) struct SliderLayout {
    pub track: Rect,
    pub caption: Rect,
    pub thumb: Rect,
    pub travel: i32,
}

impl SliderLayout {
    pub fn measure(area: Rect) -> Option<Self> {
        if area.h < 88 || area.w < 160 {
            return None;
        }
        let track = Rect::new(area.x + 4, area.bottom() - 88, area.w - 8, 88);
        let thumb = Rect::new(area.x + 10, track.y + 6, THUMB_WIDTH, 76);
        let caption_x = thumb.right() + 6;
        let caption_right = area.right() - if area.w >= 240 { 27 } else { 10 };
        Some(Self {
            track,
            caption: Rect::new(caption_x, track.y + 24, caption_right - caption_x, 40),
            thumb,
            travel: area.w - THUMB_WIDTH - 20,
        })
    }
    pub fn measure_vertical(area: Rect) -> Option<Self> {
        const END_PADDING: i32 = 6;
        let height = area.h.min(BAND_TRACK_HEIGHT);
        let travel = height - BAND_THUMB_SIZE - 2 * END_PADDING;
        if area.w < BAND_TRACK_WIDTH || travel < 34 {
            return None;
        }
        let track = Rect::new(
            area.center_x() - BAND_TRACK_WIDTH / 2,
            area.center_y() - height / 2,
            BAND_TRACK_WIDTH,
            height,
        );
        Some(Self {
            track,
            caption: Rect::new(track.center_x() - 22, track.y + 22, 44, 44),
            thumb: Rect::new(
                track.center_x() - BAND_THUMB_SIZE / 2,
                track.bottom() - END_PADDING - BAND_THUMB_SIZE,
                BAND_THUMB_SIZE,
                BAND_THUMB_SIZE,
            ),
            travel,
        })
    }
}

#[derive(Default)]
pub(crate) struct Drag {
    start: Option<i32>,
    pub distance: i32,
}

impl Drag {
    pub fn press(&mut self, x: Option<i32>) {
        self.start = x;
        self.distance = 0;
    }

    pub fn move_to(&mut self, x: Option<i32>, travel: i32) {
        if let (Some(x), Some(start)) = (x, self.start) {
            self.distance = x.saturating_sub(start).clamp(0, travel);
        }
    }

    pub fn release(&mut self, x: Option<i32>, travel: i32) -> bool {
        if self.start.is_none() {
            return false;
        }
        self.move_to(x, travel);
        self.start = None;
        let confirmed = self.distance >= travel - END_SLOP;
        self.distance = if confirmed { travel } else { 0 };
        confirmed
    }

    pub fn cancel(&mut self) {
        if self.start.is_some() {
            self.press(None);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slider_keeps_both_endpoints_in_the_assigned_area() {
        for area in [
            Rect::new(0, 388, 336, 88),
            Rect::new(50, 300, 236, 88),
            Rect::new(0, 0, 160, 88),
            Rect::new(12, 400, 456, 100),
        ] {
            let layout = SliderLayout::measure(area).unwrap();
            assert!(area.contains(layout.track));
            assert!(area.contains(layout.caption));
            assert!(layout.caption.w > 0 && layout.caption.x > layout.thumb.right());
            assert!(area.contains(Rect::new(
                layout.thumb.x + layout.travel,
                layout.thumb.y,
                layout.thumb.w,
                layout.thumb.h
            )));
        }
        let stock = SliderLayout::measure(Rect::new(0, 388, 336, 88)).unwrap();
        assert_eq!((stock.thumb.x, stock.thumb.y, stock.travel), (10, 394, 212));
    }

    #[test]
    fn band_slider_uses_equal_screen_margins_and_keeps_both_endpoints_inside() {
        let layout = SliderLayout::measure_vertical(BAND_DISPLAY).unwrap();
        assert_eq!(layout.track, BAND_TRACK_BOUNDS);
        assert_eq!(layout.track, Rect::new(62, 62, 88, 396));
        assert_eq!(layout.travel, 308);
        assert_eq!(layout.thumb.bottom(), layout.track.bottom() - 6);
        assert_eq!(layout.thumb.y - layout.travel, layout.track.y + 6);
        let smaller = Rect::new(25, 100, 120, 240);
        let layout = SliderLayout::measure_vertical(smaller).unwrap();
        assert!(smaller.contains(layout.track));
        assert!(layout.track.contains(layout.caption));
        assert!(layout.track.contains(layout.thumb));
    }

    #[test]
    fn short_drag_and_cancel_reset_and_release_confirms_once() {
        let mut drag = Drag::default();
        drag.press(Some(10));
        assert!(!drag.release(Some(216), 212));
        drag.press(Some(10));
        drag.move_to(Some(222), 212);
        drag.cancel();
        assert!(!drag.release(None, 212));
        drag.press(Some(10));
        assert!(drag.release(Some(217), 212));
        assert!(!drag.release(Some(222), 212));
        assert_eq!(drag.distance, 212);
    }
}
