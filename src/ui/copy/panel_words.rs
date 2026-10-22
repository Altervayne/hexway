//! What tab panels' edits say, worded: a tab's name when it has none of its
//! own ("Tab 2", by its place), each step's name in Start's history, and the
//! sentences the footer says when a tab or a panel is taken apart.

// -- Crate Imports --
use super::start_words::item_name;
use crate::config::{EditLabel, EditSaid};
use crate::locale::{Catalog, PluralKey, TemplateKey, TextKey};

const UNNAMED_TAB: TemplateKey<1> = TemplateKey::new("name.unnamed_tab", ["number"]);
const ADD_PANEL: TextKey = TextKey::new("start.edit.add_panel");
const REMOVE_PANEL: TextKey = TextKey::new("start.edit.remove_panel");
const ADD_TAB: TextKey = TextKey::new("start.edit.add_tab");
const RENAME_TAB: TemplateKey<1> = TemplateKey::new("start.edit.rename_tab", ["name"]);
const MOVE_TAB: TemplateKey<1> = TemplateKey::new("start.edit.move_tab", ["name"]);
const REMOVE_TAB: TemplateKey<1> = TemplateKey::new("start.edit.remove_tab", ["name"]);
const REMOVED_TAB: PluralKey<2> = PluralKey::new("start.said.removed_tab", ["name", "page"]);
const REMOVED_PANEL: PluralKey<1> = PluralKey::new("start.said.removed_panel", ["page"]);
const REMOVED_PANEL_PAGES: PluralKey<1> = PluralKey::new("start.said.removed_panel_pages", ["pages"]);

/// The name of a tab with none of its own, by its place from 1.
pub fn tab_name(number: usize, catalog: &Catalog) -> String {
    catalog.fill(UNNAMED_TAB, [&number.to_string()])
}

/// A tab panel's step in Start's history.
pub(super) fn panel_label(label: &EditLabel, catalog: &Catalog) -> String {
    match label {
        EditLabel::AddPanel => catalog.text(ADD_PANEL).to_owned(),
        EditLabel::RemovePanel => catalog.text(REMOVE_PANEL).to_owned(),
        EditLabel::AddTab => catalog.text(ADD_TAB).to_owned(),
        EditLabel::RenameTab(name) => catalog.fill(RENAME_TAB, [&item_name(name, catalog)]),
        EditLabel::MoveTab(name) => catalog.fill(MOVE_TAB, [&item_name(name, catalog)]),
        EditLabel::RemoveTab(name) => catalog.fill(REMOVE_TAB, [&item_name(name, catalog)]),
        _ => String::new(),
    }
}

/// What the footer says when a tab or a panel is taken apart.
pub(super) fn panel_sentence(said: &EditSaid, catalog: &Catalog) -> String {
    match said {
        EditSaid::RemovedTab { name, count, page } => {
            catalog.count(REMOVED_TAB, *count, [&item_name(name, catalog), &page.to_string()])
        }
        EditSaid::RemovedPanel { count, pages } if pages.len() > 1 => {
            let pages: Vec<String> = pages.iter().map(usize::to_string).collect();
            catalog.count(REMOVED_PANEL_PAGES, *count, [&super::list_text(&pages, catalog)])
        }
        EditSaid::RemovedPanel { count, pages } => {
            let page = pages.first().map_or(1, |page| *page);
            catalog.count(REMOVED_PANEL, *count, [&page.to_string()])
        }
        _ => String::new(),
    }
}
