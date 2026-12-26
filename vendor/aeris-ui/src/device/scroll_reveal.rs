//! Scroll-driven styling for direct children of an opted-in scroll area.

use core::{mem::size_of, ptr::null_mut};

use canopus_target_private::*;

use super::lv::{self, Obj};
use crate::{
    geometry::{DisplayProfile, Viewport},
    Apx,
};

const EVENT_SCROLL: u32 = 12;
const EVENT_CHILD_CHANGED: u32 = lv::EVENT_DELETE + 1;
const FULL_SCALE: u32 = 256;
const FULL_OPACITY: u32 = 255;
const REVEAL_DISTANCE: Apx = Apx::new(16);

struct Scroll {
    object: Obj,
    distance: i32,
    min_scale: u32,
    cards: *mut Card,
    next: *mut Scroll,
}

struct Card {
    object: Obj,
    scroll: *mut Scroll,
    next: *mut Card,
    reveal: u32,
    scroll_scale: u32,
    scale: u32,
    opacity: u32,
    resting_pivot_y: u32,
}

// All access, including LVGL deletion callbacks, happens on the UI thread.
static mut SCROLLS: *mut Scroll = null_mut();

pub(super) unsafe fn attach(object: Obj, viewport: Viewport) {
    #[cfg(target_os = "emscripten")]
    if unsafe { gallery_prefers_reduced_motion() } {
        return;
    }
    let scroll = unsafe { allocate::<Scroll>() };
    if scroll.is_null() {
        return;
    }
    unsafe {
        scroll.write(Scroll {
            object,
            distance: viewport.apx(REVEAL_DISTANCE),
            min_scale: min_scale_for_viewport(viewport),
            cards: null_mut(),
            next: SCROLLS,
        });
        SCROLLS = scroll;
        lvx_event_add(object, refresh, EVENT_SCROLL, object);
        lvx_event_add(object, refresh, EVENT_CHILD_CHANGED, object);
        lvx_event_add(object, delete_scroll, lv::EVENT_DELETE, scroll.cast());
    }
}

pub(super) unsafe fn track(parent: Obj, object: Obj, width: i32, height: i32) {
    let scroll = unsafe { find_scroll(parent) };
    unsafe {
        if scroll.is_null() {
            return;
        }
        let card = allocate::<Card>();
        if card.is_null() {
            return;
        }
        lv::style(object, lv::TRANSFORM_PIVOT_X, (width / 2) as u32);
        lv::style(object, lv::TRANSFORM_PIVOT_Y, (height / 2) as u32);
        card.write(Card {
            object,
            scroll,
            next: (*scroll).cards,
            reveal: FULL_OPACITY,
            scroll_scale: FULL_SCALE,
            scale: FULL_SCALE,
            opacity: FULL_OPACITY,
            resting_pivot_y: (height / 2) as u32,
        });
        (*scroll).cards = card;
        lvx_event_add(object, delete_card, lv::EVENT_DELETE, card.cast());
        if let Some((bottom, distance)) = scroll_edge(&*scroll) {
            refresh_card(&mut *card, bottom, distance, (*scroll).min_scale);
        }
    }
}

unsafe fn find_scroll(object: Obj) -> *mut Scroll {
    let mut scroll = unsafe { SCROLLS };
    unsafe {
        while !scroll.is_null() && (*scroll).object != object {
            scroll = (*scroll).next;
        }
    }
    scroll
}

pub(super) fn scale(object: Obj, scale: u32) {
    let mut scroll_scale = FULL_SCALE;
    if let Some(card) = unsafe { find_card(object).as_mut() } {
        card.scale = scale;
        scroll_scale = card.scroll_scale;
    }
    paint_scale(object, scale, scroll_scale);
}

pub(super) fn opacity(object: Obj, opacity: u32) {
    let mut reveal = FULL_OPACITY;
    if let Some(card) = unsafe { find_card(object).as_mut() } {
        card.opacity = opacity;
        reveal = card.reveal;
    }
    paint_opacity(object, opacity, reveal);
}

pub(super) fn set_resting_pivot_y(object: Obj, pivot_y: u32) {
    let mut current_pivot = pivot_y;
    if let Some(card) = unsafe { find_card(object).as_mut() } {
        card.resting_pivot_y = pivot_y;
        current_pivot = scroll_pivot_y(pivot_y, card.scroll_scale);
    }
    lv::style(object, lv::TRANSFORM_PIVOT_Y, current_pivot);
}

