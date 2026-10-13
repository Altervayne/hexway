//! `[keys]`: the apps that keep the Windows key while they are in front
//! (WK-8): Remote Desktop and the virtual machine windows, by default, so a
//! chord reaches the remote or guest system. Written only when the person
//! edits the list, then copy on write; `none` empties it. It travels with the
//! Keyboard part: it only ever narrows what Hexway's hook takes.

// -- Crate Imports --
use crate::config::diagnostic::Diagnostic;
use crate::config::ini::IniSection;
use crate::config::look::LayerSource;
use crate::config::values::{read_value, report_unknown_keys};

pub(in crate::config) const SECTION_KEYS: &str = "keys";
pub(in crate::config) const KEY_LEAVE_WIN_KEY_TO: &str = "leave_win_key_to";

const KEYS_KEYS: &[&str] = &[KEY_LEAVE_WIN_KEY_TO];
/// At most this many entries take effect; the rest are kept but skipped.
const MOST_EXCLUSIONS: usize = 64;
/// What `none` writes and reads back.
pub const NONE: &str = "none";

/// The program file names the built-in list names: Remote Desktop and the
/// common virtual machine windows. Code, never written to any file.
pub fn built_in_win_key_exclusions() -> Vec<String> {
    ["mstsc.exe", "msrdc.exe", "vmconnect.exe"].into_iter().map(str::to_owned).collect()
}

/// What one file says about the keys. An absent or invalid key leaves its
/// field `None`, and the resolver takes the next layer.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct KeysLayer {
    pub leave_win_key_to: Option<WinKeyExclusions>,
}

/// The exclusion list as written.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WinKeyExclusions {
    /// `none`: the person emptied the list.
    Empty,
    /// The entries as written, in order, unreadable ones kept in place.
    List(Vec<String>),
}

impl WinKeyExclusions {
    /// The entries the hook applies, at most `MOST_EXCLUSIONS`, each once
    /// ignoring case: program file names and full program paths, lower-cased
    /// for the case-insensitive match. Unreadable entries and `app:`
    /// identities (the hook matches by program) are skipped.
    pub fn used(&self) -> Vec<String> {
        let entries = match self {
            WinKeyExclusions::Empty => return Vec::new(),
            WinKeyExclusions::List(entries) => entries,
        };
        let mut used: Vec<String> = Vec::new();
        for entry in entries {
            let name = entry.trim();
            if !is_program_name(name) && !is_program_path(name) {
                continue;
            }
            // `path:` writes what a bare full path writes: fold them together.
            let folded = name.strip_prefix("path:").unwrap_or(name).to_ascii_lowercase();
            if !used.contains(&folded) {
                used.push(folded);
            }
            if used.len() >= MOST_EXCLUSIONS {
                break;
            }
        }
        used
    }
}

/// Whether `text` reads as a program file name: a name, no folder, ending in
/// `.exe` (letters and digits around it, ignoring case).
fn is_program_name(text: &str) -> bool {
    let Some(name) = text.rsplit(['\\', '/']).next() else {
        return false;
    };
    name.len() > 4
        && name[..name.len() - 4]
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || matches!(character, '-' | '_' | '.' | ' '))
        && name[name.len() - 4..].eq_ignore_ascii_case(".exe")
        && !name[..name.len() - 4].is_empty()
}

/// Whether `text` reads as a full local program path (what `path:` records
/// write, or a plain full path).
fn is_program_path(text: &str) -> bool {
    let path = text.strip_prefix("path:").unwrap_or(text);
    is_program_name(path) && (path.contains('\\') || path.contains('/'))
}

/// Parse the key's whole value: `none`, or a comma-separated list.
pub fn parse_leave_win_key_to(text: &str) -> Result<WinKeyExclusions, &'static str> {
    if text.trim().eq_ignore_ascii_case(NONE) {
        return Ok(WinKeyExclusions::Empty);
    }
    let entries: Vec<String> = text
        .split(',')
        .map(str::trim)
        .filter(|entry| !entry.is_empty())
        .map(str::to_owned)
        .collect();
    if entries.is_empty() {
        Err("none, or a comma-separated list of program names")
    } else {
        Ok(WinKeyExclusions::List(entries))
    }
}

/// The keys' settings: `config.ini` over `settings.ini` over the built-in
/// list, which is code and never written.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EffectiveKeys {
    /// The programs the hook leaves the Windows key to, lower-cased.
    pub win_key_exclusions: Vec<String>,
}

