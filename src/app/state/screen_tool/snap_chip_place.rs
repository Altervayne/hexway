//! Where Hexsnap's chip goes on the screen a capture was taken on: at the
//! corner by the end of that screen's bar, 16 DIP in. Beside a bottom bar it
//! sits bottom-right just above the bar, beside a top bar top-right just
//! under it, beside a left or right bar at the bottom just off the bar; an
//! island bar shorter than its edge keeps the chip flush with its own end.
//! With no bar on that screen it sits bottom-right of the work area. The
//! chip always stays inside the work area, and on a screen that is still
//! there: one taken away gives way to the main screen.

// -- Crate Imports --
use super::ScreenTool;
use crate::config::DockEdge;
use crate::platform::ScreenRectangle;

impl ScreenTool {
    /// Whether Hexsnap's chip shows.
    pub(in crate::app::state) fn chip_stands(&self) -> bool {
        self.snap_chip.showing()
    }
}

/// The chip's window, `(width, height)` physical pixels, for a capture on a
/// screen whose work area is `work_area` and whose bar, if any, docks on
/// `edge` at `bar`; `inset` is 16 DIP in that screen's pixels.
pub(in crate::app::state) fn snap_chip_placement(
    bar: Option<(DockEdge, ScreenRectangle)>,
    work_area: ScreenRectangle,
    (width, height): (i32, i32),
    inset: i32,
) -> ScreenRectangle {
    // An island ends short of its edge: the chip lines up with that end.
    let right_end = |bar: ScreenRectangle| match bar.right < work_area.right {
        true => bar.right - width,
        false => work_area.right - inset - width,
    };
    let bottom_end = |bar: ScreenRectangle| match bar.bottom < work_area.bottom {
        true => bar.bottom - height,
        false => work_area.bottom - inset - height,
    };
    let (left, top) = match bar {
        Some((DockEdge::Bottom, bar)) => (right_end(bar), bar.top.min(work_area.bottom) - inset - height),
        Some((DockEdge::Top, bar)) => (right_end(bar), bar.bottom.max(work_area.top) + inset),
        Some((DockEdge::Left, bar)) => (bar.right.max(work_area.left) + inset, bottom_end(bar)),
        Some((DockEdge::Right, bar)) => (bar.left.min(work_area.right) - inset - width, bottom_end(bar)),
        None => (work_area.right - inset - width, work_area.bottom - inset - height),
    };
    let left = left.clamp(work_area.left, (work_area.right - width).max(work_area.left));
    let top = top.clamp(work_area.top, (work_area.bottom - height).max(work_area.top));
    ScreenRectangle { left, top, right: left + width, bottom: top + height }
}

/// The screen a chip meant for `wanted` shows on among the `screens` there
/// are now, each with whether it is the main one: `wanted` while it is still
/// there, else the main screen, else the first.
pub(super) fn screen_now(wanted: ScreenRectangle, screens: &[(ScreenRectangle, bool)]) -> Option<ScreenRectangle> {
    let still = screens.iter().find(|(bounds, _)| *bounds == wanted);
    let main = || screens.iter().find(|(_, primary)| *primary);
    still.or_else(main).or(screens.first()).map(|(bounds, _)| *bounds)
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::snap_chip_placement;
    use crate::app::state::bar_stand::stand_on;
    use crate::config::DockEdge;
    use crate::platform::ScreenRectangle;

    fn rectangle(left: i32, top: i32, right: i32, bottom: i32) -> ScreenRectangle {
        ScreenRectangle { left, top, right, bottom }
    }

    const SIZE: (i32, i32) = (360, 100);

    #[test]
    fn the_chip_sits_at_the_end_of_the_bar_on_every_edge() {
        let bottom = snap_chip_placement(Some((DockEdge::Bottom, rectangle(0, 1032, 1920, 1080))), rectangle(0, 0, 1920, 1032), SIZE, 16);
        assert_eq!(bottom, rectangle(1544, 916, 1904, 1016), "bottom-right, 16 over the bar");
        let top = snap_chip_placement(Some((DockEdge::Top, rectangle(0, 0, 1920, 48))), rectangle(0, 48, 1920, 1080), SIZE, 16);
        assert_eq!(top, rectangle(1544, 64, 1904, 164), "top-right, 16 under the bar");
        let left = snap_chip_placement(Some((DockEdge::Left, rectangle(0, 0, 64, 1080))), rectangle(64, 0, 1920, 1080), SIZE, 16);
        assert_eq!(left, rectangle(80, 964, 440, 1064), "bottom, 16 off a left bar");
        let right = snap_chip_placement(Some((DockEdge::Right, rectangle(1856, 0, 1920, 1080))), rectangle(0, 0, 1856, 1080), SIZE, 16);
        assert_eq!(right, rectangle(1480, 964, 1840, 1064), "bottom, 16 off a right bar");
    }

    #[test]
    fn over_a_dock_the_chip_stands_off_its_plate() {
        let stand = stand_on(rectangle(0, 992, 1920, 1080), rectangle(0, 32, 1920, 992), 9);
        let over = snap_chip_placement(Some((DockEdge::Bottom, stand.bounds)), stand.work_area, SIZE, 16);
        assert_eq!(over, rectangle(1544, 885, 1904, 985), "16 over the plate at 1001");
    }

    #[test]
    fn an_island_keeps_the_chip_flush_with_its_own_end_on_every_edge() {
        let work = rectangle(0, 0, 1920, 1080);
        let island = rectangle(560, 1012, 1360, 1060);
        let over = snap_chip_placement(Some((DockEdge::Bottom, island)), work, SIZE, 16);
        assert_eq!(over, rectangle(1000, 896, 1360, 996), "flush with the island's right end, 16 over it");
        let top = snap_chip_placement(Some((DockEdge::Top, rectangle(560, 20, 1360, 68))), work, SIZE, 16);
        assert_eq!(top, rectangle(1000, 84, 1360, 184), "flush with its right end, 16 under it");
        let left = snap_chip_placement(Some((DockEdge::Left, rectangle(20, 240, 84, 840))), work, SIZE, 16);
        assert_eq!(left, rectangle(100, 740, 460, 840), "flush with its bottom end, 16 off it");
        let right = snap_chip_placement(Some((DockEdge::Right, rectangle(1836, 240, 1900, 840))), work, SIZE, 16);
        assert_eq!(right, rectangle(1460, 740, 1820, 840));
    }

    #[test]
    fn no_bar_puts_the_chip_bottom_right() {
        let alone = snap_chip_placement(None, rectangle(1920, 0, 3840, 1040), SIZE, 24);
        assert_eq!(alone, rectangle(3456, 916, 3816, 1016), "16 DIP at 150 percent is 24 pixels");
    }

    #[test]
    fn a_chip_for_a_screen_taken_away_goes_to_the_main_screen() {
        let (main, side) = (rectangle(0, 0, 1920, 1080), rectangle(1920, 0, 3840, 1080));
        assert_eq!(super::screen_now(side, &[(main, true), (side, false)]), Some(side), "still there");
        assert_eq!(super::screen_now(side, &[(main, true)]), Some(main), "unplugged: the main screen");
        let other = rectangle(-1280, 0, 0, 1024);
        assert_eq!(super::screen_now(side, &[(other, false), (main, false)]), Some(other), "no main: the first");
        assert_eq!(super::screen_now(side, &[]), None);
    }

    #[test]
    fn the_chip_stays_inside_a_small_work_area() {
        let cramped = snap_chip_placement(None, rectangle(0, 0, 300, 80), SIZE, 16);
        assert_eq!((cramped.left, cramped.top), (0, 0));
    }
}
