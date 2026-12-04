//! The history window's context menu and the acts it shares with the detail
//! sheet. A row offers Edit (a still), Open, Show in folder and Copy (a
//! recording's file, a still's image, a colour's code or a measure's text)
//! when it has them: an entry with no file has no Open or Show in folder,
//! and one whose file cannot be reached keeps them dimmed. Under a separator
//! every entry offers Remove from history (a cross), and an entry whose file
//! is there as it was captured offers Delete file (the bin), in the critical
//! colour. A starred colour offers its copy alone. The menu is a plate
//! inside the window, 232 wide, at the pointer or at the row the key opened
//! it on, kept inside the window. A still's split Edit button on the sheet
//! opens a menu of Open alone.

// -- Crate Imports --
use super::model::{HistoryKind, WindowItem};
use crate::locale::TextKey;
use crate::render::{Glyph, LogicalPoint, LogicalRect, LogicalSize};
use crate::ui::copy::HISTORY_OPEN;
use crate::ui::glyphs::editor_glyphs::PEN;
use crate::ui::glyphs::glyph_edit::{EXTERNAL, FOLDER};
use crate::ui::glyphs::glyph_tools::DUPLICATE;
use crate::ui::status::{HistoryRow, RowAct, RowAction};

pub(super) const MENU_WIDTH: f32 = 232.0;
pub(super) const MENU_ITEM: f32 = 32.0;
pub(super) const MENU_PADDING: f32 = 4.0;
/// The separator: its hairline and the room above and below it.
const SEPARATOR_ROOM: f32 = 4.0;
pub(super) const SEPARATOR: f32 = 2.0 * SEPARATOR_ROOM + 1.0;
/// How far in from the plate's sides the separator's hairline runs.
pub(super) const SEPARATOR_INSET: f32 = 6.0;
/// How near the window's edge the plate may come.
const MENU_MARGIN: f32 = 8.0;

/// An item of the context menu.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::ui) enum MenuEntry {
    /// One of the row's own acts.
    Act(RowAction),
    /// Remove from history, which every entry offers.
    Remove,
    /// Delete file, offered while the entry's file may go.
    Delete,
}

impl MenuEntry {
    /// Whether it can be done now.
    pub(super) fn enabled(self) -> bool {
        match self {
            MenuEntry::Act(action) => action.enabled,
            MenuEntry::Remove | MenuEntry::Delete => true,
        }
    }
}

/// The menu of `item`, top to bottom, and the place of the first item under
/// the separator, when acts stand above it.
pub(super) fn menu_entries(item: &WindowItem) -> (Vec<MenuEntry>, Option<usize>) {
    let mut entries: Vec<MenuEntry> = Acts::of(&item.row).items().into_iter().map(MenuEntry::Act).collect();
    // A starred colour is no entry of the history to take out.
    if item.kind == HistoryKind::Favourite {
        return (entries, None);
    }
    let separated = (!entries.is_empty()).then_some(entries.len());
    entries.push(MenuEntry::Remove);
    if item.deletable {
        entries.push(MenuEntry::Delete);
    }
    (entries, separated)
}

/// The items of `menu` on `item`: the entry's own, or Open alone for the
/// sheet's Edit button, and the place of the separator, when there is one.
pub(super) fn entries_of(menu: &Menu, item: &WindowItem) -> (Vec<MenuEntry>, Option<usize>) {
    match (menu.split, Acts::of(&item.row).split_open()) {
        (true, Some(open)) => (vec![MenuEntry::Act(open)], None),
        _ => menu_entries(item),
    }
}

/// The acts a row offers beyond its own icons.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Acts {
    pub(super) edit: Option<RowAction>,
    pub(super) open: Option<RowAction>,
    /// The Edit a recording offers after its Open, which still leads.
    pub(super) then_edit: Option<RowAction>,
    pub(super) show: Option<RowAction>,
    pub(super) copy: Option<RowAction>,
}

impl Acts {
    /// What `row` offers: the Edit a still leads with, the Open of its file
    /// (the row's own act, or the one a still keeps for the menu), the Edit a
    /// recording offers after it, its Show in folder, and the first copy
    /// among its icons.
    pub(super) fn of(row: &HistoryRow) -> Acts {
        let named = |act: RowAct| row.actions.iter().copied().find(|action| action.act == act);
        let primary = |wanted: RowAct| row.primary.filter(|primary| primary.act == wanted);
        Acts {
            edit: primary(RowAct::Edit),
            open: row.open.or_else(|| primary(RowAct::Open)),
            then_edit: named(RowAct::Edit),
            show: named(RowAct::ShowInFolder),
            copy: row.actions.iter().copied().find(|action| action.act.copies()),
        }
    }

