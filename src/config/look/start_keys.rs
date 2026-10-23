//! The `[start]` keys of the look layer: the Start hotkey and the screen it
//! opens Start on, whether drags outside edit mode do nothing, the side
//! panel's side and items (`side_items`), and the shell Terminal opens. The
//! retired `band` is still read, as the side panel's first icon row where
//! `side_items` is not written. Both files read them through here.

// -- Crate Imports --
use super::look_keys::{
    KEY_BAND, KEY_HOTKEY, KEY_LOCK_LAYOUT, KEY_SIDE, KEY_SIDE_ITEMS, KEY_TERMINAL, LayerSource, LookLayer,
};
use super::side_items::{PanelSide, SideItem};
use crate::config::diagnostic::{Diagnostic, DiagnosticKind};
use crate::config::ini::IniSection;
use crate::config::screens::{HotkeyScreen, KEY_HOTKEY_SCREEN};
use crate::config::start::{HotkeySetting, TerminalChoice};
use crate::config::values::{parse_bool, read_value, report_unknown_keys};

const START_KEYS: &[&str] = &[
    KEY_HOTKEY,
    KEY_HOTKEY_SCREEN,
    KEY_LOCK_LAYOUT,
    KEY_SIDE,
    KEY_SIDE_ITEMS,
    KEY_BAND,
    KEY_TERMINAL,
];

// ###########
// # Entries #
// ###########

/// One entry of the side panel, as the retired band wrote its chips too.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BandEntry {
    /// A Hexway action, by its token.
    Builtin(String),
    /// A quick command, by id.
    Command(String),
    /// A routine, by id.
    Routine(String),
    /// An entry this build cannot read, as written: kept in its place, so
    /// writing the list back never drops it.
    Unreadable(String),
}

impl BandEntry {
    /// The entry as written.
    pub fn text(&self) -> String {
        match self {
            BandEntry::Builtin(action) => format!("builtin:{action}"),
            BandEntry::Command(id) => format!("command.{id}"),
            BandEntry::Routine(id) => format!("routine.{id}"),
            BandEntry::Unreadable(text) => text.clone(),
        }
    }

    /// One entry as written: `builtin:<action>`, `command.<id>` or
    /// `routine.<id>`.
    pub(in crate::config) fn parse(text: &str) -> Option<BandEntry> {
        let text = text.trim();
        let id = |prefix: &str| {
            text.get(..prefix.len())
                .filter(|start| start.eq_ignore_ascii_case(prefix))
                .map(|_| &text[prefix.len()..])
                .filter(|rest| {
                    !rest.is_empty()
                        && rest.len() <= 40
                        && rest
                            .bytes()
                            .all(|byte| byte.is_ascii_alphanumeric() || b"-_".contains(&byte))
                })
                .map(str::to_ascii_lowercase)
        };
        if let Some(action) = id("builtin:") {
            return Some(BandEntry::Builtin(action));
        }
        if let Some(command) = id("command.") {
            return Some(BandEntry::Command(command));
        }
        id("routine.").map(BandEntry::Routine)
    }
}

/// Read `side_items`: each item that does not read is reported and kept as
/// written, in its place.
fn read_side_items(section: &IniSection, diagnostics: &mut Vec<Diagnostic>) -> Option<Vec<SideItem>> {
    let entry = section
        .entry(KEY_SIDE_ITEMS)
        .filter(|entry| !entry.value.is_empty())?;
    let items = SideItem::parse_list(&entry.value);
    let unread = items.iter().flat_map(|item| match item {
        SideItem::Unreadable(text) => vec![text.clone()],
        SideItem::Icons(entries) => entries
            .iter()
            .filter_map(|entry| match entry {
                BandEntry::Unreadable(text) => Some(text.clone()),
                _ => None,
            })
            .collect(),
        _ => Vec::new(),
    });
    for text in unread {
        diagnostics.push(Diagnostic::new(
            entry.line_number,
            DiagnosticKind::InvalidValue {
                section: section.name.clone(),
                key: entry.key.clone(),
                value: text,
                expected: "divider, builtin:<action>, command.<id>, routine.<id>, icons: <entries>, or none",
                used: "the other items".to_owned(),
            },
        ));
    }
    Some(items)
}

