//! The `[start]` keys of the look layer: the Start hotkey and the screen it
//! opens Start on, whether drags outside edit mode do nothing, the chips on
//! Start's band, and the shell Terminal opens. Both files read them through
//! here.

// -- Crate Imports --
use super::look_keys::{KEY_BAND, KEY_HOTKEY, KEY_LOCK_LAYOUT, KEY_TERMINAL, LayerSource, LookLayer};
use crate::config::diagnostic::{Diagnostic, DiagnosticKind};
use crate::config::ini::IniSection;
use crate::config::screens::{HotkeyScreen, KEY_HOTKEY_SCREEN};
use crate::config::start::{HotkeySetting, TerminalChoice};
use crate::config::values::{parse_bool, read_value, report_unknown_keys};

const START_KEYS: &[&str] = &[KEY_HOTKEY, KEY_HOTKEY_SCREEN, KEY_LOCK_LAYOUT, KEY_BAND, KEY_TERMINAL];

/// The built-in actions the default band holds, in order.
const DEFAULT_BAND: [&str; 4] = ["lock", "show_desktop", "snip", "settings"];

// ########
// # Band #
// ########

/// One chip on Start's band.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BandEntry {
    /// A Hexway action, by its token.
    Builtin(String),
    /// A quick command, by id.
    Command(String),
    /// A routine, by id.
    Routine(String),
    /// An entry this build cannot read, as written: kept in its place, so
    /// writing the band back never drops it.
    Unreadable(String),
}

impl BandEntry {
    /// The band Start shows when no file sets one.
    pub fn default_band() -> Vec<BandEntry> {
        DEFAULT_BAND
            .iter()
            .map(|token| BandEntry::Builtin((*token).to_owned()))
            .collect()
    }

    /// The entry as written.
    pub fn text(&self) -> String {
        match self {
            BandEntry::Builtin(action) => format!("builtin:{action}"),
            BandEntry::Command(id) => format!("command.{id}"),
            BandEntry::Routine(id) => format!("routine.{id}"),
            BandEntry::Unreadable(text) => text.clone(),
        }
    }

    /// A band as written: its entries in order, or `none`.
    pub fn band_text(band: &[BandEntry]) -> String {
        if band.is_empty() {
            return "none".to_owned();
        }
        band.iter()
            .map(BandEntry::text)
            .collect::<Vec<_>>()
            .join(", ")
    }

    /// One entry as written: `builtin:<action>`, `command.<id>` or
    /// `routine.<id>`.
    fn parse(text: &str) -> Option<BandEntry> {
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

/// Read `band`: a comma-separated list, or `none` for an empty band. An entry
/// that does not read is reported and kept as written, in its place.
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
    layer.start_band = read_band(section, diagnostics);
    layer.start_terminal = read_value(section, KEY_TERMINAL, TerminalChoice::parse, "automatic", diagnostics)
        .map(|(choice, _)| choice);
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::BandEntry;
    use crate::config::store_from_text;

    #[test]
    fn a_band_keeps_what_reads_in_order_and_none_empties_it() {
        let read = |text: &str| store_from_text(text).look().start_band.clone();
        assert_eq!(
            read("[start]\nband = builtin:lock, Command.C3, routine.work, nonsense, path:C:\\x\n"),
            Some(vec![
                BandEntry::Builtin("lock".to_owned()),
                BandEntry::Command("c3".to_owned()),
                BandEntry::Routine("work".to_owned()),
                BandEntry::Unreadable("nonsense".to_owned()),
                BandEntry::Unreadable("path:C:\\x".to_owned()),
            ])
        );
        assert_eq!(read("[start]\nband = none\n"), Some(Vec::new()));
        assert_eq!(read("[start]\nlock_layout = true\n"), None);
        assert_eq!(BandEntry::default_band().len(), 4);
        let kept = read("[start]\nband = builtin:lock, live:clock, command.c3\n").unwrap();
        assert_eq!(
            BandEntry::band_text(&kept),
            "builtin:lock, live:clock, command.c3"
        );
        assert_eq!(BandEntry::band_text(&[]), "none");
    }
}
