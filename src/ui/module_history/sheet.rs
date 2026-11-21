//! The detail sheet's geometry and words. The sheet is 280 wide at the
//! right of the window's main area, from the strip's top to its foot. From a
//! window 838 wide it docks (`state_dock`): the list ends before it. Narrower
//! it lies over the list, the cells under it never move (one it covers
//! slides clear, `grid::clear_pan`) and what it covers is dimmed. At its top
//! a header row of 20 holds the Close cell, 8 in from the top and the right.
//! Under it, 12 in from each side: the preview well (256 by 160), the entry's name, a line for
//! each fact, the lead button (Edit for a still, split with a chevron that
//! opens a menu of Open; Open for a recording; Copy when there is no file), the pair
//! under it (Copy and Show in folder), then Remove from history across the
//! sheet and, under it, the Delete file link or, while it asks, its confirm
//! (a plate with the question over its two buttons). When the lines do not
//! fit the window's height the facts close up, then the preview shrinks, to
//! nothing if it must, so no button is ever cut.

// -- Crate Imports --
use super::model::FactLabel;
use crate::locale::TextKey;
use crate::render::LogicalRect;
use crate::ui::copy::{
    HISTORY_FACT_CHARACTERS, HISTORY_FACT_TEXT, HISTORY_FACT_LENGTH, HISTORY_FACT_LINES, HISTORY_FACT_LOCATION, HISTORY_FACT_MODE,
    HISTORY_FACT_PIXELS, HISTORY_FACT_SIZE, HISTORY_FACT_TYPE,
};

pub(super) const SHEET_WIDTH: f32 = 280.0;
/// A window this wide or wider docks the sheet; a narrower one lies it over
/// the list (193 for the rail, 281 for the sheet and its hairline, 364 for
/// two columns of cells and the track).
const DOCK_FROM: f32 = 838.0;
pub(super) const PADDING: f32 = 12.0;
/// The Close cell's side and its room from the sheet's top and right, and the
/// header row that holds it, which everything else sits under.
const CLOSE_SIDE: f32 = 20.0;
const CLOSE_INSET: f32 = 8.0;
pub(super) const HEADER_ROW: f32 = 20.0;
pub(super) const PREVIEW_WIDTH: f32 = 256.0;
pub(super) const PREVIEW_HEIGHT: f32 = 160.0;
const NAME_HEIGHT: f32 = 20.0;
const FACT_HEIGHT: f32 = 16.0;
/// How wide a fact's label column is, and the room between it and its value.
pub(super) const LABEL_WIDTH: f32 = 76.0;
pub(super) const LABEL_GAP: f32 = 8.0;
const LEAD_HEIGHT: f32 = 32.0;
const BUTTON_HEIGHT: f32 = 28.0;
const DELETE_HEIGHT: f32 = 24.0;
/// The confirm of a delete: its padding, its question's line, and the room
/// between the question and its buttons of 28.
pub(super) const CONFIRM_PADDING: f32 = 10.0;
pub(super) const QUESTION_HEIGHT: f32 = 20.0;
const CONFIRM_HEIGHT: f32 = 2.0 * CONFIRM_PADDING + QUESTION_HEIGHT + GAP + 28.0;
const GAP: f32 = 8.0;
const PAIR_GAP: f32 = 6.0;
/// The room between the facts, from the most down to none, as the height lets.
const FACT_GAPS: [f32; 5] = [8.0, 6.0, 4.0, 2.0, 0.0];

/// The chevron half of a split lead button: its width.
pub(super) const CHEVRON_WIDTH: f32 = 32.0;

/// A lead button split in two: the Edit half, which fills what the chevron
/// leaves, and the chevron half, 32 wide, at its right.
pub(super) fn split_lead(lead: LogicalRect) -> (LogicalRect, LogicalRect) {
    let edge = (lead.right - CHEVRON_WIDTH).max(lead.left);
    (LogicalRect { right: edge, ..lead }, LogicalRect { left: edge, ..lead })
}

/// The sheet over `main`, the window's main area.
pub(super) fn sheet_rect(main: LogicalRect) -> LogicalRect {
    LogicalRect { left: (main.right - SHEET_WIDTH).max(main.left), ..main }
}

/// Whether a window `width` wide docks the sheet.
pub(super) fn docks(width: f32) -> bool {
    width >= DOCK_FROM
}

/// The words of a fact's label.
pub(super) fn fact_label(label: FactLabel) -> TextKey {
    match label {
        FactLabel::Kind => HISTORY_FACT_TYPE,
        FactLabel::Pixels => HISTORY_FACT_PIXELS,
        FactLabel::Length => HISTORY_FACT_LENGTH,
        FactLabel::Size => HISTORY_FACT_SIZE,
        FactLabel::Location => HISTORY_FACT_LOCATION,
        FactLabel::Mode => HISTORY_FACT_MODE,
        FactLabel::Lines => HISTORY_FACT_LINES,
        FactLabel::Characters => HISTORY_FACT_CHARACTERS,
        FactLabel::Text => HISTORY_FACT_TEXT,
    }
}