/// Read the retired `band`: a comma-separated list, or `none` for an empty
/// band. An entry that does not read is reported and kept as written, in its
/// place.
fn read_band(section: &IniSection, diagnostics: &mut Vec<Diagnostic>) -> Option<Vec<BandEntry>> {
    let entry = section
        .entry(KEY_BAND)
        .filter(|entry| !entry.value.is_empty())?;
    if entry.value.trim().eq_ignore_ascii_case("none") {
        return Some(Vec::new());
    }
    let mut band = Vec::new();
    for text in entry.value.split(',') {
        match BandEntry::parse(text) {
            Some(parsed) => band.push(parsed),
            None if text.trim().is_empty() => {}
            None => {
                band.push(BandEntry::Unreadable(text.trim().to_owned()));
                diagnostics.push(Diagnostic::new(
                    entry.line_number,
                    DiagnosticKind::InvalidValue {
                        section: section.name.clone(),
                        key: entry.key.clone(),
                        value: text.trim().to_owned(),
                        expected: "builtin:<action>, command.<id>, routine.<id>, or none",
                        used: "the other entries".to_owned(),
                    },
                ))
            }
        }
    }
    Some(band)
}

// ###########
// # Section #
// ###########

/// Read the `[start]` section into a layer, reporting unknown keys and invalid
/// values.
pub(in crate::config) fn read_start_section(
    section: &IniSection,
    source: LayerSource,
    layer: &mut LookLayer,
    diagnostics: &mut Vec<Diagnostic>,
) {
    report_unknown_keys(section, START_KEYS, diagnostics);
    let fallback = match source {
        LayerSource::ConfigFile => "settings.ini or ctrl+shift+space",
        LayerSource::SettingsFile => "ctrl+shift+space",
    };
    layer.start_hotkey = read_value(
        section,
        KEY_HOTKEY,
        HotkeySetting::parse,
        fallback,
        diagnostics,
    )
    .map(|(hotkey, _)| hotkey);
    let fallback = match source {
        LayerSource::ConfigFile => "settings.ini or active_window",
        LayerSource::SettingsFile => "active_window",
    };
    layer.start_hotkey_screen = read_value(
        section,
        KEY_HOTKEY_SCREEN,
        HotkeyScreen::parse,
        fallback,
        diagnostics,
    )
    .map(|(screen, _)| screen);
    let fallback = match source {
        LayerSource::ConfigFile => "settings.ini or off",
        LayerSource::SettingsFile => "off",
    };
    layer.start_lock_layout =
        read_value(section, KEY_LOCK_LAYOUT, parse_bool, fallback, diagnostics)
            .map(|(locked, _)| locked);
    let fallback = match source {
        LayerSource::ConfigFile => "settings.ini or right",
        LayerSource::SettingsFile => "right",
    };
    layer.start_side = read_value(section, KEY_SIDE, PanelSide::parse, fallback, diagnostics).map(|(side, _)| side);
    // `side_items` wins over the retired `band` in the same file.
    layer.start_side_items = match section.entry(KEY_SIDE_ITEMS).filter(|entry| !entry.value.is_empty()) {
        Some(_) => read_side_items(section, diagnostics),
        None => read_band(section, diagnostics).map(|band| SideItem::from_band(&band)),
    };
    layer.start_terminal = read_value(section, KEY_TERMINAL, TerminalChoice::parse, "automatic", diagnostics)
        .map(|(choice, _)| choice);
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{BandEntry, PanelSide, SideItem};
    use crate::config::store_from_text;

    #[test]
    fn a_band_reads_as_the_side_panels_first_icon_row_keeping_what_does_not_read() {
        let read = |text: &str| store_from_text(text).look().start_side_items.clone();
        let items = read("[start]\nband = builtin:lock, Command.C3, routine.work, nonsense, path:C:\\x\n").unwrap();
        assert_eq!(
            items[0],
            SideItem::Icons(vec![
                BandEntry::Builtin("lock".to_owned()),
                BandEntry::Command("c3".to_owned()),
                BandEntry::Routine("work".to_owned()),
                BandEntry::Unreadable("nonsense".to_owned()),
                BandEntry::Unreadable("path:C:\\x".to_owned()),
            ])
        );
        assert_eq!(read("[start]\nband = none\n"), Some(SideItem::default_items()));
        assert_eq!(read("[start]\nlock_layout = true\n"), None);
        let both = read("[start]\nband = builtin:lock\nside_items = divider\n");
        assert_eq!(both, Some(vec![SideItem::Divider]), "side_items wins in the same file");
    }

    #[test]
    fn the_side_reads_left_or_right_and_falls_back_to_the_default() {
        let read = |text: &str| store_from_text(text).look().start_side;
        assert_eq!(read("[start]\nside = Left\n"), Some(PanelSide::Left));
        assert_eq!(read("[start]\nside = middle\n"), None);
        assert_eq!(read("[start]\nhotkey = off\n"), None);
    }
}
