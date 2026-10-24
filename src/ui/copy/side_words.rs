//! What the side panel's edits say, worded: each step's name in Start's
//! history (an item moved, an icon row or a divider added, an action shown as
//! an icon and back, the panel put on the other side) and the sentence an
//! icon row taken off says.

// -- Crate Imports --
use super::start_words::item_name;
use crate::config::{EditLabel, EditSaid};
use crate::locale::{Catalog, PluralKey, TemplateKey, TextKey};

const MOVE_IN_SIDE: TemplateKey<1> = TemplateKey::new("start.edit.move_in_side", ["name"]);
const ADD_ICON_ROW: TextKey = TextKey::new("start.edit.add_icon_row");
const ADD_SIDE_DIVIDER: TextKey = TextKey::new("start.edit.add_side_divider");
const REMOVE_ICON_ROW: TextKey = TextKey::new("start.edit.remove_icon_row");
const SHOW_AS_ICON: TemplateKey<1> = TemplateKey::new("start.edit.show_as_icon", ["name"]);
const SHOW_WITH_NAME: TemplateKey<1> = TemplateKey::new("start.edit.show_with_name", ["name"]);
const PANEL_SIDE: TextKey = TextKey::new("start.edit.panel_side");
const REMOVED_ICON_ROW: PluralKey<0> = PluralKey::new("start.said.removed_icon_row", []);

/// A side panel step in Start's history.
pub(super) fn side_label(label: &EditLabel, catalog: &Catalog) -> String {
    match label {
        EditLabel::MoveInSide(name) => catalog.fill(MOVE_IN_SIDE, [&item_name(name, catalog)]),
        EditLabel::AddIconRow => catalog.text(ADD_ICON_ROW).to_owned(),
        EditLabel::AddSideDivider => catalog.text(ADD_SIDE_DIVIDER).to_owned(),
        EditLabel::RemoveIconRow => catalog.text(REMOVE_ICON_ROW).to_owned(),
        EditLabel::ShowAsIcon(name) => catalog.fill(SHOW_AS_ICON, [&item_name(name, catalog)]),
        EditLabel::ShowWithName(name) => catalog.fill(SHOW_WITH_NAME, [&item_name(name, catalog)]),
        EditLabel::PanelSide => catalog.text(PANEL_SIDE).to_owned(),
        _ => String::new(),
    }
}

/// What the footer says when an icon row is taken off.
pub(super) fn side_sentence(said: &EditSaid, catalog: &Catalog) -> String {
    match said {
        EditSaid::RemovedIconRow(count) => catalog.count(REMOVED_ICON_ROW, *count, []),
        _ => String::new(),
    }
}