/// Where the parts of one sheet sit.
#[derive(Debug)]
pub(super) struct SheetBoxes {
    /// The Close cell, in the header row over the preview.
    pub(super) close: LogicalRect,
    pub(super) preview: LogicalRect,
    pub(super) name: LogicalRect,
    pub(super) facts: Vec<LogicalRect>,
    pub(super) lead: Option<LogicalRect>,
    /// The buttons of the pair, left to right; one fills the width.
    pub(super) pair: Vec<LogicalRect>,
    pub(super) remove: LogicalRect,
    /// The Delete file link, or its confirm while it asks.
    pub(super) delete: LogicalRect,
}

/// The parts of `sheet`: the Close cell, and under its row `facts` lines, a
/// lead button when `lead`, and
/// `pair` buttons (0 to 2) under it; `delete` when the entry offers Delete
/// file, holding its confirm while it asks. The facts close up first, then
/// the preview shrinks, down to nothing, so Remove and Delete stay whole.
pub(super) fn sheet_boxes(sheet: LogicalRect, facts: usize, (lead, pair): (bool, usize), delete: Option<bool>) -> SheetBoxes {
    let (left, right) = (sheet.left + PADDING, sheet.right - PADDING);
    let across = |top: f32, height: f32| LogicalRect { left, top, right, bottom: top + height };
    let asking = delete == Some(true);
    let lay = |fact_gap: f32, preview_height: f32| {
        let close = LogicalRect {
            left: sheet.right - CLOSE_INSET - CLOSE_SIDE,
            top: sheet.top + CLOSE_INSET,
            right: sheet.right - CLOSE_INSET,
            bottom: sheet.top + CLOSE_INSET + CLOSE_SIDE,
        };
        let mut top = sheet.top + PADDING + HEADER_ROW;
        let preview = LogicalRect { left, top, right: left + PREVIEW_WIDTH, bottom: top + preview_height };
        top = preview.bottom + GAP;
        let name = across(top, NAME_HEIGHT);
        top = name.bottom + GAP;
        let mut rows = Vec::with_capacity(facts);
        for index in 0..facts {
            rows.push(across(top, FACT_HEIGHT));
            top += FACT_HEIGHT + if index + 1 < facts { fact_gap } else { GAP };
        }
        // A spacer of 4 between the facts and the buttons, a gap each side.
        top += 4.0 + GAP;
        let lead = lead.then(|| across(top, LEAD_HEIGHT));
        if lead.is_some() {
            top += LEAD_HEIGHT + GAP;
        }
        let half = (right - left - PAIR_GAP) / 2.0;
        let buttons = (0..pair)
            .map(|index| match pair {
                1 => across(top, BUTTON_HEIGHT),
                _ => {
                    let start = left + index as f32 * (half + PAIR_GAP);
                    LogicalRect { left: start, top, right: start + half, bottom: top + BUTTON_HEIGHT }
                }
            })
            .collect::<Vec<_>>();
        if pair > 0 {
            top += BUTTON_HEIGHT + GAP;
        }
        let remove = across(top, BUTTON_HEIGHT);
        let delete = across(remove.bottom + GAP, if asking { CONFIRM_HEIGHT } else { DELETE_HEIGHT });
        SheetBoxes { close, preview, name, facts: rows, lead, pair: buttons, remove, delete }
    };
    let drawn_bottom = |boxes: &SheetBoxes| if delete.is_some() { boxes.delete.bottom } else { boxes.remove.bottom };
    let fits = |boxes: &SheetBoxes| drawn_bottom(boxes) <= sheet.bottom - GAP;
    if let Some(boxes) = FACT_GAPS.iter().map(|gap| lay(*gap, PREVIEW_HEIGHT)).find(fits) {
        return boxes;
    }
    let closed = lay(0.0, PREVIEW_HEIGHT);
    let over = drawn_bottom(&closed) - (sheet.bottom - GAP);
    lay(0.0, (PREVIEW_HEIGHT - over).max(0.0).floor())
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{SHEET_WIDTH, docks, sheet_boxes, sheet_rect, split_lead};
    use crate::render::LogicalRect;

    #[test]
    fn a_split_lead_is_an_edit_half_and_a_chevron_half_of_32_that_meet_without_a_gap() {
        let sheet = sheet_rect(main_area(687.0, 560.0));
        let lead = sheet_boxes(sheet, 5, (true, 2), Some(false)).lead.expect("a lead button");
        let (edit, more) = split_lead(lead);
        assert_eq!((more.width(), more.right, more.top, more.bottom), (32.0, lead.right, lead.top, lead.bottom));
        assert_eq!((edit.left, edit.right, edit.height()), (lead.left, more.left, 32.0));
        assert!(edit.width() > more.width(), "Edit keeps the room");
        let tiny = split_lead(LogicalRect { left: 0.0, top: 0.0, right: 20.0, bottom: 32.0 });
        assert!(tiny.0.width() >= 0.0, "a lead narrower than the chevron never turns inside out");
    }

    fn main_area(width: f32, height: f32) -> LogicalRect {
        LogicalRect { left: 193.0, top: 40.0, right: 193.0 + width, bottom: 40.0 + height }
    }

    #[test]
    fn the_sheet_is_280_over_the_right_of_the_main_area_whole_height_and_never_wider_than_it() {
        let sheet = sheet_rect(main_area(687.0, 560.0));
        assert_eq!((sheet.left, sheet.right, sheet.top, sheet.bottom, sheet.width()), (600.0, 880.0, 40.0, 600.0, SHEET_WIDTH));
        let narrow = sheet_rect(main_area(200.0, 400.0));
        assert_eq!(narrow.left, 193.0, "a main area narrower than the sheet is covered whole");
    }

    #[test]
    fn a_window_docks_the_sheet_from_838() {
        assert!(!docks(837.0) && !docks(800.0) && !docks(640.0));
        assert!(docks(838.0) && docks(880.0));
    }

    #[test]
    fn the_close_cell_is_20_square_8_in_from_the_top_and_the_right_in_a_header_row_over_the_preview() {
        let sheet = sheet_rect(main_area(687.0, 560.0));
        let boxes = sheet_boxes(sheet, 5, (true, 2), Some(false));
        let close = boxes.close;
        assert_eq!((close.left, close.top, close.right, close.bottom), (852.0, 48.0, 872.0, 68.0));
        assert_eq!(boxes.preview.top - sheet.top, 32.0, "the preview sits 20 lower than the padding alone put it");
        assert!(close.bottom <= boxes.preview.top, "the cell is over the preview, not on it");
    }

    #[test]
    fn the_preview_is_256_by_160_12_in_under_the_header_row_and_the_buttons_follow_the_facts() {
        let sheet = sheet_rect(main_area(687.0, 560.0));
        let boxes = sheet_boxes(sheet, 5, (true, 2), Some(false));
        assert_eq!((boxes.preview.left, boxes.preview.top, boxes.preview.width(), boxes.preview.height()), (612.0, 72.0, 256.0, 160.0));
        assert_eq!(boxes.facts.len(), 5);
        assert!(boxes.facts.windows(2).all(|pair| pair[1].top - pair[0].bottom == 8.0), "8 between the facts when there is room");
        let lead = boxes.lead.expect("a lead button");
        assert!(lead.top > boxes.facts[4].bottom && lead.height() == 32.0);
        assert_eq!((boxes.pair[0].width(), boxes.pair[1].left - boxes.pair[0].right), (125.0, 6.0));
        assert!(boxes.pair[0].top > lead.bottom);
        assert_eq!((boxes.remove.top - boxes.pair[0].bottom, boxes.remove.height(), boxes.remove.width()), (8.0, 28.0, 256.0), "Remove across the sheet");
        assert_eq!((boxes.delete.top - boxes.remove.bottom, boxes.delete.height()), (8.0, 24.0), "the Delete file link under it");
        let asking = sheet_boxes(sheet, 5, (true, 2), Some(true));
        assert_eq!((asking.delete.top, asking.delete.height()), (boxes.delete.top, 76.0), "its confirm takes its place");
    }

    #[test]
    fn in_the_smallest_window_the_facts_close_up_then_the_preview_shrinks_so_remove_and_delete_stay_whole() {
        let sheet = sheet_rect(main_area(447.0, 400.0));
        for facts in [3, 5, 6] {
            for delete in [None, Some(false), Some(true)] {
                let boxes = sheet_boxes(sheet, facts, (true, 2), delete);
                let last = if delete.is_some() { boxes.delete } else { boxes.remove };
                assert!(last.bottom <= sheet.bottom - 8.0, "{facts} facts, {delete:?}: they end at {} of {}", last.bottom, sheet.bottom);
                assert_eq!(boxes.remove.height(), 28.0);
                assert!(boxes.facts.windows(2).all(|pair| pair[1].top >= pair[0].bottom), "the facts never overlap");
            }
        }
        let asking = sheet_boxes(sheet, 6, (true, 2), Some(true));
        assert!(asking.preview.height() < 160.0, "six facts and the confirm: the preview gave way to {}", asking.preview.height());
        let roomy = sheet_boxes(sheet_rect(main_area(447.0, 560.0)), 3, (true, 2), Some(false));
        assert_eq!((roomy.facts[1].top - roomy.facts[0].bottom, roomy.preview.height()), (8.0, 160.0), "with room, nothing gives way");
    }

    #[test]
    fn a_single_button_in_the_pair_fills_the_width_and_no_lead_leaves_the_pair_under_the_facts() {
        let sheet = sheet_rect(main_area(687.0, 560.0));
        let one = sheet_boxes(sheet, 2, (false, 1), None);
        assert_eq!(one.lead, None);
        assert_eq!(one.pair[0].width(), 256.0);
        let none = sheet_boxes(sheet, 2, (false, 0), None);
        assert!(none.pair.is_empty() && none.lead.is_none());
    }
}