unsafe fn find_card(object: Obj) -> *mut Card {
    unsafe {
        let mut scroll = SCROLLS;
        while !scroll.is_null() {
            let mut card = (*scroll).cards;
            while !card.is_null() {
                if (*card).object == object {
                    return card;
                }
                card = (*card).next;
            }
            scroll = (*scroll).next;
        }
    }
    null_mut()
}

/// Converts a pointer's screen X to the card's unscaled coordinate space.
pub(super) fn unscale_x(object: Obj, x: i32) -> i32 {
    let Some(card) = (unsafe { find_card(object).as_ref() }) else {
        return x;
    };
    let scale = combined_scale(card.scale, card.scroll_scale) as i32;
    if scale == FULL_SCALE as i32 {
        return x;
    }
    let [left, _, right, _] = unsafe { coords(object) };
    let pivot = left + (right - left + 1) / 2;
    pivot + (x - pivot) * FULL_SCALE as i32 / scale
}

fn scroll_pivot_y(resting_pivot_y: u32, scroll_scale: u32) -> u32 {
    if scroll_scale == FULL_SCALE {
        resting_pivot_y
    } else {
        0
    }
}

fn combined_scale(scale: u32, scroll_scale: u32) -> u32 {
    (scale * scroll_scale + 128) / FULL_SCALE
}

fn paint_scale(object: Obj, scale: u32, scroll_scale: u32) {
    let scale = combined_scale(scale, scroll_scale);
    lv::style(object, lv::TRANSFORM_SCALE_X, scale);
    lv::style(object, lv::TRANSFORM_SCALE_Y, scale);
}

fn paint_opacity(object: Obj, opacity: u32, reveal: u32) {
    lv::style(object, lv::OPA, (opacity * reveal + 127) / FULL_OPACITY);
}

unsafe fn scroll_edge(scroll: &Scroll) -> Option<(i32, i32)> {
    let [_, top, _, bottom] = unsafe { coords(scroll.object) };
    (bottom > top).then(|| (bottom + 1, scroll.distance.clamp(1, bottom - top + 1)))
}

unsafe fn refresh_card(card: &mut Card, bottom: i32, distance: i32, min_scale: u32) {
    let [_, top, _, card_bottom] = unsafe { coords(card.object) };
    if card_bottom <= top {
        return;
    }
    let reveal = reveal_progress(top, bottom, distance);
    let scroll_scale = scale_for_progress(reveal, min_scale);
    if card.scroll_scale != scroll_scale {
        let previous_pivot = scroll_pivot_y(card.resting_pivot_y, card.scroll_scale);
        let pivot = scroll_pivot_y(card.resting_pivot_y, scroll_scale);
        card.scroll_scale = scroll_scale;
        if pivot != previous_pivot {
            set_scroll_pivot_y(card.object, pivot);
        }
        paint_scale(card.object, card.scale, scroll_scale);
    }
    if card.reveal != reveal {
        card.reveal = reveal;
        paint_opacity(card.object, card.opacity, reveal);
    }
}

fn set_scroll_pivot_y(object: Obj, pivot: u32) {
    // The scroll transform belongs to the whole card. DevBox's generic style
    // adapter also updates the image-source pivot, which starts a layout pass.
    #[cfg(target_os = "emscripten")]
    unsafe {
        unsafe extern "C" {
            fn lv_obj_set_style_transform_pivot_y(object: Obj, value: i32, selector: u32);
        }
        lv_obj_set_style_transform_pivot_y(object, pivot as i32, 0);
    }
    #[cfg(not(target_arch = "wasm32"))]
    lv::style(object, lv::TRANSFORM_PIVOT_Y, pivot);
}

extern "C" fn refresh(event: Obj) {
    unsafe {
        let object = lvx_event_get_user_data(event) as Obj;
        let Some(scroll) = find_scroll(object).as_ref() else {
            return;
        };
        let Some((bottom, distance)) = scroll_edge(scroll) else {
            return;
        };
        let mut card = scroll.cards;
        while let Some(entry) = card.as_mut() {
            refresh_card(entry, bottom, distance, scroll.min_scale);
            card = entry.next;
        }
    }
}

fn reveal_progress(card_top: i32, viewport_bottom: i32, distance: i32) -> u32 {
    (viewport_bottom - card_top).clamp(0, distance) as u32 * FULL_OPACITY / distance as u32
}

