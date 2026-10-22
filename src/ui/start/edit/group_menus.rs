//! The menus of the items that take any footprint: a group's and a label's
//! size rows (the presets a group can take, Full width, and above them, when
//! none matches, the size it has as one checked row that does nothing, so
//! the menu always says the current size), a label's menu in edit mode (its
//! text, its alignment, its size, Remove label) and out of it (Edit text and
//! Edit Start), and the rows that make a new group, label or tab panel.

// -- Crate Imports --
use super::super::start_copy::{LABEL_DEFAULT, SIZE_READOUT};
use super::super::start_menu_copy::{
    ALIGN_LEFT, ALIGN_RIGHT, CENTRE, EDIT_TEXT, FULL_WIDTH, NEW_GROUP, NEW_LABEL, NEW_TAB_PANEL, REMOVE_LABEL,
    SIZE_LARGE, SIZE_MEDIUM, SIZE_SMALL, SIZE_WIDE,
};
use super::super::Start;
use super::super::drag::Spot;
use super::NameSubject;
use super::menus::{MenuAction, MenuRow};
use crate::config::{Anchor, Footprint, ItemAddress, LabelAlign, LayoutEdit, StartItem, TileSize};
use crate::locale::TextKey;
use crate::ui::glyphs::glyph_edit;

/// The sizes a group's menu offers, by name.
const GROUP_PRESETS: [(TileSize, TextKey); 4] = [
    (TileSize::Small, SIZE_SMALL),
    (TileSize::Medium, SIZE_MEDIUM),
    (TileSize::Wide, SIZE_WIDE),
    (TileSize::Large, SIZE_LARGE),
];

/// The preset a group steps to from `footprint`: the smallest whose area is
/// larger, or the largest whose area is smaller; `None` past the last.
pub(super) fn preset_step(footprint: Footprint, bigger: bool) -> Option<Footprint> {
    let area = |size: Footprint| size.columns * size.rows;
    let presets = GROUP_PRESETS.iter().map(|(size, _)| size.footprint());
    match bigger {
        true => presets.filter(|size| area(*size) > area(footprint)).min_by_key(|size| area(*size)),
        false => presets.filter(|size| area(*size) < area(footprint)).max_by_key(|size| area(*size)),
    }
}

impl Start {
    /// The size rows of a group (with its presets) or a label (with none):
    /// its own size first when no row names it, then the presets, then Full
    /// width, the width of the grid the item at `spot` sits on, the page's or
    /// its tab's. A row naming the current size is checked and does nothing.
    pub(super) fn freeform_size_rows(
        &self,
        footprint: Footprint,
        (address, spot): (&ItemAddress, Spot),
        presets: bool,
    ) -> Vec<MenuRow> {
        let full = footprint.columns == self.spot_grid(spot).columns;
        let preset_rows: Vec<MenuRow> = GROUP_PRESETS
            .iter()
            .filter(|_| presets)
            .map(|(size, label)| {
                let edit = LayoutEdit::Resize {
                    item: address.clone(),
                    size: size.footprint(),
                };
                MenuRow::choice(self.text(*label), MenuAction::Edit(edit), footprint == size.footprint())
            })
            .collect();
        let matched = preset_rows.iter().any(|row| row.checked);
        let mut rows = Vec::new();
        if !matched && !full {
            let words = self.catalog.fill(SIZE_READOUT, [&footprint.columns.to_string(), &footprint.rows.to_string()]);
            rows.push(MenuRow::choice(&words, MenuAction::EnterEdit, true));
        }
        rows.extend(preset_rows);
        let edit = LayoutEdit::FullWidth { item: address.clone() };
        rows.push(MenuRow::choice(self.text(FULL_WIDTH), MenuAction::Edit(edit), full));
        if let Some(first) = rows.first_mut() {
            first.separated = true;
        }
        rows
    }

