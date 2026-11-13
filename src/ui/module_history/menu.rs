//! The history window's context menu and the acts it shares with the detail
//! sheet. A row offers Open, Show in folder and Copy (a recording's file, a
//! still's image, a colour's code or a measure's text) when it has them: an
//! entry with no file has no Open or Show in folder, and one whose file
//! cannot be reached keeps them dimmed. Text has none, so it has no menu.
//! The menu is a plate inside the window, 232 wide, at the pointer or at the
//! row the key opened it on, kept inside the window.

// -- Crate Imports --
use crate::locale::TextKey;
use crate::render::{Glyph, LogicalPoint, LogicalRect, LogicalSize};
use crate::ui::copy::HISTORY_OPEN;
use crate::ui::glyphs::glyph_edit::{EXTERNAL, FOLDER};
use crate::ui::glyphs::glyph_tools::DUPLICATE;
use crate::ui::status::{HistoryRow, RowAct, RowAction};

pub(super) const MENU_WIDTH: f32 = 232.0;
pub(super) const MENU_ITEM: f32 = 32.0;
pub(super) const MENU_PADDING: f32 = 4.0;
/// How near the window's edge the plate may come.
const MENU_MARGIN: f32 = 8.0;

/// The acts a row offers beyond its own icons.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Acts {
    pub(super) open: Option<RowAction>,
    pub(super) show: Option<RowAction>,
    pub(super) copy: Option<RowAction>,
}

impl Acts {
    /// What `row` offers: the Open it does on a click, its Show in folder,
    /// and the first copy among its icons.
    pub(super) fn of(row: &HistoryRow) -> Acts {
        let named = |act: RowAct| row.actions.iter().copied().find(|action| action.act == act);
        Acts {
            open: row.primary.filter(|primary| primary.act == RowAct::Open),
            show: named(RowAct::ShowInFolder),
            copy: row.actions.iter().copied().find(|action| action.act.copies()),
        }
    }

    /// The menu's items, top to bottom.
    pub(super) fn items(&self) -> Vec<RowAction> {
        [self.open, self.show, self.copy].into_iter().flatten().collect()
    }

    /// The detail sheet's lead button and the pair under it: Open leads with
    /// Copy and Show in folder under it; an entry with no file leads with
    /// its Copy.
    pub(super) fn lead_and_pair(&self) -> (Option<RowAction>, Vec<RowAction>) {
        match self.open {
            Some(open) => (Some(open), [self.copy, self.show].into_iter().flatten().collect()),
            None => (self.copy, self.show.into_iter().collect()),
        }
    }
}

/// The words of an act.
pub(super) fn act_label(act: RowAct) -> TextKey {
    match act {
        RowAct::Open => HISTORY_OPEN,
        other => other.tip(),
    }
}

/// The glyph of an act, `None` for one the menu never offers.
pub(super) fn act_glyph(act: RowAct) -> Option<&'static Glyph> {
    match act {
        RowAct::Open => Some(&EXTERNAL),
        RowAct::ShowInFolder => Some(&FOLDER),
        RowAct::Copy | RowAct::CopyImage | RowAct::CopyFile => Some(&DUPLICATE),
        RowAct::Star { .. } => None,
    }
}

/// The open menu: the entry it is on, where it opened, and the item the keys
/// are on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::ui) struct Menu {
    pub(in crate::ui) key: u64,
    pub(super) at: LogicalPoint,
    pub(super) selected: Option<usize>,
}

impl Menu {
    /// Move the keys to the next item of `enabled` that works, round the
    /// ends. Whether they moved.
    pub(super) fn step(&mut self, forward: bool, enabled: &[bool]) -> bool {
        let count = enabled.len() as isize;
        let step = if forward { 1 } else { -1 };
        let from = self.selected.map_or(if forward { -1 } else { count }, |at| at as isize);
        let next = (1..=count).map(|turn| (from + step * turn).rem_euclid(count) as usize).find(|at| enabled[*at]).or(self.selected);
        std::mem::replace(&mut self.selected, next) != next
    }
}