fn min_scale_for_viewport(viewport: Viewport) -> u32 {
    let percent = if viewport == DisplayProfile::BAND_11.viewport {
        40
    } else {
        70
    };
    (FULL_SCALE * percent + 50) / 100
}

fn scale_for_progress(progress: u32, min_scale: u32) -> u32 {
    min_scale + ((FULL_SCALE - min_scale) * progress + FULL_OPACITY / 2) / FULL_OPACITY
}

extern "C" fn delete_card(event: Obj) {
    unsafe {
        let card = lvx_event_get_user_data(event) as *mut Card;
        if let Some(scroll) = (*card).scroll.as_mut() {
            let mut link = &mut scroll.cards;
            while *link != card {
                link = &mut (**link).next;
            }
            *link = (*card).next;
        }
        release(card);
    }
}

extern "C" fn delete_scroll(event: Obj) {
    unsafe {
        let scroll = lvx_event_get_user_data(event) as *mut Scroll;
        let mut link = &mut *core::ptr::addr_of_mut!(SCROLLS);
        while *link != scroll {
            link = &mut (**link).next;
        }
        *link = (*scroll).next;
        // LVGL sends the parent's delete event before deleting its children.
        let mut card = (*scroll).cards;
        while let Some(entry) = card.as_mut() {
            entry.scroll = null_mut();
            card = entry.next;
        }
        release(scroll);
    }
}

unsafe fn allocate<T>() -> *mut T {
    #[cfg(target_os = "emscripten")]
    let allocation = unsafe { malloc(size_of::<T>()) };
    #[cfg(not(target_arch = "wasm32"))]
    let allocation = canopus_runtime::mem::alloc(super::context(), size_of::<T>());
    allocation.cast()
}

unsafe fn release<T>(allocation: *mut T) {
    #[cfg(target_os = "emscripten")]
    unsafe {
        free(allocation.cast())
    };
    #[cfg(not(target_arch = "wasm32"))]
    canopus_runtime::mem::free(super::context(), allocation.cast());
}

// Layout and scroll listeners must read already-resolved coordinates without
// starting a second layout pass from inside LVGL's event dispatcher.
#[cfg(target_os = "emscripten")]
use crate::devbox::bindings::devbox_resolved_coords as coords;
#[cfg(not(target_arch = "wasm32"))]
use canopus_target_private::lvx_object_coords as coords;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn completes_at_sixteen_apx_from_the_bottom_on_each_device() {
        for (profile, distance, min_scale) in [
            (DisplayProfile::BAND_10_PRO, 100, 179),
            (DisplayProfile::BAND_11, 88, 102),
            (DisplayProfile::REDMI_WATCH, 108, 179),
        ] {
            let viewport = profile.viewport;
            let bottom = viewport.bounds().bottom();
            assert_eq!(viewport.apx(REVEAL_DISTANCE), distance);
            assert_eq!(min_scale_for_viewport(viewport), min_scale);
            assert_eq!(reveal_progress(bottom + 1, bottom, distance), 0);
            assert_eq!(reveal_progress(bottom, bottom, distance), 0);
            assert_eq!(
                reveal_progress(bottom - distance / 2, bottom, distance),
                127
            );
            assert!(reveal_progress(bottom - distance + 1, bottom, distance) < FULL_OPACITY);
            assert_eq!(
                reveal_progress(bottom - distance, bottom, distance),
                FULL_OPACITY
            );
            assert_eq!(
                reveal_progress(bottom - distance - 1, bottom, distance),
                FULL_OPACITY
            );
            assert_eq!(scale_for_progress(0, min_scale), min_scale);
            assert_eq!(scale_for_progress(FULL_OPACITY, min_scale), FULL_SCALE);
        }
    }

    #[test]
    fn pulling_down_only_changes_cards_near_the_viewport_bottom() {
        let bottom = 480;
        let distance = 100;
        let min_scale = min_scale_for_viewport(DisplayProfile::BAND_10_PRO.viewport);
        let scales_at = |pull| {
            [150, 270, 390].map(|top| {
                scale_for_progress(reveal_progress(top + pull, bottom, distance), min_scale)
            })
        };
        let at_rest = scales_at(0);
        let pulled = scales_at(40);
        assert_eq!(at_rest[..2], [FULL_SCALE; 2]);
        assert_eq!(pulled[..2], at_rest[..2]);
        assert!(pulled[2] < at_rest[2]);
        assert_eq!(scroll_pivot_y(49, pulled[2]), 0);
        assert_eq!(scroll_pivot_y(49, pulled[0]), 49);
    }
}
