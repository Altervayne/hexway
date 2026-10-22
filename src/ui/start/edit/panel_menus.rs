//! A tab panel's menus: a tab's (New tab, Rename tab, Move left and right,
//! then Remove tab, or Remove tab panel when it is the last), the panel's
//! own (New tab, Full width, Remove tab panel), and "More tabs"'s list of
//! every tab, the shown one checked. A tab or a panel goes at once: its
//! items go back on the page, and Undo puts it back. An item in a tab has
//! the menu it has on the page, every row of it, "Icon and image" included.

// -- Crate Imports --
use super::super::drag::Spot;
use super::super::start_menu_copy::{
    FULL_WIDTH, MOVE_LEFT, MOVE_RIGHT, NEW_TAB, REMOVE_TAB, REMOVE_TAB_PANEL, RENAME_TAB,
};
use super::super::{Start, Target};
use super::NameSubject;
use super::menus::{MenuAction, MenuRow};
use crate::config::{GRID_COLUMNS, ItemAddress, LayoutEdit, StartItem};
use crate::ui::glyphs::glyph_edit;

impl Start {
    /// The menu of the item at `spot`: a tile's, a group's, a label's or a
    /// panel's.
    pub(super) fn item_rows(&self, spot: Spot) -> Vec<MenuRow> {
        match self.spot_item(spot) {
            Some(StartItem::Label(_)) if self.arrange.editing => self.label_rows(spot),
            Some(StartItem::Label(_)) => self.label_use_rows(spot),
            Some(StartItem::Panel(_)) if spot.inner.is_none() => self.panel_rows(spot.index),
            Some(_) => self.tile_rows(spot),
            None => Vec::new(),
        }
    }

    /// The menu of tab `tab` of the panel at `index`.
    pub(super) fn tab_rows(&self, index: usize, tab: usize) -> Vec<MenuRow> {
        let (Some(panel), Some(address)) = (self.panel_at(index), self.tab_address(index, tab)) else {
            return Vec::new();
        };
        let count = panel.tabs.len();
        let moved = |to: usize| MenuAction::Edit(LayoutEdit::MoveTab { tab: address.clone(), to });
        let mut rows = self.new_tab_rows(index);
        rows.push(MenuRow::new(
            self.text(RENAME_TAB),
            Some(&glyph_edit::PENCIL),
            MenuAction::Rename(NameSubject::Tab(address.clone())),
        ));
        let left = MenuRow::new(self.text(MOVE_LEFT), Some(&glyph_edit::CHEVRON_LEFT), moved(tab.saturating_sub(1)));
        rows.push(MenuRow { action: (tab > 0).then(|| moved(tab - 1)), ..left }.separated());
        let right = MenuRow::new(self.text(MOVE_RIGHT), Some(&glyph_edit::CHEVRON_RIGHT), moved(tab + 1));
        rows.push(MenuRow { action: (tab + 1 < count).then(|| moved(tab + 1)), ..right });
        rows.push(match count {
            1 => self.remove_panel_row(address.panel.clone()),
            _ => MenuRow::new(
                self.text(REMOVE_TAB),
                Some(&glyph_edit::CLOSE),
                MenuAction::Edit(LayoutEdit::RemoveTab { tab: address }),
            ),
        }
        .separated());
        rows.push(self.edit_mode_row().separated());
        rows
    }

    /// The menu of the panel at `index` itself.
    pub(super) fn panel_rows(&self, index: usize) -> Vec<MenuRow> {
        let (Some(panel), Some(address)) = (self.panel_at(index), self.address_of(index, None)) else {
            return Vec::new();
        };
        let full = panel.size.columns == GRID_COLUMNS;
        let mut rows = self.new_tab_rows(index);
        let wide = LayoutEdit::FullWidth { item: address.clone() };
        rows.push(MenuRow::choice(self.text(FULL_WIDTH), MenuAction::Edit(wide), full).separated());
        rows.push(self.remove_panel_row(address));
        rows.push(self.edit_mode_row().separated());
        rows
    }

    /// "More tabs"'s list: every tab of the panel at `index`, the shown one
    /// checked; a row shows its tab.
    pub(super) fn more_tab_rows(&self, index: usize) -> Vec<MenuRow> {
        let Some(panel) = self.panel_at(index) else {
            return Vec::new();
        };
        let shown = self.shown_tab_of(panel);
        panel
            .tabs
            .iter()
            .enumerate()
            .map(|(tab, held)| {
                let action = MenuAction::Activate(Target::Pill(index, tab));
                MenuRow::choice(&self.tab_label(held, tab), action, tab == shown)
            })
            .collect()
    }

    /// "New tab", for the panel at `index`.
    fn new_tab_rows(&self, index: usize) -> Vec<MenuRow> {
        self.address_of(index, None)
            .map(|panel| MenuRow::new(self.text(NEW_TAB), Some(&glyph_edit::PLUS), MenuAction::Edit(LayoutEdit::AddTab { panel })))
            .into_iter()
            .collect()
    }

    fn remove_panel_row(&self, panel: ItemAddress) -> MenuRow {
        MenuRow::new(
            self.text(REMOVE_TAB_PANEL),
            Some(&glyph_edit::CLOSE),
            MenuAction::Edit(LayoutEdit::Remove { item: panel }),
        )
    }
}