/// The plate of a menu of `items` items opened at `at` in a window of `size`,
/// and each item's box: at `at` when it fits below, else above, always
/// inside the window.
pub(super) fn menu_layout(at: LogicalPoint, items: usize, size: LogicalSize) -> (LogicalRect, Vec<LogicalRect>) {
    let total = MENU_PADDING * 2.0 + MENU_ITEM * items as f32;
    let left = at.x.clamp(MENU_MARGIN, (size.width - MENU_MARGIN - MENU_WIDTH).max(MENU_MARGIN)).round();
    let top = if at.y + total <= size.height - MENU_MARGIN { at.y } else { (at.y - total).max(MENU_MARGIN) }.round();
    let plate = LogicalRect { left, top, right: left + MENU_WIDTH, bottom: top + total };
    let boxes = (0..items)
        .map(|index| {
            let item_top = top + MENU_PADDING + MENU_ITEM * index as f32;
            LogicalRect { top: item_top, bottom: item_top + MENU_ITEM, ..plate }
        })
        .collect();
    (plate, boxes)
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{Acts, Menu, menu_layout};
    use crate::render::{LogicalPoint, LogicalSize};
    use crate::ui::module_history::sample_tests::{colour, measure, recording, shot, text, TODAY};
    use crate::ui::status::{RowAct, RowAction};

    fn acts(item: &crate::ui::WindowItem) -> Vec<RowAct> {
        Acts::of(&item.row).items().iter().map(|action| action.act).collect()
    }

    #[test]
    fn a_screenshot_offers_open_show_in_folder_and_copy_a_recording_copies_its_file() {
        assert_eq!(acts(&shot(1, r"C:\a.png", TODAY, 1)), [RowAct::Open, RowAct::ShowInFolder, RowAct::CopyImage]);
        assert_eq!(acts(&recording(2, r"C:\a.mp4", TODAY, 1)), [RowAct::Open, RowAct::ShowInFolder, RowAct::CopyFile]);
    }

    #[test]
    fn a_clipboard_only_image_has_no_open_or_show_in_folder_and_text_has_no_menu() {
        let mut clipboard = shot(1, r"C:\a.png", TODAY, 1);
        clipboard.row.actions = vec![RowAction { act: RowAct::CopyImage, enabled: true }];
        clipboard.row.primary = clipboard.row.actions.first().copied();
        assert_eq!(acts(&clipboard), [RowAct::CopyImage]);
        assert!(acts(&text(3, TODAY)).is_empty());
        assert_eq!(acts(&measure(4, "142 x 68", TODAY)), [RowAct::Copy]);
        assert_eq!(acts(&colour(5, "#F28C28", (242, 140, 40), TODAY, true)), [RowAct::Copy], "Star is an icon, not a menu item");
    }

    #[test]
    fn the_sheet_leads_with_open_and_pairs_copy_with_show_in_folder_or_leads_with_copy_without_a_file() {
        let acts_of = |item: &crate::ui::WindowItem| Acts::of(&item.row).lead_and_pair();
        let (lead, pair) = acts_of(&shot(1, r"C:\a.png", TODAY, 1));
        assert_eq!(lead.map(|action| action.act), Some(RowAct::Open));
        assert_eq!(pair.iter().map(|action| action.act).collect::<Vec<_>>(), [RowAct::CopyImage, RowAct::ShowInFolder]);
        let (lead, pair) = acts_of(&measure(4, "142 x 68", TODAY));
        assert_eq!((lead.map(|action| action.act), pair.len()), (Some(RowAct::Copy), 0));
        let (lead, pair) = acts_of(&text(3, TODAY));
        assert!(lead.is_none() && pair.is_empty(), "text has nothing to act with");
    }

    #[test]
    fn a_file_that_cannot_be_reached_keeps_its_items_dimmed() {
        let mut gone = shot(1, r"C:\a.png", TODAY, 1);
        gone.row.actions.iter_mut().for_each(|action| action.enabled = false);
        gone.row.primary = gone.row.primary.map(|primary| RowAction { enabled: false, ..primary });
        let items = Acts::of(&gone.row).items();
        assert_eq!(items.len(), 3);
        assert!(items.iter().all(|action| !action.enabled));
    }

    #[test]
    fn the_keys_step_over_dimmed_items_round_the_ends_and_a_step_going_nowhere_says_so() {
        let mut menu = Menu { key: 1, at: LogicalPoint { x: 0.0, y: 0.0 }, selected: None };
        assert!(menu.step(true, &[false, true, true]));
        assert_eq!(menu.selected, Some(1));
        assert!(menu.step(true, &[false, true, true]));
        assert!(menu.step(true, &[false, true, true]));
        assert_eq!(menu.selected, Some(1), "round the end, over the dimmed first");
        assert!(menu.step(false, &[false, true, true]));
        assert_eq!(menu.selected, Some(2));
        let mut lone = Menu { selected: Some(1), ..menu };
        assert!(!lone.step(true, &[false, true, false]), "one item that works: nowhere to go");
        let mut up = Menu { selected: None, ..menu };
        assert!(up.step(false, &[true, true, false]));
        assert_eq!(up.selected, Some(1), "Up from nothing goes to the last that works");
    }

    #[test]
    fn the_plate_opens_at_the_pointer_flips_up_at_the_foot_and_stays_inside_the_window() {
        let window = LogicalSize { width: 640.0, height: 440.0 };
        let (plate, boxes) = menu_layout(LogicalPoint { x: 100.0, y: 100.0 }, 3, window);
        assert_eq!((plate.left, plate.top, plate.width(), plate.height()), (100.0, 100.0, 232.0, 104.0));
        assert_eq!((boxes[0].top, boxes[2].bottom), (104.0, 200.0));
        let (low, _) = menu_layout(LogicalPoint { x: 100.0, y: 400.0 }, 3, window);
        assert_eq!(low.bottom, 400.0, "above the pointer when it does not fit below");
        let (edge, _) = menu_layout(LogicalPoint { x: 630.0, y: 10.0 }, 1, window);
        assert_eq!((edge.right, edge.top), (632.0, 10.0), "8 from the right edge");
        let (corner, _) = menu_layout(LogicalPoint { x: 5.0, y: 5.0 }, 3, LogicalSize { width: 200.0, height: 60.0 });
        assert!(corner.left >= 8.0 && corner.top >= 8.0, "a window too small still keeps the margin: {corner:?}");
    }
}
