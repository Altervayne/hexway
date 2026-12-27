//! The list's entries: each line of the model with the row that draws it,
//! the keys it answers, its words (for the search) and where it sits. A line
//! whose shortcut already has a row of its own (Start's, a hive's, the
//! screen tools') is drawn as that row; the others are rows of this list,
//! numbered by their place in the model's lines.

// -- Crate Imports --
use super::keys::{Chord, chord_search_words};
use super::pointer_words::{pointer_label, pointer_of, pointer_search_words};
use super::line::{LineSource, ListGroup, ShortcutLine, WinKey};
use crate::locale::{Catalog, folded_text};
use crate::shortcuts::{Binding, Scope, key_by_id};
use crate::ui::settings::copy::{self, GROUP_HEADINGS, TABLE_WORDS};
use crate::ui::settings::model::SettingsModel;
use crate::ui::settings::outcome::HotkeyTarget;
use crate::ui::settings::page_words::{row_help, row_label};
use crate::ui::settings::rows::{Control, RowId, RowSpec, row, spec_of};

/// One line of the list and what is known of it.
#[derive(Clone, Debug)]
pub(super) struct Entry {
    pub(super) index: usize,
    pub(super) group: ListGroup,
    /// The keys it answers, one chord per alternative.
    pub(super) chords: Vec<Chord>,
    /// A person can change its keys.
    pub(super) changeable: bool,
    /// A fixed key heard only while a window or tool is open.
    pub(super) open: bool,
    pub(super) attention: bool,
    /// Everything search finds it by, folded.
    pub(super) words: String,
}

/// The row that draws line `index`.
pub(in crate::ui) fn row_id_of(model: &SettingsModel, index: usize) -> RowId {
    let own = RowId::Shortcut(index);
    let Some(line) = model.shortcuts.lines.get(index) else {
        return own;
    };
    match line.target() {
        Some(HotkeyTarget::Start) => RowId::StartHotkey,
        Some(HotkeyTarget::PutBack) => RowId::PutBackHotkey,
        Some(HotkeyTarget::Quiet) => RowId::QuietHotkey,
        Some(HotkeyTarget::Tray) => RowId::TrayHotkey,
        Some(HotkeyTarget::DockStep) => RowId::StepHotkey,
        Some(HotkeyTarget::History) => RowId::HistoryHotkey,
        Some(HotkeyTarget::QuickRing) => RowId::RingHotkey,
        Some(HotkeyTarget::Measure) => RowId::MeasureHotkey,
        Some(HotkeyTarget::Pick) => RowId::PickHotkey,
        Some(HotkeyTarget::Hive(id)) => {
            model.hive_hotkeys.iter().position(|hive| hive.id == *id).map_or(own, RowId::HiveHotkey)
        }
        Some(HotkeyTarget::Routine(_) | HotkeyTarget::Snap | HotkeyTarget::Clipboard) | None => own,
    }
}

/// The line the row `id` draws, with its place in the lines.
pub(in crate::ui) fn line_of(model: &SettingsModel, id: RowId) -> Option<(usize, &ShortcutLine)> {
    let lines = &model.shortcuts.lines;
    let target = match id {
        RowId::Shortcut(index) => return lines.get(index).map(|line| (index, line)),
        RowId::StartHotkey => HotkeyTarget::Start,
        RowId::PutBackHotkey => HotkeyTarget::PutBack,
        RowId::QuietHotkey => HotkeyTarget::Quiet,
        RowId::TrayHotkey => HotkeyTarget::Tray,
        RowId::StepHotkey => HotkeyTarget::DockStep,
        RowId::HistoryHotkey => HotkeyTarget::History,
        RowId::RingHotkey => HotkeyTarget::QuickRing,
        RowId::MeasureHotkey => HotkeyTarget::Measure,
        RowId::PickHotkey => HotkeyTarget::Pick,
        RowId::SnapHotkey => HotkeyTarget::Snap,
        RowId::Board(super::super::module_rows::BoardRow::Hotkey) => HotkeyTarget::Clipboard,
        RowId::HiveHotkey(index) => HotkeyTarget::Hive(model.hive_hotkeys.get(index)?.id.clone()),
        _ => return None,
    };
    lines.iter().enumerate().find(|(_, line)| line.target() == Some(&target))
}

/// The row spec that draws the line at `index`.
pub(super) fn spec_for(model: &SettingsModel, index: usize) -> RowSpec {
    let id = row_id_of(model, index);
    if let Some(spec) = spec_of(id) {
        return spec;
    }
    // A line with a hotkey is recorded here, Hexsnap's included; the others
    // are listed.
    let editable = model.shortcuts.lines.get(index).and_then(ShortcutLine::target).is_some();
    let control = if editable { Control::Hotkey } else { Control::Keys };
    RowSpec { keywords: copy::SHORTCUT_ROW_KEYWORDS, ..row(id, copy::SHORTCUT_LIST, None, control) }
}

