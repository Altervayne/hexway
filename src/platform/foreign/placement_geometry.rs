//! The arithmetic of placing a window, apart from any window: fractions of a
//! work area to a visible frame (edges rounded, so frames that share an edge
//! as fractions share it as pixels), a window's own size centred and shrunk
//! to fit, and a visible frame grown by the invisible borders the window
//! manager adds around it.

// -- Crate Imports --
use crate::platform::monitor::ScreenRectangle;

/// The whole work area, in the ten-thousandths a placement is given in.
const WHOLE: i64 = 10_000;

/// The frame `left, top, width, height` ten-thousandths of `work` give. Each
/// edge is rounded on its own.
pub(super) fn frame_in(work: ScreenRectangle, fractions: [u16; 4]) -> ScreenRectangle {
    let [left, top, width, height] = fractions.map(i64::from);
    let along = |start: i32, length: i32, part: i64| {
        start + ((i64::from(length) * part + WHOLE / 2) / WHOLE) as i32
    };
    ScreenRectangle {
        left: along(work.left, work.width(), left),
        top: along(work.top, work.height(), top),
        right: along(work.left, work.width(), (left + width).min(WHOLE)),
        bottom: along(work.top, work.height(), (top + height).min(WHOLE)),
    }
}

/// A frame of `width` by `height` centred in `work`, each side shrunk to fit.
pub(super) fn centered_in(work: ScreenRectangle, (width, height): (i32, i32)) -> ScreenRectangle {
    let width = width.clamp(1, work.width().max(1));
    let height = height.clamp(1, work.height().max(1));
    let left = work.left + (work.width() - width) / 2;
    let top = work.top + (work.height() - height) / 2;
    ScreenRectangle {
        left,
        top,
        right: left + width,
        bottom: top + height,
    }
}

/// Where a window whose visible frame is `before` goes when it is moved to the
/// screen `bounds`, whose work area is `work`: where it is once more than half
/// of it is there, else centred at the `size` it keeps on that screen.
pub(super) fn moved_frame(
    before: ScreenRectangle,
    size: (i32, i32),
    bounds: ScreenRectangle,
    work: ScreenRectangle,
) -> ScreenRectangle {
    if mostly_on(before, bounds) { before } else { centered_in(work, size) }
}

/// Whether more than half of `frame` is on the screen `bounds`.
fn mostly_on(frame: ScreenRectangle, bounds: ScreenRectangle) -> bool {
    let shared = |start: i32, end: i32| i64::from((end - start).max(0));
    let there = shared(frame.left.max(bounds.left), frame.right.min(bounds.right))
        * shared(frame.top.max(bounds.top), frame.bottom.min(bounds.bottom));
    there * 2 > i64::from(frame.width()) * i64::from(frame.height())
}

/// Whether two rectangles share an area larger than zero.
pub(in crate::platform) fn overlaps(first: ScreenRectangle, second: ScreenRectangle) -> bool {
    first.left < second.right
        && second.left < first.right
        && first.top < second.bottom
        && second.top < first.bottom
}

/// Where a window `width` by `height` moves to cross onto the screen whose
/// work area is `work`, at its own size, before it is sized into `frame`:
/// wholly on that screen when it fits, so its scale follows, else centred on
/// it so most of it is there.
pub(super) fn scale_move_origin(
    work: ScreenRectangle,
    frame: ScreenRectangle,
    width: i32,
    height: i32,
) -> (i32, i32) {
    let along = |start: i32, end: i32, wanted: i32, length: i32| {
        if length <= end - start {
            wanted.clamp(start, end - length)
        } else {
            start + (end - start - length) / 2
        }
    };
    (
        along(work.left, work.right, frame.left, width),
        along(work.top, work.bottom, frame.top, height),
    )
}

/// The borders around a visible frame: `outer` less `visible`, per side.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Borders {
    pub(super) left: i32,
    pub(super) top: i32,
    pub(super) right: i32,
    pub(super) bottom: i32,
}

impl Borders {
    pub(super) fn between(outer: ScreenRectangle, visible: ScreenRectangle) -> Borders {
        Borders {
            left: (visible.left - outer.left).max(0),
            top: (visible.top - outer.top).max(0),
            right: (outer.right - visible.right).max(0),
            bottom: (outer.bottom - visible.bottom).max(0),
        }
    }

