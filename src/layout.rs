//! Band 10 Pro layout contracts, independent of the device renderer.
//! These sizes describe native Aeris components, not a second UI renderer.

pub const WIDTH: i32 = 336;
pub const HEIGHT: i32 = 480;
pub const LIBRARY_TOP: i32 = 170;
pub const LIBRARY_HEIGHT: i32 = HEIGHT - LIBRARY_TOP;
pub const LIBRARY_ROW_PITCH: i32 = 106; // native 98 px jump card + 8 px gap
pub const LIBRARY_WINDOW: usize = 5;
pub const LIBRARY_PATH_HEIGHT: i32 = 40;

#[derive(Clone, Copy, Debug)]
pub struct Area {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl Area {
    pub const fn new(x: i32, y: i32, w: i32, h: i32) -> Self {
        Self { x, y, w, h }
    }
    pub const fn bottom(self) -> i32 {
        self.y + self.h
    }
}

pub const READER_SCROLL: Area = Area::new(4, 98, 328, 276);
pub const READER_PROGRESS: Area = Area::new(16, 382, 304, 6);
pub const READER_PREV: Area = Area::new(8, 400, 156, 68);
pub const READER_NEXT: Area = Area::new(172, 400, 156, 68);
pub const READER_TEXT_WIDTH: i32 = 304;

pub fn library_offset(nested: bool) -> i32 {
    if nested {
        LIBRARY_PATH_HEIGHT
    } else {
        0
    }
}

/// Clamp persisted scroll and choose a window covering every visible row.
/// The directory path takes space before the first row in nested folders.
pub fn library_window(count: usize, scroll: i32, nested: bool) -> (usize, i32) {
    if count == 0 {
        return (0, 0);
    }
    let offset = library_offset(nested);
    let content = offset + count as i32 * LIBRARY_ROW_PITCH;
    let scroll = scroll.clamp(0, (content - LIBRARY_HEIGHT).max(0));
    let first = ((scroll - offset).max(0) / LIBRARY_ROW_PITCH) as usize;
    (first.min(count.saturating_sub(LIBRARY_WINDOW)), scroll)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reader_controls_have_separation_and_bottom_breathing_room() {
        assert_eq!(READER_TEXT_WIDTH + 24, READER_SCROLL.w);
        assert!(READER_SCROLL.bottom() + 8 <= READER_PROGRESS.y);
        assert!(READER_PROGRESS.bottom() + 8 <= READER_PREV.y);
        const { assert!(READER_PREV.x + READER_PREV.w + 8 <= READER_NEXT.x) };
        for area in [READER_SCROLL, READER_PROGRESS, READER_PREV, READER_NEXT] {
            assert!(area.x >= 0 && area.y >= 94 && area.w > 0 && area.h > 0);
            assert!(area.x + area.w <= WIDTH);
            assert!(area.bottom() <= HEIGHT - 12);
        }
    }

    #[test]
    fn virtual_window_covers_visible_rows_in_root_and_nested_folders() {
        for nested in [false, true] {
            let offset = library_offset(nested);
            for count in 0..=64 {
                for y in -20..=offset + count as i32 * LIBRARY_ROW_PITCH + 20 {
                    let (first, scroll) = library_window(count, y, nested);
                    if count == 0 {
                        assert_eq!((first, scroll), (0, 0));
                        continue;
                    }
                    assert!(scroll >= 0);
                    for row in 0..count {
                        let top = offset + row as i32 * LIBRARY_ROW_PITCH;
                        if top + 98 > scroll && top < scroll + LIBRARY_HEIGHT {
                            assert!(
                                row >= first && row < first + LIBRARY_WINDOW,
                                "count={count} nested={nested} y={y} first={first} row={row}"
                            );
                        }
                    }
                }
            }
        }
    }
}
