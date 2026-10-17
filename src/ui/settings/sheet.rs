//! The info sheets in the window: which sheet a row's or a group heading's
//! info button opens, the words a sheet adds to what search finds its rows
//! by, and opening and closing one. One sheet is open at a time; a page
//! change closes it, and Esc closes it before it clears a search, the focus
//! staying on its button.

// Submodules.
mod sheet_draw;
mod sheet_layout;
#[cfg(test)]
mod sheet_tests;

// -- Crate Imports --
use super::SettingsView;
use super::copy::{self, KeyPart, Sheet, SheetLine};
use super::layout::Block;
use super::outcome::SettingsOutcome;
use super::rows::{RowId, RowSpec, spec_of};
use crate::locale::{Catalog, TextKey};
pub(in crate::ui) use sheet_draw::{INFO_GAP, info_cell};
pub(in crate::ui) use sheet_layout::{SHEET_GAP, SheetLayout, lay_out_sheet};
#[cfg(test)]
pub(in crate::ui) use sheet_layout::{SHEET_INSET, SHEET_PADDING};

/// Whose info button a sheet hangs from: a row, or a group's heading.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::ui) enum SheetOwner {
    Row(RowId),
    Group(TextKey),
}

/// The sheet `owner`'s button opens.
pub(in crate::ui) fn sheet_of(owner: SheetOwner) -> Option<&'static Sheet> {
    match owner {
        SheetOwner::Row(id) => spec_of(id).and_then(|spec| spec.detail),
        SheetOwner::Group(group) => copy::group_sheet(group),
    }
}

/// The button the group headed `group` shows, when its group has a sheet.
pub(in crate::ui) fn group_owner(group: TextKey) -> Option<SheetOwner> {
    copy::group_sheet(group).map(|_| SheetOwner::Group(group))
}

/// A keycap's words in `catalog`.
pub(in crate::ui) fn cap_text<'a>(part: &KeyPart, catalog: &'a Catalog) -> &'a str {
    match part {
        KeyPart::Name(key) => catalog.text(*key),
        KeyPart::Cap(cap) => cap,
    }
}

/// Every word `sheet` says in `catalog`, its keycaps joined as a chord is
/// written ("Win+T").
pub(in crate::ui) fn sheet_words(sheet: &Sheet, catalog: &Catalog) -> String {
    let mut words = vec![catalog.text(sheet.title).to_owned()];
    for line in sheet.lines {
        match line {
            SheetLine::Keys(parts, meaning) => {
                let caps: Vec<&str> = parts.iter().map(|part| cap_text(part, catalog)).collect();
                words.push(caps.join("+"));
                words.push(catalog.text(*meaning).to_owned());
            }
            SheetLine::Text(text) => words.push(catalog.text(*text).to_owned()),
        }
    }
    words.join(" ")
}

/// The words of the sheets `spec`'s row opens or sits under: its own, and its
/// group's.
pub(in crate::ui) fn row_sheet_words(spec: &RowSpec, catalog: &Catalog) -> String {
    [spec.detail, copy::group_sheet(spec.group)]
        .into_iter()
        .flatten()
        .map(|sheet| sheet_words(sheet, catalog))
        .collect::<Vec<_>>()
        .join(" ")
}

impl SettingsView {
    /// The sheet open, while the content drawn holds it.
    pub(in crate::ui) fn shown_sheet(&self) -> Option<SheetOwner> {
        let drawn = self.layout.blocks.iter().any(|block| matches!(block, Block::Sheet(_)));
        self.sheet.filter(|_| drawn)
    }

    /// The scroll as it would be with the open sheet closed: a step keeps
    /// it, and going back shows the page with no sheet open.
    pub(in crate::ui) fn scroll_without_sheet(&self) -> f32 {
        let span = self.layout.blocks.iter().find_map(|block| match block {
            Block::Sheet(sheet) => {
                let above = if matches!(sheet.owner, SheetOwner::Group(_)) { SHEET_GAP } else { 0.0 };
                Some((sheet.bounds.top - above, sheet.bounds.bottom + SHEET_GAP))
            }
            _ => None,
        });
        match span {
            Some((top, bottom)) if self.scroll > top => (self.scroll - (self.scroll - top).min(bottom - top)).max(0.0),
            _ => self.scroll,
        }
    }

    /// Open the sheet `owner`'s button opens, or close it when it is open.
    pub(in crate::ui) fn toggle_sheet(&mut self, owner: SheetOwner) -> SettingsOutcome {
        self.sheet = if self.sheet == Some(owner) { None } else { Some(owner) };
        SettingsOutcome::redraw(true)
    }
}
