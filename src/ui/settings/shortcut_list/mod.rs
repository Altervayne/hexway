//! The Keyboard page's list of every shortcut: one line for each the
//! application hands over (a chord a setting holds, a fixed key of a tool or
//! a window), in groups by who owns it. A shortcut a person can change is
//! drawn as the settings' own row, with its chord well and capture; a fixed
//! key shows its keycaps. The list narrows by the filter, by words, by a
//! chord typed, and by a chord pressed (Find by keys, which only reads).

// Submodules.
mod draw;
mod entry;
mod input;
mod keys;
mod layout;
mod line;
mod pointer_words;
mod row_marks;
#[cfg(test)]
pub(in crate::ui) mod sample_tests;
mod search;
mod state;
mod status;
#[cfg(test)]
mod converter_group_tests;
#[cfg(test)]
mod digit_tests;
#[cfg(test)]
mod find_tests;
#[cfg(test)]
mod key_tests;
#[cfg(test)]
mod layout_tests;
#[cfg(test)]
mod list_tests;

// -- Crate Imports --
use super::model::SettingsModel;
use super::outcome::HotkeyTarget;
use super::rows::RowId;
use crate::config::HotkeySetting;

pub(in crate::ui) use entry::row_words;
pub(in crate::ui) use input::follow_typing;
pub(in crate::ui) use layout::{ListBlock, lay_out_list};
pub use line::{Holder, LineSource, LineState, ListGroup, ShortcutLine, WinKey};
pub(in crate::ui) use row_marks::keys_control_size;
pub use state::ShortcutsModel;
pub(in crate::ui) use state::{Filter, Find};
pub(in crate::ui) use status::{RowStatus, missing_module, row_status, wrap_status};

/// The chord setting the list's own row `id` holds; `None` for any other row.
pub(in crate::ui) fn hotkey_of(model: &SettingsModel, id: RowId) -> Option<HotkeySetting> {
    let RowId::Shortcut(index) = id else {
        return None;
    };
    model.shortcuts.lines.get(index)?.hotkey()
}

/// The hotkey the list's own row `id` records; `None` for any other row.
pub(in crate::ui) fn hotkey_target(model: &SettingsModel, id: RowId) -> Option<HotkeyTarget> {
    let RowId::Shortcut(index) = id else {
        return None;
    };
    model.shortcuts.lines.get(index)?.target().cloned()
}

/// The filter chosen, when `id` is the filter's row.
pub(in crate::ui) fn chosen_filter(model: &SettingsModel, id: RowId) -> Option<usize> {
    (id == RowId::ShortcutFilter)
        .then(|| Filter::ALL.iter().position(|filter| *filter == model.shortcuts.view.filter))
        .flatten()
}
