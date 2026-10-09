//! Why saving or a change is refused, as the settings window says it. The
//! refusals carry no words of their own; these do, each the reason a
//! sentence's `{reason}` takes.

// -- Crate Imports --
use crate::config::{EditRefused, SaveRefused};
use crate::ui::copy::Phrase;

const SETTINGS_UNREADABLE: &str = "settings.ini cannot be read";
const SETTINGS_EXTRA_MARK: &str = "settings.ini starts with an extra byte-order mark";
const SETTINGS_LINE_UNREADABLE: &str = "line {line} of settings.ini cannot be read";
const SETTINGS_NEWER: &str = "settings.ini was saved by a newer Hexway";
const NO_APPDATA: &str = "%APPDATA% is not set";
const NO_LOCALAPPDATA: &str = "%LOCALAPPDATA% is not set";
const SETTINGS_READ_ONLY: &str = "settings.ini is read-only";

const SECTION_FAULTED: &str =
    "its section at line {line} of settings.ini has a line Hexway cannot read";
const VALUE_UNWRITABLE: &str = "the value cannot be written";
const RECORD_MISSING: &str = "{record} is no longer in settings.ini";
const FILE_EMPTIED: &str = "settings.ini was emptied outside Hexway; the last save point that held anything is kept with the next save";

/// Why saving is refused, for the `{reason}` of a sentence.
pub fn save_refusal_reason(refusal: &SaveRefused) -> Phrase {
    match refusal {
        SaveRefused::FailedToLoad => Phrase::new(SETTINGS_UNREADABLE),
        SaveRefused::ExtraByteOrderMark => Phrase::new(SETTINGS_EXTRA_MARK),
        SaveRefused::UndecodableLines { line } => {
            Phrase::new(SETTINGS_LINE_UNREADABLE).with("line", line.to_string())
        }
        SaveRefused::UnsupportedSchema { .. } => Phrase::new(SETTINGS_NEWER),
        SaveRefused::NoSettingsPath => Phrase::new(NO_APPDATA),
        SaveRefused::NoBackupLocation => Phrase::new(NO_LOCALAPPDATA),
        SaveRefused::ReadOnly => Phrase::new(SETTINGS_READ_ONLY),
    }
}

/// Why a change is refused, for the `{reason}` of a sentence.
pub fn edit_refusal_reason(refusal: &EditRefused) -> Phrase {
    match refusal {
        EditRefused::SectionFaulted { header_line } => {
            Phrase::new(SECTION_FAULTED).with("line", header_line.to_string())
        }
        EditRefused::InvalidValue => Phrase::new(VALUE_UNWRITABLE),
        EditRefused::RecordMissing { record } => {
            Phrase::new(RECORD_MISSING).with("record", record.clone())
        }
        EditRefused::FileEmptied => Phrase::new(FILE_EMPTIED),
    }
}