    /// The menu of the label at `spot` in edit mode.
    pub(super) fn label_rows(&self, spot: Spot) -> Vec<MenuRow> {
        let (Some(StartItem::Label(label)), Some(address)) = (self.spot_item(spot), self.spot_address(spot)) else {
            return Vec::new();
        };
        let mut rows = vec![MenuRow::new(
            self.text(EDIT_TEXT),
            Some(&glyph_edit::PENCIL),
            MenuAction::Rename(NameSubject::Item(address.clone())),
        )];
        for (position, (align, words)) in [
            (LabelAlign::Left, ALIGN_LEFT),
            (LabelAlign::Center, CENTRE),
            (LabelAlign::Right, ALIGN_RIGHT),
        ]
        .into_iter()
        .enumerate()
        {
            let edit = LayoutEdit::AlignLabel {
                item: address.clone(),
                align,
            };
            let row = MenuRow::choice(self.text(words), MenuAction::Edit(edit), label.align == align);
            rows.push(if position == 0 { row.separated() } else { row });
        }
        rows.extend(self.freeform_size_rows(label.size, (&address, spot), false));
        let remove = LayoutEdit::Remove { item: address };
        rows.push(MenuRow::new(self.text(REMOVE_LABEL), Some(&glyph_edit::CLOSE), MenuAction::Edit(remove)).separated());
        rows.push(self.edit_mode_row().separated());
        rows
    }

    /// The menu of the label at `spot` out of edit mode: its text can be
    /// fixed in place.
    pub(super) fn label_use_rows(&self, spot: Spot) -> Vec<MenuRow> {
        let Some(address) = self.spot_address(spot) else {
            return Vec::new();
        };
        vec![
            MenuRow::new(
                self.text(EDIT_TEXT),
                Some(&glyph_edit::PENCIL),
                MenuAction::Rename(NameSubject::Item(address)),
            ),
            self.edit_mode_row().separated(),
        ]
    }

    /// "New group", "New label" and "New tab panel", landing on `page`, at
    /// the free place nearest `cell` when one is given.
    pub(in crate::ui::start) fn make_rows(&self, page: usize, cell: Option<Anchor>) -> Vec<MenuRow> {
        let text = self.text(LABEL_DEFAULT).to_owned();
        vec![
            MenuRow::new(
                self.text(NEW_GROUP),
                Some(&glyph_edit::GROUP),
                MenuAction::Edit(LayoutEdit::AddGroup { page, cell }),
            )
            .separated(),
            MenuRow::new(
                self.text(NEW_LABEL),
                Some(&glyph_edit::SECTION),
                MenuAction::Edit(LayoutEdit::AddLabel { page, cell, text }),
            ),
            MenuRow::new(
                self.text(NEW_TAB_PANEL),
                Some(&glyph_edit::TABS),
                MenuAction::Edit(LayoutEdit::AddPanel { page, cell }),
            ),
        ]
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::preset_step;
    use crate::config::Footprint;

    #[test]
    fn a_group_steps_by_area_to_the_next_preset_and_never_bigger_into_smaller() {
        let step = |columns, rows, bigger| preset_step(Footprint::new(columns, rows), bigger);
        assert_eq!(step(12, 8, true), None, "nothing is larger than the whole grid");
        assert_eq!(step(12, 8, false), Some(Footprint::new(4, 4)));
        assert_eq!(step(12, 2, true), None, "24 cells: no preset is larger");
        assert_eq!(step(12, 2, false), Some(Footprint::new(4, 4)));
        assert_eq!(step(6, 4, true), None);
        assert_eq!(step(6, 4, false), Some(Footprint::new(4, 4)));
        assert_eq!(step(3, 1, true), Some(Footprint::new(2, 2)), "3 cells: Medium has 4");
        assert_eq!(step(3, 1, false), Some(Footprint::new(1, 1)));
        assert_eq!(step(2, 2, true), Some(Footprint::new(4, 2)));
        assert_eq!(step(1, 1, false), None);
    }
}
