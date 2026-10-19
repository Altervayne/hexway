//! The menu a right click on a text field opens: Undo, Cut, Copy, Paste,
//! Delete and Select all, each offered only when it would do something
//! (Paste always, since the clipboard is read only when it is chosen), and
//! each doing what its key does.

// -- Crate Imports --
use super::text_edit::TextEdit;
use super::text_keys::TextCommand;
use crate::locale::TextKey;

/// One row of a field's menu.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::ui) enum TextMenuRow {
    Undo,
    Cut,
    Copy,
    Paste,
    Delete,
    SelectAll,
}

impl TextMenuRow {
    /// Every row, in the menu's order.
    pub(in crate::ui) const ALL: [TextMenuRow; 6] = [
        TextMenuRow::Undo,
        TextMenuRow::Cut,
        TextMenuRow::Copy,
        TextMenuRow::Paste,
        TextMenuRow::Delete,
        TextMenuRow::SelectAll,
    ];

    pub(in crate::ui) fn label(self) -> TextKey {
        match self {
            TextMenuRow::Undo => TextKey::new("text_menu.undo"),
            TextMenuRow::Cut => TextKey::new("text_menu.cut"),
            TextMenuRow::Copy => TextKey::new("text_menu.copy"),
            TextMenuRow::Paste => TextKey::new("text_menu.paste"),
            TextMenuRow::Delete => TextKey::new("text_menu.delete"),
            TextMenuRow::SelectAll => TextKey::new("text_menu.select_all"),
        }
    }

    /// The keys that do the same, as the row's end shows them.
    pub(in crate::ui) fn chord(self) -> TextKey {
        match self {
            TextMenuRow::Undo => TextKey::new("text_menu.chord_undo"),
            TextMenuRow::Cut => TextKey::new("text_menu.chord_cut"),
            TextMenuRow::Copy => TextKey::new("text_menu.chord_copy"),
            TextMenuRow::Paste => TextKey::new("text_menu.chord_paste"),
            TextMenuRow::Delete => TextKey::new("text_menu.chord_delete"),
            TextMenuRow::SelectAll => TextKey::new("text_menu.chord_select_all"),
        }
    }

    /// Whether the row does something to `edit`.
    pub(in crate::ui) fn enabled(self, edit: &TextEdit) -> bool {
        match self {
            TextMenuRow::Undo => edit.can_undo(),
            TextMenuRow::Cut | TextMenuRow::Copy | TextMenuRow::Delete => edit.selection().is_some(),
            TextMenuRow::Paste => true,
            TextMenuRow::SelectAll => !edit.is_empty() && !edit.selects_all(),
        }
    }

    /// What choosing the row does: the same as its key.
    pub(in crate::ui) fn command(self) -> TextCommand {
        match self {
            TextMenuRow::Undo => TextCommand::Undo,
            TextMenuRow::Cut => TextCommand::Cut,
            TextMenuRow::Copy => TextCommand::Copy,
            TextMenuRow::Paste => TextCommand::Paste,
            TextMenuRow::Delete => TextCommand::EraseAfter { word: false },
            TextMenuRow::SelectAll => TextCommand::SelectAll,
        }
    }
}

/// The rows a field's menu shows, each with whether it is offered.
pub(in crate::ui) fn text_menu_rows(edit: &TextEdit) -> Vec<(TextMenuRow, bool)> {
    TextMenuRow::ALL
        .iter()
        .map(|row| (*row, row.enabled(edit)))
        .collect()
}