/// The label and help of a line that no row of its own words: a routine's
/// and a fixed key's.
pub(in crate::ui) fn row_words(model: &SettingsModel, id: RowId, catalog: &Catalog) -> Option<(String, String)> {
    let RowId::Shortcut(index) = id else {
        return None;
    };
    let line = model.shortcuts.lines.get(index)?;
    match &line.source {
        LineSource::Table(key) if pointer_label(key).is_some() => {
            let label = pointer_label(key)?;
            Some((catalog.text(label).to_owned(), catalog.text(copy::BUILT_INTO).to_owned()))
        }
        LineSource::Table(key) => {
            let words = TABLE_WORDS.iter().find(|words| words.id == *key)?;
            let help = words.help.unwrap_or(copy::BUILT_INTO);
            Some((catalog.text(words.label).to_owned(), catalog.text(help).to_owned()))
        }
        LineSource::Win(win) => {
            let label = match win {
                WinKey::Tap => copy::WIN_TAP,
                WinKey::Number => copy::WIN_NUMBER,
                WinKey::Tray => copy::WIN_TRAY,
                WinKey::Taskbar => copy::WIN_TASKBAR,
                WinKey::QuickLink => copy::WIN_QUICK_LINK,
                WinKey::ClipboardHistory => copy::BOARD_HOTKEY_LABEL,
            };
            Some((catalog.text(label).to_owned(), catalog.text(copy::WIN_HELP).to_owned()))
        }
        LineSource::Hotkey { target: HotkeyTarget::Snap, .. } => {
            Some((catalog.text(copy::SNAP_HOTKEY_LABEL).to_owned(), catalog.text(copy::SNAP_HOTKEY_HELP).to_owned()))
        }
        LineSource::Hotkey { target: HotkeyTarget::Clipboard, .. } => {
            Some((catalog.text(copy::BOARD_HOTKEY_LABEL).to_owned(), catalog.text(copy::BOARD_HOTKEY_HELP).to_owned()))
        }
        LineSource::Hotkey { target, name, .. } => {
            let help = match target {
                HotkeyTarget::Hive(_) => copy::HIVE_HOTKEY.help.unwrap_or(copy::ROUTINE_HELP),
                _ => copy::ROUTINE_HELP,
            };
            Some((name.clone().unwrap_or_default(), catalog.text(help).to_owned()))
        }
    }
}

/// The group's heading.
pub(in crate::ui) fn heading_of(group: ListGroup) -> crate::locale::TextKey {
    GROUP_HEADINGS[ListGroup::ALL.iter().position(|each| *each == group).unwrap_or(0)]
}

/// Every line of the model as an entry.
pub(super) fn entries(model: &SettingsModel, catalog: &Catalog) -> Vec<Entry> {
    model
        .shortcuts
        .lines
        .iter()
        .enumerate()
        .map(|(index, line)| {
            let id = row_id_of(model, index);
            let chords = chords_of(line);
            let (label, help) = words_of(model, id, catalog);
            let mut key_words: String =
                chords.iter().map(|chord| chord_search_words(chord, catalog)).collect::<Vec<_>>().join(" ");
            if let Some(gesture) = pointer_of(line) {
                key_words = pointer_search_words(gesture, catalog);
            }
            let heading = catalog.text(heading_of(line.group));
            let keywords = spec_of(id).map_or(String::new(), |spec| {
                format!("{} {}", catalog.text(spec.keywords), Catalog::english().text(spec.keywords))
            });
            let unset_start = line.target() == Some(&HotkeyTarget::Start) && chords.is_empty();
            Entry {
                index,
                group: line.group,
                changeable: line.target().is_some() || switch_of(line),
                open: matches!(line.source, LineSource::Table(_)) && line.group != ListGroup::Windows,
                attention: line.state.needs_attention() || unset_start,
                words: folded_text(&format!("{label} {help} {heading} {keywords} {key_words}")),
                chords,
            }
        })
        .collect()
}

/// The keys the line answers now.
pub(super) fn chords_of(line: &ShortcutLine) -> Vec<Chord> {
    match &line.source {
        LineSource::Hotkey { hotkey, .. } => match hotkey {
            crate::config::HotkeySetting::Chord(chord) => vec![Chord::of_hotkey(*chord)],
            crate::config::HotkeySetting::Off => Vec::new(),
        },
        LineSource::Table(id) => {
            key_by_id(id).map_or_else(Vec::new, |def| def.keys.iter().map(Chord::of_combo).collect())
        }
        LineSource::Win(win) => vec![Chord::of_win(*win)],
    }
}

/// A table line whose keys a setting turns on or off.
fn switch_of(line: &ShortcutLine) -> bool {
    matches!(&line.source, LineSource::Table(id) if key_by_id(id).is_some_and(|def| matches!(def.binding, Binding::Switch(_))))
}

/// Whether a table line is a window's key rather than a tool's.
pub(in crate::ui) fn is_window_key(line: &ShortcutLine) -> bool {
    matches!(&line.source, LineSource::Table(id) if key_by_id(id).is_some_and(|def| matches!(def.scope, Scope::Surface(_))))
}

/// A line's label and help in `catalog`, as its row shows them.
pub(super) fn words_of(model: &SettingsModel, id: RowId, catalog: &Catalog) -> (String, String) {
    if let Some(words) = row_words(model, id, catalog) {
        return words;
    }
    let hive = match id {
        RowId::HiveHotkey(index) => model.hive_hotkeys.get(index).map(|hive| hive.name.clone()),
        _ => None,
    };
    match spec_of(id) {
        Some(spec) => (
            hive.or_else(|| row_label(&spec, catalog)).unwrap_or_default(),
            row_help(&spec, catalog).unwrap_or_default(),
        ),
        None => (String::new(), String::new()),
    }
}
