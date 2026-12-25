//! Where a menu opened from the Start button sits, as Windows' own Quick
//! Link menu does: the panel's leading edge on Start's leading edge, on a
//! centred bar too, standing `gap` off the band or the island's outline,
//! away from the bar's edge, and kept on the work area. The window holds the
//! panel inside a shadow margin, which may reach past the work area.

// -- Crate Imports --
use crate::config::DockEdge;
use crate::platform::ScreenRectangle;

/// The menu's window, `size` its width and height with its shadow `margin`
/// on every side, for Start's outline `anchor` on a bar docked on `edge`,
/// inside `work_area`; all in physical pixels.
pub(in crate::app::state) fn leading_placement(
    edge: DockEdge,
    anchor: ScreenRectangle,
    work_area: ScreenRectangle,
    (width, height): (i32, i32),
    (margin, gap): (i32, i32),
) -> ScreenRectangle {
    let (left, top) = match edge {
        DockEdge::Bottom => (anchor.left - margin, anchor.top - gap + margin - height),
        DockEdge::Top => (anchor.left - margin, anchor.bottom + gap - margin),
        DockEdge::Left => (anchor.right + gap - margin, anchor.top - margin),
        DockEdge::Right => (anchor.left - gap + margin - width, anchor.top - margin),
    };
    let (least_left, least_top) = (work_area.left - margin, work_area.top - margin);
    let left = left.clamp(least_left, (work_area.right + margin - width).max(least_left));
    let top = top.clamp(least_top, (work_area.bottom + margin - height).max(least_top));
    ScreenRectangle {
        left,
        top,
        right: left + width,
        bottom: top + height,
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::leading_placement;
    use crate::app::state::bar_stand::{above_band, stand_on};
    use crate::app::state::flyout::cascade_place::cascade_placement;
    use crate::config::DockEdge;
    use crate::platform::ScreenRectangle;

    const fn rect(left: i32, top: i32, right: i32, bottom: i32) -> ScreenRectangle {
        ScreenRectangle { left, top, right, bottom }
    }

    /// A 1920 by 1080 screen with a 48 bar on `edge`, its work area.
    fn work(edge: DockEdge) -> ScreenRectangle {
        match edge {
            DockEdge::Bottom => rect(0, 0, 1920, 1032),
            DockEdge::Top => rect(0, 48, 1920, 1080),
            DockEdge::Left => rect(48, 0, 1920, 1080),
            DockEdge::Right => rect(0, 0, 1872, 1080),
        }
    }

    const SIZE: (i32, i32) = (276, 626);
    const SPACING: (i32, i32) = (8, 8);

    #[test]
    fn over_a_dock_that_hides_a_menu_and_the_one_beside_it_end_above_its_plate() {
        // At 100 and 150 percent on a screen 1024 by 768.
        for (band_top, inset, margin) in [(680, 9, 8), (636, 14, 12)] {
            let band = rect(0, band_top, 1024, 768);
            let work = stand_on(band, above_band(rect(0, 48, 1024, 768), band), inset).work_area;
            let plate = band_top + inset;
            for left in [0, 480, 960] {
                let button = rect(left, plate - 8, left + 56, 760);
                let menu = leading_placement(DockEdge::Bottom, button, work, (276, 500), (margin, margin));
                let shown = rect(menu.left + margin, menu.top + margin, menu.right - margin, menu.bottom - margin);
                let beside = cascade_placement(DockEdge::Bottom, (shown, plate), work, (216, 200), (margin, 4, 16));
                for placed in [menu, beside] {
                    assert!(placed.bottom - margin <= plate, "{band_top} {left}: {placed:?}");
                }
            }
        }
    }

    #[test]
    fn the_panel_s_leading_edge_meets_start_s_and_stands_off_the_band() {
        let start = rect(912, 1032, 960, 1080);
        let bottom = leading_placement(DockEdge::Bottom, start, work(DockEdge::Bottom), SIZE, SPACING);
        assert_eq!((bottom.left + 8, bottom.bottom - 8), (912, 1024), "a centred bar's Start too");
        let top = leading_placement(DockEdge::Top, rect(0, 0, 48, 48), work(DockEdge::Top), SIZE, SPACING);
        assert_eq!((top.left + 8, top.top + 8), (0, 56), "on Start's edge, off the band");
        let left = leading_placement(DockEdge::Left, rect(0, 0, 48, 48), work(DockEdge::Left), SIZE, SPACING);
        assert_eq!((left.left + 8, left.top + 8), (56, 0), "away from the bar's edge");
        let right = leading_placement(DockEdge::Right, rect(1872, 0, 1920, 48), work(DockEdge::Right), SIZE, SPACING);
        assert_eq!((right.right - 8, right.top + 8), (1864, 0));
    }

    #[test]
    fn a_menu_at_the_screen_s_end_or_taller_than_it_stays_on_it() {
        let start = rect(1872, 1032, 1920, 1080);
        let end = leading_placement(DockEdge::Bottom, start, work(DockEdge::Bottom), SIZE, SPACING);
        assert_eq!(end.right - 8, 1920, "slid back onto the screen");
        let short = rect(0, 0, 1280, 552);
        let tall = leading_placement(DockEdge::Bottom, rect(0, 552, 48, 600), short, SIZE, SPACING);
        assert_eq!(tall.top + 8, 0, "its top on the work area's");
    }
}
