//! Where a submenu sits beside its menu, as Windows' own: `SUBMENU_GAP` off
//! the menu's panel on its trailing side (its leading side on a right bar),
//! on the other side when it does not fit there or would run under the notch
//! in a top bar's middle, else kept on the work area over the menu. Its first
//! row lines up with the row that opened it, and it
//! never reaches past the menu's bar-side edge: on a bottom bar it ends level
//! with the menu's foot and grows upward, as when a confirm opens in it. The
//! window holds the panel inside a shadow margin, which may reach past the
//! work area.

// -- Crate Imports --
use crate::config::DockEdge;
use crate::platform::ScreenRectangle;

/// How far a submenu's panel stands off its menu's, in DIPs.
pub(in crate::app::state) const SUBMENU_GAP: f32 = 4.0;

/// The submenu's window, `size` its width and height with its shadow
/// `margin` on every side, beside the menu's `panel` whose opening row's top
/// is `opener_top`, on a bar docked on `edge`, clear of the `notch` from side
/// to side while its leading side has room, inside `work_area`; `gap` between
/// the panels and `first_row` from the window's top to its first row's. All in
/// physical pixels.
pub(crate) fn cascade_placement(
    (edge, notch): (DockEdge, Option<(i32, i32)>),
    (panel, opener_top): (ScreenRectangle, i32),
    work_area: ScreenRectangle,
    (width, height): (i32, i32),
    (margin, gap, first_row): (i32, i32, i32),
) -> ScreenRectangle {
    let trailing = panel.right + gap - margin;
    let leading = panel.left - gap + margin - width;
    let fits = |left: i32| left + margin >= work_area.left && left + width - margin <= work_area.right;
    let under = |(start, end): (i32, i32)| trailing + margin < end && trailing + width - margin > start;
    let sides = match edge {
        DockEdge::Right => [leading, trailing],
        _ if notch.is_some_and(under) => [leading, trailing],
        _ => [trailing, leading],
    };
    let (least_left, least_top) = (work_area.left - margin, work_area.top - margin);
    let left = sides
        .into_iter()
        .find(|left| fits(*left))
        .unwrap_or_else(|| sides[0].clamp(least_left, (work_area.right + margin - width).max(least_left)));
    let aligned = opener_top - first_row;
    let top = match edge {
        DockEdge::Bottom => aligned.min(panel.bottom + margin - height),
        DockEdge::Top => aligned.max(panel.top - margin),
        DockEdge::Left | DockEdge::Right => aligned,
    };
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
    use super::cascade_placement;
    use crate::config::DockEdge;
    use crate::platform::ScreenRectangle;

    const fn rect(left: i32, top: i32, right: i32, bottom: i32) -> ScreenRectangle {
        ScreenRectangle { left, top, right, bottom }
    }

    /// 8 of shadow, 4 between the panels, the first row 16 down the window.
    const SPACING: (i32, i32, i32) = (8, 4, 16);
    const BOTTOM_WORK: ScreenRectangle = rect(0, 0, 1920, 1032);

    #[test]
    fn on_a_bottom_bar_it_ends_level_with_the_menu_s_foot_and_grows_upward() {
        let panel = rect(0, 600, 260, 1024);
        let child = cascade_placement((DockEdge::Bottom, None), (panel, 1000), BOTTOM_WORK, (216, 200), SPACING);
        assert_eq!(child.left + 8, 264, "4 off the menu's trailing side");
        assert_eq!(child.bottom - 8, 1024, "level feet");
        let confirming = cascade_placement((DockEdge::Bottom, None), (panel, 1000), BOTTOM_WORK, (216, 260), SPACING);
        assert_eq!((confirming.bottom, confirming.top), (child.bottom, child.top - 60), "a confirm grows it upward");
        let high = cascade_placement((DockEdge::Bottom, None), (panel, 640), BOTTOM_WORK, (216, 200), SPACING);
        assert_eq!(high.top + 16, 640, "the first row beside the opener while it fits");
    }

    #[test]
    fn on_a_top_bar_and_the_side_bars_the_first_row_meets_the_opener() {
        let top = cascade_placement((DockEdge::Top, None), (rect(0, 56, 260, 480), 400), rect(0, 48, 1920, 1080), (216, 200), SPACING);
        assert_eq!((top.left + 8, top.top + 16), (264, 400));
        let left = cascade_placement((DockEdge::Left, None), (rect(56, 0, 316, 400), 300), rect(48, 0, 1920, 1080), (216, 200), SPACING);
        assert_eq!((left.left + 8, left.top + 16), (320, 300), "away from the bar");
        let right = cascade_placement((DockEdge::Right, None), (rect(1600, 0, 1864, 400), 300), rect(0, 0, 1872, 1080), (216, 200), SPACING);
        assert_eq!((right.right - 8, right.top + 16), (1596, 300), "its leading side, away from the bar");
        let roomy = cascade_placement((DockEdge::Right, None), (rect(1000, 0, 1264, 400), 300), rect(0, 0, 1872, 1080), (216, 200), SPACING);
        assert_eq!(roomy.right - 8, 996, "the leading side first, with room on both");
    }

    #[test]
    fn it_flips_where_the_trailing_side_has_no_room_and_else_lies_over_the_menu() {
        let at_the_end = cascade_placement((DockEdge::Bottom, None), (rect(1660, 600, 1920, 1024), 900), BOTTOM_WORK, (216, 200), SPACING);
        assert_eq!(at_the_end.right - 8, 1656, "on the leading side");
        let narrow = rect(0, 0, 500, 1032);
        let neither = cascade_placement((DockEdge::Bottom, None), (rect(120, 600, 380, 1024), 900), narrow, (216, 200), SPACING);
        assert_eq!(neither.right - 8, 500, "kept on the work area, over the menu");
    }

    #[test]
    fn it_keeps_clear_of_the_notch_while_its_leading_side_has_room() {
        let work = rect(0, 32, 1024, 768);
        let notch = Some((420, 604));
        let beside = |panel, notch| cascade_placement((DockEdge::Top, notch), (panel, 60), work, (216, 200), SPACING);
        let end = beside(rect(280, 36, 400, 300), notch);
        assert_eq!(end.right - 8, 276, "it would have run from 404 to 604");
        assert_eq!(beside(rect(280, 36, 400, 300), None).left + 8, 404, "a bar with no notch");
        assert_eq!(beside(rect(60, 36, 200, 300), notch).left + 8, 204, "it ends at 404, before the notch");
        assert_eq!(beside(rect(500, 36, 600, 300), notch).left + 8, 604, "it starts where the notch ends");
        let no_room = beside(rect(100, 36, 360, 300), notch);
        assert_eq!(no_room.left + 8, 364, "under the notch, never off the screen");
    }

    #[test]
    fn on_a_short_screen_it_stays_on_the_work_area() {
        let short = rect(0, 0, 1280, 552);
        let panel = rect(0, 0, 260, 544);
        let near_top = cascade_placement((DockEdge::Bottom, None), (panel, 20), short, (216, 200), SPACING);
        assert_eq!(near_top.top + 16, 20, "a scrolled menu's opener near the top");
        let tall = cascade_placement((DockEdge::Bottom, None), (panel, 300), short, (216, 700), SPACING);
        assert_eq!(tall.top + 8, 0, "taller than the screen: its top on the work area's");
    }
}