    /// The window rectangle whose visible frame is `frame`.
    pub(super) fn around(self, frame: ScreenRectangle) -> ScreenRectangle {
        ScreenRectangle {
            left: frame.left - self.left,
            top: frame.top - self.top,
            right: frame.right + self.right,
            bottom: frame.bottom + self.bottom,
        }
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{Borders, centered_in, frame_in, moved_frame, overlaps, scale_move_origin};
    use crate::platform::monitor::ScreenRectangle;

    fn rect(left: i32, top: i32, right: i32, bottom: i32) -> ScreenRectangle {
        ScreenRectangle {
            left,
            top,
            right,
            bottom,
        }
    }

    #[test]
    fn halves_and_thirds_meet_edge_to_edge() {
        let work = rect(0, 0, 1919, 1032);
        let left = frame_in(work, [0, 0, 5000, 10000]);
        let right = frame_in(work, [5000, 0, 5000, 10000]);
        assert_eq!(left.right, right.left);
        assert_eq!((left.left, right.right), (0, 1919));
        let thirds = [
            frame_in(work, [0, 0, 3333, 10000]),
            frame_in(work, [3333, 0, 3334, 10000]),
            frame_in(work, [6667, 0, 3333, 10000]),
        ];
        assert_eq!(thirds[0].right, thirds[1].left);
        assert_eq!(thirds[1].right, thirds[2].left);
        assert_eq!(thirds[2].right, 1919);
    }

    #[test]
    fn a_frame_follows_a_work_area_off_the_origin() {
        let work = rect(-2560, 40, 0, 1440);
        assert_eq!(
            frame_in(work, [5000, 5000, 5000, 5000]),
            rect(-1280, 740, 0, 1440)
        );
    }

    #[test]
    fn a_centred_window_keeps_its_size_and_shrinks_only_to_fit() {
        let work = rect(0, 0, 1000, 800);
        assert_eq!(centered_in(work, (400, 200)), rect(300, 300, 700, 500));
        assert_eq!(centered_in(work, (1200, 900)), rect(0, 0, 1000, 800));
    }

    #[test]
    fn a_move_across_scales_lands_the_window_wholly_on_the_new_screen() {
        let work = rect(1920, 0, 3840, 1040);
        let frame = rect(2880, 0, 3840, 1040);
        // A 1400 wide window put at the frame's corner would hang off the
        // screen; it moves in so all of it is on it.
        assert_eq!(scale_move_origin(work, frame, 1400, 900), (2440, 0));
        assert_eq!(scale_move_origin(work, frame, 400, 300), (2880, 0));
        // Too big to fit: centred, most of it on the new screen.
        assert_eq!(scale_move_origin(work, frame, 2000, 1100), (1880, -30));
    }

    #[test]
    fn edges_round_to_the_nearest_pixel_not_down() {
        // 1001 x 0.5 = 500.5, which rounds up.
        assert_eq!(
            frame_in(rect(0, 0, 1001, 1001), [5000, 5000, 5000, 5000]).left,
            501
        );
        assert_eq!(
            frame_in(rect(0, 0, 999, 999), [3333, 0, 3334, 10000]).left,
            333
        );
    }

    #[test]
    fn borders_grow_the_visible_frame_back_to_the_window() {
        let outer = rect(93, 0, 1007, 507);
        let visible = rect(100, 0, 1000, 500);
        let borders = Borders::between(outer, visible);
        assert_eq!(
            borders,
            Borders {
                left: 7,
                top: 0,
                right: 7,
                bottom: 7
            }
        );
        assert_eq!(
            borders.around(rect(0, 0, 960, 1032)),
            rect(-7, 0, 967, 1039)
        );
        let uneven = Borders::between(rect(90, 0, 1011, 509), visible);
        assert_eq!(
            uneven.around(visible),
            rect(90, 0, 1011, 509),
            "each side its own"
        );
    }

    #[test]
    fn a_window_that_only_reaches_over_the_edge_goes_wholly_to_the_screen_it_is_moved_to() {
        let (bounds, work) = (rect(1920, 0, 3840, 1080), rect(1920, 32, 3840, 1080));
        let straddling = rect(1000, 100, 1930, 700);
        assert!(overlaps(straddling, work), "a few pixels are there already");
        let moved = moved_frame(straddling, (930, 600), bounds, work);
        assert_eq!(moved, rect(2415, 256, 3345, 856), "at one scale: its own size");
        let moved = moved_frame(straddling, (1395, 900), bounds, work);
        assert_eq!((moved.width(), moved.height()), (1395, 900), "at another: the size it keeps there");
        assert!(moved.left >= work.left && moved.right <= work.right && moved.top >= work.top && moved.bottom <= work.bottom);
        assert_eq!(moved_frame(rect(1420, 100, 2420, 700), (1000, 600), bounds, work).left, 2380, "half is not most");
    }

    #[test]
    fn a_window_mostly_on_the_screen_it_is_moved_to_stays_where_it_is() {
        let (bounds, work) = (rect(1920, 0, 3840, 1080), rect(1920, 32, 3840, 1080));
        for there in [rect(1900, 100, 2700, 700), rect(2000, 0, 2900, 700)] {
            assert_eq!(moved_frame(there, (1200, 900), bounds, work), there);
        }
    }
}