    /// The Open held in the menu of the sheet's split Edit button: only a
    /// still that leads with Edit keeps one.
    pub(super) fn split_open(&self) -> Option<RowAction> {
        self.edit.and(self.open)
    }

    /// The menu's items, top to bottom.
    pub(super) fn items(&self) -> Vec<RowAction> {
        [self.edit, self.open, self.then_edit, self.show, self.copy].into_iter().flatten().collect()
    }

    /// The detail sheet's lead button and the pair under it: Edit leads a
    /// still, Open a recording, with Copy and Show in folder under it; an
    /// entry with no file leads with its Copy.
    pub(super) fn lead_and_pair(&self) -> (Option<RowAction>, Vec<RowAction>) {
        match self.edit.or(self.open) {
            Some(lead) => (Some(lead), [self.copy, self.show].into_iter().flatten().collect()),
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
        RowAct::Edit => Some(&PEN),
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
    /// The one-item menu of the sheet's Edit button, holding Open, in place
    /// of the entry's whole menu.
    pub(super) split: bool,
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
/// a separator above the item at `separated` when there is one, and each
/// item's box: at `at` when it fits below, else above, always inside the
/// window.
pub(super) fn menu_layout(at: LogicalPoint, items: usize, separated: Option<usize>, size: LogicalSize) -> (LogicalRect, Vec<LogicalRect>) {
    let gap = |index: usize| if separated.is_some_and(|first| index >= first) { SEPARATOR } else { 0.0 };
    let total = MENU_PADDING * 2.0 + MENU_ITEM * items as f32 + gap(items);
    let left = at.x.clamp(MENU_MARGIN, (size.width - MENU_MARGIN - MENU_WIDTH).max(MENU_MARGIN)).round();
    let top = if at.y + total <= size.height - MENU_MARGIN { at.y } else { (at.y - total).max(MENU_MARGIN) }.round();
    let plate = LogicalRect { left, top, right: left + MENU_WIDTH, bottom: top + total };
    let boxes = (0..items)
        .map(|index| {
            let item_top = top + MENU_PADDING + MENU_ITEM * index as f32 + gap(index);
            LogicalRect { top: item_top, bottom: item_top + MENU_ITEM, ..plate }
        })
        .collect();
    (plate, boxes)
}

/// The separator's hairline above `first`, the box of the first item under
/// it.
pub(super) fn separator_line(first: LogicalRect) -> LogicalRect {
    let line = first.top - SEPARATOR_ROOM - 1.0;
    LogicalRect { left: first.left + SEPARATOR_INSET, top: line, right: first.right - SEPARATOR_INSET, bottom: line + 1.0 }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{Acts, Menu, MenuEntry, menu_entries, menu_layout, separator_line};
    use crate::render::{LogicalPoint, LogicalSize};
    use crate::ui::module_history::sample_tests::{colour, measure, recording, shot, text, TODAY};
    use crate::ui::status::{RowAct, RowAction};

    fn acts(item: &crate::ui::WindowItem) -> Vec<RowAct> {
        Acts::of(&item.row).items().iter().map(|action| action.act).collect()
    }

    #[test]
    fn a_screenshot_offers_edit_open_show_in_folder_and_copy_a_recording_opens_then_edits_and_copies_its_file() {
        assert_eq!(acts(&shot(1, r"C:\a.png", TODAY, 1)), [RowAct::Edit, RowAct::Open, RowAct::ShowInFolder, RowAct::CopyImage]);
        assert_eq!(
            acts(&recording(2, r"C:\a.mp4", TODAY, 1)),
            [RowAct::Open, RowAct::Edit, RowAct::ShowInFolder, RowAct::CopyFile],
            "Open still leads; Edit comes after it"
        );
    }

    #[test]
    fn a_clipboard_only_image_has_no_open_or_show_in_folder_and_text_has_no_menu() {
        let mut clipboard = shot(1, r"C:\a.png", TODAY, 1);
        clipboard.row.actions = vec![RowAction { act: RowAct::CopyImage, enabled: true }];
        clipboard.row.primary = clipboard.row.actions.first().copied();
        clipboard.row.open = None;
        assert_eq!(acts(&clipboard), [RowAct::CopyImage]);
        assert!(acts(&text(3, TODAY)).is_empty());
        assert_eq!(acts(&measure(4, "142 x 68", TODAY)), [RowAct::Copy]);
        assert_eq!(acts(&colour(5, "#F28C28", (242, 140, 40), TODAY, true)), [RowAct::Copy], "Star is an icon, not a menu item");
    }

    #[test]
    fn a_colours_menu_is_its_copy_and_remove_with_no_open_show_in_folder_or_delete_and_a_star_only_copies() {
        let mut picked = colour(5, "#F28C28", (242, 140, 40), TODAY, true);
        let (entries, separated) = menu_entries(&picked);
        assert_eq!(entries.len(), 2, "Copy, then Remove");
        assert!(matches!(entries[0], MenuEntry::Act(action) if action.act == RowAct::Copy));
        assert_eq!((entries[1], separated), (MenuEntry::Remove, Some(1)));
        assert!(!entries.contains(&MenuEntry::Delete) && !entries.iter().any(|entry| matches!(entry, MenuEntry::Act(action) if matches!(action.act, RowAct::Open | RowAct::ShowInFolder))));
        picked.kind = crate::ui::HistoryKind::Favourite;
        let (star, separated) = menu_entries(&picked);
        assert!(!star.contains(&MenuEntry::Remove) && separated.is_none(), "a star is no entry of the history to remove");
        assert_eq!(star.len(), 1);
    }

    #[test]
    fn the_sheet_leads_a_still_with_edit_a_recording_with_open_and_without_a_file_with_copy() {
        let acts_of = |item: &crate::ui::WindowItem| Acts::of(&item.row).lead_and_pair();
        let (lead, pair) = acts_of(&shot(1, r"C:\a.png", TODAY, 1));
        assert_eq!(lead.map(|action| action.act), Some(RowAct::Edit), "Open moved to the menu");
        assert_eq!(pair.iter().map(|action| action.act).collect::<Vec<_>>(), [RowAct::CopyImage, RowAct::ShowInFolder]);
        let (lead, pair) = acts_of(&recording(2, r"C:\a.mp4", TODAY, 1));
        assert_eq!(lead.map(|action| action.act), Some(RowAct::Open), "recordings keep Open");
        assert_eq!(pair.iter().map(|action| action.act).collect::<Vec<_>>(), [RowAct::CopyFile, RowAct::ShowInFolder]);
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
        gone.row.open = gone.row.open.map(|open| RowAction { enabled: false, ..open });
        let items = Acts::of(&gone.row).items();
        assert_eq!(items.len(), 4);
        assert!(items.iter().all(|action| !action.enabled));
    }

    #[test]
    fn the_keys_step_over_dimmed_items_round_the_ends_and_a_step_going_nowhere_says_so() {
        let mut menu = Menu { key: 1, at: LogicalPoint { x: 0.0, y: 0.0 }, selected: None, split: false };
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
        let (plate, boxes) = menu_layout(LogicalPoint { x: 100.0, y: 100.0 }, 3, None, window);
        assert_eq!((plate.left, plate.top, plate.width(), plate.height()), (100.0, 100.0, 232.0, 104.0));
        assert_eq!((boxes[0].top, boxes[2].bottom), (104.0, 200.0));
        let (low, _) = menu_layout(LogicalPoint { x: 100.0, y: 400.0 }, 3, None, window);
        assert_eq!(low.bottom, 400.0, "above the pointer when it does not fit below");
        let (edge, _) = menu_layout(LogicalPoint { x: 630.0, y: 10.0 }, 1, None, window);
        assert_eq!((edge.right, edge.top), (632.0, 10.0), "8 from the right edge");
        let (corner, _) = menu_layout(LogicalPoint { x: 5.0, y: 5.0 }, 3, None, LogicalSize { width: 200.0, height: 60.0 });
        assert!(corner.left >= 8.0 && corner.top >= 8.0, "a window too small still keeps the margin: {corner:?}");
    }

    #[test]
    fn remove_follows_a_separator_and_delete_file_comes_only_for_a_file_that_may_go() {
        let mut saved = shot(1, r"C:\a.png", TODAY, 1);
        let (entries, separated) = menu_entries(&saved);
        assert_eq!(entries[4..], [MenuEntry::Remove]);
        assert_eq!(separated, Some(4), "under Edit, Open, Show in folder and Copy");
        saved.deletable = true;
        assert_eq!(menu_entries(&saved).0[4..], [MenuEntry::Remove, MenuEntry::Delete]);
        assert_eq!(menu_entries(&text(3, TODAY)), (vec![MenuEntry::Remove], None), "text: Remove alone, no separator");
        let (plate, boxes) = menu_layout(LogicalPoint { x: 100.0, y: 100.0 }, 5, Some(3), LogicalSize { width: 880.0, height: 600.0 });
        assert_eq!(boxes[3].top - boxes[2].bottom, 9.0, "the separator's room");
        let line = separator_line(boxes[3]);
        assert_eq!((line.top - boxes[2].bottom, boxes[3].top - line.bottom, line.left - plate.left), (4.0, 4.0, 6.0));
        assert_eq!(plate.bottom, boxes[4].bottom + 4.0);
    }
}
