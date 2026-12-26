//! Integer motion and gesture decisions shared by the two header renderers.

use crate::motion::SNAP_PERCENT;

pub(crate) const FULL: i32 = 1000;
pub(crate) const HEADER_TRANSITION_MS: u32 = 360;
pub(crate) const TITLE_TRAVEL: i32 = 24;

pub(crate) fn header_ease(elapsed: u32, duration: u32) -> i32 {
    if elapsed >= duration {
        return FULL;
    }
    let remaining = FULL - (elapsed * FULL as u32 / duration) as i32;
    FULL - remaining * remaining / FULL
}

pub(crate) fn title_offsets(progress: i32, travel: i32) -> [i32; 2] {
    [travel * progress / FULL, -travel * (FULL - progress) / FULL]
}

pub(crate) fn opacity(amount: i32) -> u8 {
    (255 * amount / FULL) as u8
}

pub(crate) fn body_offsets(progress: i32, width: i32) -> [i32; 2] {
    let offset = width * progress / FULL;
    [-offset, width - offset]
}

#[derive(Clone, Copy)]
pub(crate) struct EdgeSwipe {
    origin: [i32; 2],
    direction: Direction,
    distance: i32,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Direction {
    Pending,
    Right,
    Rejected,
}

impl EdgeSwipe {
    pub(crate) fn new(origin: [i32; 2]) -> Self {
        Self {
            origin,
            direction: Direction::Pending,
            distance: 0,
        }
    }

    pub(crate) fn update(&mut self, point: [i32; 2], slop: i32) {
        let [x, y] = point;
        let dx = x - self.origin[0];
        let dy = (y - self.origin[1]).abs();
        if self.direction == Direction::Pending && dx.abs().max(dy) >= slop {
            self.direction = if dx > dy {
                Direction::Right
            } else {
                Direction::Rejected
            };
        }
        if self.direction == Direction::Right {
            self.distance = dx.max(0);
        }
    }

    pub(crate) fn progress(self, width: i32) -> i32 {
        FULL - self.distance.min(width) * FULL / width
    }

    pub(crate) fn commits(self, width: i32) -> bool {
        self.distance * 100 >= width * SNAP_PERCENT
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn body_and_title_use_the_same_reversible_progress() {
        assert_eq!(body_offsets(0, 336), [0, 336]);
        assert_eq!(body_offsets(400, 336), [-134, 202]);
        assert_eq!(body_offsets(FULL, 336), [-336, 0]);
        assert_eq!(title_offsets(400, -TITLE_TRAVEL), [-9, 14]);
        assert_eq!([opacity(FULL - 400), opacity(400)], [153, 102]);
        assert_eq!(header_ease(180, HEADER_TRANSITION_MS), 750);
        assert_eq!(
            header_ease(HEADER_TRANSITION_MS, HEADER_TRANSITION_MS),
            FULL
        );
    }

    #[test]
    fn swipe_locks_direction_and_commits_at_eighteen_percent() {
        let mut swipe = EdgeSwipe::new([4, 100]);
        swipe.update([9, 101], 6);
        assert_eq!(swipe.progress(200), FULL);
        swipe.update([39, 101], 6);
        assert!(!swipe.commits(200));
        swipe.update([40, 102], 6);
        assert!(swipe.commits(200));
        assert_eq!(swipe.progress(200), 820);
        swipe.update([12, 110], 6);
        assert!(!swipe.commits(200));
        assert_eq!(swipe.progress(200), 960);
    }

    #[test]
    fn vertical_and_left_swipes_stay_rejected() {
        for point in [[5, 120], [0, 100]] {
            let mut swipe = EdgeSwipe::new([12, 100]);
            swipe.update(point, 6);
            swipe.update([100, 100], 6);
            assert!(!swipe.commits(200));
            assert_eq!(swipe.progress(200), FULL);
        }
    }
}
