//! Where the parts of the Colours view's docked column sit, in window DIPs,
//! inside a column 12 in from its edges: at the top the colour shown as a
//! hexagon beside its swatch and the Pick button, under it the formats card
//! (HEX, RGB and HSL, a row of 36 each), and pinned at the foot the contrast
//! card, its specimen and the line of the ratio and its marks.

// -- Crate Imports --
use super::layout::rect;
use crate::render::LogicalRect;
use crate::ui::hexpick::FORMAT_ROW;

/// The room round the column's parts.
pub(super) const PADDING: f32 = 12.0;
/// The hexagon's width and height, the room after it, and the height of the
/// swatch and of the Pick button beside it.
const LOUPE_WIDTH: f32 = 112.0;
const HEAD: f32 = 96.0;
const HEAD_GAP: f32 = 12.0;
const SWATCH_HEIGHT: f32 = 40.0;
const PICK_TOP: f32 = 48.0;
const PICK_HEIGHT: f32 = 32.0;
/// The room between the head and the card.
const CARD_GAP: f32 = 8.0;
/// The specimen's height, and the two lines the ratio and its marks may
/// take under it.
pub(super) const SPECIMEN: f32 = 48.0;
pub(super) const RATIO_LINE: f32 = 18.0;
const RATIO_GAP: f32 = 4.0;

/// The parts of a column.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct DockParts {
    pub(super) loupe: LogicalRect,
    pub(super) swatch: LogicalRect,
    pub(super) pick: LogicalRect,
    pub(super) card: LogicalRect,
    pub(super) specimen: LogicalRect,
    /// The top of the line under the specimen.
    pub(super) ratio_top: f32,
    /// The room the contrast card's lines may fill, from its left to its
    /// right.
    pub(super) inner: (f32, f32),
}

/// The parts of the column `dock`.
pub(super) fn dock_parts(dock: LogicalRect) -> DockParts {
    let (left, right) = (dock.left + PADDING, dock.right - PADDING);
    let top = dock.top + PADDING;
    let loupe = rect(left, top, left + LOUPE_WIDTH, top + HEAD);
    let beside = loupe.right + HEAD_GAP;
    let swatch = rect(beside, top, right, top + SWATCH_HEIGHT);
    let pick = rect(beside, top + PICK_TOP, right, top + PICK_TOP + PICK_HEIGHT);
    let card = rect(left, loupe.bottom + CARD_GAP, right, loupe.bottom + CARD_GAP + FORMAT_ROW * 3.0);
    let foot = dock.bottom - PADDING - 2.0 * RATIO_LINE - RATIO_GAP;
    let specimen = rect(left, foot - SPECIMEN, right, foot);
    DockParts { loupe, swatch, pick, card, specimen, ratio_top: foot + RATIO_GAP, inner: (left, right) }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::dock_parts;
    use crate::render::LogicalSize;
    use crate::ui::module_history::colours::dock_width;
    use crate::ui::module_history::layout::{Frame, MODULES_HISTORY_MINIMUM_SIZE, MODULES_HISTORY_SIZE, main_width, strip_beside};

    /// The frame of a window of `size` with the Colours view's column.
    fn docked(size: LogicalSize) -> Frame {
        let frame = Frame::of(size, 40.0, false);
        frame.docked(Some(dock_width(frame.main.width())))
    }

    #[test]
    fn every_part_fits_the_column_at_the_largest_and_the_smallest_window() {
        for size in [MODULES_HISTORY_SIZE, MODULES_HISTORY_MINIMUM_SIZE] {
            let frame = docked(size);
            let dock = frame.dock.expect("docked");
            assert_eq!(dock.width(), dock_width(frame.main.width()));
            let parts = dock_parts(dock);
            assert!(parts.card.bottom <= parts.specimen.top, "{}: the card {:?} meets the specimen {:?}", size.width, parts.card, parts.specimen);
            assert!(parts.pick.bottom <= parts.loupe.bottom && parts.swatch.right <= dock.right, "{}: the head fits", size.width);
            assert!(parts.ratio_top + 2.0 * super::RATIO_LINE <= dock.bottom - super::PADDING + 0.01, "{}: two lines of marks fit", size.width);
            assert!(parts.pick.width() >= 90.0, "{}: Pick has {}", size.width, parts.pick.width());
        }
    }

    #[test]
    fn the_column_runs_the_full_height_where_the_list_holds_the_strip_and_starts_under_it_below_that() {
        let wide = docked(MODULES_HISTORY_SIZE);
        let dock = wide.dock.expect("docked");
        assert_eq!(dock.top, wide.main.top, "beside the strip at 880");
        assert_eq!(wide.strip.right, dock.left - 1.0);
        assert_eq!(wide.strip.right, wide.list.right, "the strip sits over the list only");
        let narrow = docked(MODULES_HISTORY_MINIMUM_SIZE);
        let dock = narrow.dock.expect("docked");
        assert_eq!((dock.top, narrow.strip.right), (narrow.strip.bottom + 1.0, narrow.main.right), "under a full-width strip at 640");
        assert!(strip_beside(396.0) && !strip_beside(395.0), "the one threshold");
        // The window width that crosses it, as the list is the main area less the column and its hairline.
        let crossing = |width: f32| strip_beside(main_width(width) - dock_width(main_width(width)) - 1.0);
        assert!(crossing(880.0) && crossing(870.0) && !crossing(860.0) && !crossing(640.0));
    }

    #[test]
    fn the_list_and_the_column_share_the_main_area_without_touching() {
        for size in [MODULES_HISTORY_SIZE, MODULES_HISTORY_MINIMUM_SIZE] {
            let frame = docked(size);
            let (list, dock, rule) = (frame.list, frame.dock.expect("docked"), frame.dock_rule().expect("a rule"));
            assert!(list.right <= rule.left && rule.right <= dock.left, "{}: list {list:?}, rule {rule:?}, dock {dock:?}", size.width);
            assert_eq!(dock.right, frame.main.right);
            assert!(list.width() >= 200.0, "{}: the list keeps {}", size.width, list.width());
            assert_eq!(Frame::of(size, 40.0, false).docked(None).dock, None);
        }
    }
}