impl EffectiveKeys {
    pub(in crate::config) fn layered(config: &KeysLayer, settings: &KeysLayer) -> EffectiveKeys {
        let written = config.leave_win_key_to.as_ref().or(settings.leave_win_key_to.as_ref());
        EffectiveKeys {
            win_key_exclusions: written.map_or_else(built_in_win_key_exclusions, WinKeyExclusions::used),
        }
    }
}

/// Read the `[keys]` section into a layer, reporting unknown keys and
/// invalid values. Unreadable list entries are kept in the file and skipped
/// in use, so nothing the person wrote is silently dropped.
pub(in crate::config) fn read_keys_section(
    section: &IniSection,
    source: LayerSource,
    layer: &mut KeysLayer,
    diagnostics: &mut Vec<Diagnostic>,
) {
    report_unknown_keys(section, KEYS_KEYS, diagnostics);
    let fallback = match source {
        LayerSource::ConfigFile => "settings.ini or the built-in list".to_owned(),
        LayerSource::SettingsFile => "the built-in list".to_owned(),
    };
    layer.leave_win_key_to = read_value(
        section,
        KEY_LEAVE_WIN_KEY_TO,
        parse_leave_win_key_to,
        fallback,
        diagnostics,
    )
    .map(|(value, _)| value);
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{
        EffectiveKeys, KeysLayer, WinKeyExclusions, built_in_win_key_exclusions,
        parse_leave_win_key_to,
    };
    use crate::config::store_from_text;

    #[test]
    fn absent_reads_the_builtin_list_and_config_ini_wins() {
        let built_in = built_in_win_key_exclusions();
        assert_eq!(built_in, ["mstsc.exe", "msrdc.exe", "vmconnect.exe"]);
        let effective = EffectiveKeys::layered(&KeysLayer::default(), &KeysLayer::default());
        assert_eq!(effective.win_key_exclusions, built_in);
        let store = store_from_text("[keys]\nleave_win_key_to = mstsc.exe, vmconnect.exe\n");
        let layer = &store.look().keys;
        let config = KeysLayer { leave_win_key_to: Some(WinKeyExclusions::Empty) };
        assert!(EffectiveKeys::layered(&config, &layer).win_key_exclusions.is_empty(), "config.ini wins");
        assert_eq!(
            EffectiveKeys::layered(&KeysLayer::default(), &layer).win_key_exclusions,
            ["mstsc.exe", "vmconnect.exe"]
        );
    }

    #[test]
    fn none_empties_the_list_and_names_ignore_case() {
        let store = store_from_text("[KEYS]\nLEAVE_WIN_KEY_TO = none\n");
        let none = &store.look().keys;
        assert_eq!(none.leave_win_key_to, Some(WinKeyExclusions::Empty));
        let empty = EffectiveKeys::layered(&KeysLayer::default(), &none);
        assert!(empty.win_key_exclusions.is_empty());
    }

    #[test]
    fn entries_apply_once_ignoring_case_up_to_the_cap_and_unreadable_ones_are_skipped() {
        let list = parse_leave_win_key_to("MSTSC.exe, mstsc.exe, words, not a program, C:\\Apps\\vm.exe, app:SomeApp!, path:C:\\Apps\\vm.exe")
            .expect("a list");
        assert_eq!(
            list.used(),
            ["mstsc.exe", "c:\\apps\\vm.exe"],
            "the case-folded name once, the full path once; words, plain nonsense and app: identities skipped"
        );
        let many = (0..80).map(|index| format!("app{index}.exe")).collect::<Vec<_>>().join(", ");
        let long = parse_leave_win_key_to(&many).expect("a list");
        assert_eq!(long.used().len(), 64, "at most 64 take effect");
        assert!(parse_leave_win_key_to(" , ,").is_err(), "an empty list is not a value");
    }

    #[test]
    fn a_program_name_has_no_folder_and_ends_in_exe() {
        let list = parse_leave_win_key_to("explorer.exe, folder\\app.exe, .exe, app, app.txt, my app_2.exe")
            .expect("a list");
        assert_eq!(
            list.used(),
            ["explorer.exe", "folder\\app.exe", "my app_2.exe"],
            "a name or a full path ending in .exe; not a bare extension, a folder, or another suffix"
        );
    }
}
