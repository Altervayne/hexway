//! `[calendar] file_1` to `file_4`: the local `.ics` files the calendar reads;
//! `agenda`, whether the calendar shows their agenda at all (off, it is the
//! date-only calendar, with no link to add a file); and `next_event`, whether
//! the bar names an event in the ten minutes before it starts. One fixed slot per file, so a path holding a comma is never split and adding
//! or removing one file never rewrites another. A path is written as the
//! person gives it, `%VAR%` allowed (expanded when the file is read); a
//! relative path or a URL of any scheme is refused, since the calendar reads
//! files on this PC only. The paths are the person's own: no report ever
//! echoes one, and they never leave the PC in an export.

// -- Crate Imports --
use crate::config::diagnostic::{Diagnostic, DiagnosticKind};
use crate::config::ini::IniSection;
use crate::config::look::LayerSource;
use crate::config::values::{parse_bool, read_value, report_unknown_keys};

pub(in crate::config) const SECTION_CALENDAR: &str = "calendar";

/// How many calendar files can be set.
pub const CALENDAR_FILE_SLOTS: usize = 4;

const KEY_FILES: [&str; CALENDAR_FILE_SLOTS] = ["file_1", "file_2", "file_3", "file_4"];
pub(in crate::config) const KEY_NEXT_EVENT: &str = "next_event";
pub(in crate::config) const KEY_AGENDA: &str = "agenda";

/// What a refused path is shown as in a report, in place of the path.
const NOT_SHOWN: &str = "(a path, not shown)";
const EXPECTED_PATH: &str = r"a full path to a file on this PC, such as C:\Calendars\work.ics";

/// The key of slot `slot`, counting from 0.
pub(in crate::config) fn calendar_file_key(slot: usize) -> &'static str {
    KEY_FILES[slot.min(CALENDAR_FILE_SLOTS - 1)]
}

/// What one file says about the calendar.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CalendarLayer {
    /// Each slot's path, as written.
    pub files: [Option<String>; CALENDAR_FILE_SLOTS],
    /// Whether the bar names the next event.
    pub next_event: Option<bool>,
    /// Whether the calendar shows the agenda.
    pub agenda: Option<bool>,
}

/// Whether `path` is a full path on this PC: a drive path or a share, never
/// a relative path or a URL.
pub(in crate::config) fn is_full_path(path: &str) -> bool {
    let bytes = path.as_bytes();
    let drive = bytes.len() >= 3
        && bytes[0].is_ascii_alphabetic()
        && bytes[1] == b':'
        && matches!(bytes[2], b'\\' | b'/');
    let share = path.starts_with(r"\\") && !path.starts_with(r"\\?\");
    (drive || share) && !path.contains("://")
}

/// Whether `path` is one the calendar may read: a full path, or one that
/// starts with a `%VAR%`, checked again once expanded.
fn is_local_path(path: &str) -> bool {
    let variable = path.starts_with('%') && path[1..].contains('%');
    is_full_path(path) || (variable && !path.contains("://"))
}

/// Read the `[calendar]` section into a layer.
pub(in crate::config) fn read_calendar_section(
    section: &IniSection,
    source: LayerSource,
    layer: &mut CalendarLayer,
    diagnostics: &mut Vec<Diagnostic>,
) {
    let mut keys = KEY_FILES.to_vec();
    keys.push(KEY_NEXT_EVENT);
    keys.push(KEY_AGENDA);
    report_unknown_keys(section, &keys, diagnostics);
    let fallback = match source {
        LayerSource::ConfigFile => "settings.ini or off",
        LayerSource::SettingsFile => "off",
    };
    layer.next_event = read_value(section, KEY_NEXT_EVENT, parse_bool, fallback, diagnostics)
        .map(|(on, _)| on);
    let agenda_fallback = match source {
        LayerSource::ConfigFile => "settings.ini or on",
        LayerSource::SettingsFile => "on",
    };
    layer.agenda = read_value(section, KEY_AGENDA, parse_bool, agenda_fallback, diagnostics).map(|(on, _)| on);
    let used = match source {
        LayerSource::ConfigFile => "settings.ini's file, if any",
        LayerSource::SettingsFile => "no file",
    };
    for (slot, key) in KEY_FILES.iter().enumerate() {
        let Some(entry) = section.entry(key).filter(|entry| !entry.value.trim().is_empty()) else {
            continue;
        };
        let path = entry.value.trim();
        if is_local_path(path) {
            layer.files[slot] = Some(path.to_owned());
            continue;
        }
        diagnostics.push(Diagnostic::new(
            entry.line_number,
            DiagnosticKind::InvalidValue {
                section: section.name.clone(),
                key: entry.key.clone(),
                value: NOT_SHOWN.to_owned(),
                expected: EXPECTED_PATH,
                used: used.to_owned(),
            },
        ));
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::is_local_path;
    use crate::config::store_from_text;

    #[test]
    fn only_paths_on_this_pc_are_kept() {
        for kept in [
            r"C:\Calendars\work.ics",
            "d:/shared/team, project.ics",
            r"\\server\share\cal.ics",
            r"%USERPROFILE%\OneDrive\cal.ics",
        ] {
            assert!(is_local_path(kept), "{kept}");
        }
        for refused in [
            "work.ics",
            r"Calendars\work.ics",
            "https://example.test/cal.ics",
            "webcal://example.test/cal.ics",
            "file:///C:/cal.ics",
            "%NOT_CLOSED",
            r"\\?\C:\cal.ics",
        ] {
            assert!(!is_local_path(refused), "{refused}");
        }
    }

    #[test]
    fn slots_read_with_gaps_and_a_refused_path_is_never_echoed() {
        let mut diagnostics = Vec::new();
        let text = "[calendar]\nfile_1 = C:\\Cal\\a.ics\nfile_3 = https://secret.test/x.ics\n\
                    file_4 = D:\\b, c.ics\nfile_9 = C:\\x.ics\n";
        let store = crate::config::SettingsStore::from_bytes(Some(text.as_bytes()), &mut diagnostics)
            .expect("decodes");
        let files = &store.look().calendar.files;
        assert_eq!(files[0].as_deref(), Some(r"C:\Cal\a.ics"));
        assert_eq!(files[1], None);
        assert_eq!(files[2], None);
        assert_eq!(files[3].as_deref(), Some(r"D:\b, c.ics"));
        assert_eq!(diagnostics.len(), 2, "the refused path and the unknown key");
        let reported = format!("{diagnostics:?}");
        assert!(!reported.contains("secret"));
        let upper = store_from_text("[Calendar]\nFILE_2 = C:\\x.ics\nnext_event = yes\n");
        assert!(upper.look().calendar.files[1].is_some());
        assert_eq!(upper.look().calendar.next_event, Some(true));
        let off = store_from_text("[calendar]\nagenda = off\n");
        assert_eq!(off.look().calendar.agenda, Some(false));
    }
}
