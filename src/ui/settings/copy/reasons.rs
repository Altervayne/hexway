//! Why saving or a change is refused, as the settings window says it. The
//! refusals carry no words of their own; these do, each the reason a
//! sentence's `{reason}` takes.

// -- Crate Imports --
use crate::config::{EditRefused, SaveRefused};
use crate::locale::{TemplateKey, TextKey};
use crate::ui::copy::Phrase;

const SETTINGS_UNREADABLE: TextKey = TextKey::new("settings.reason.unreadable");
const SETTINGS_EXTRA_MARK: TextKey = TextKey::new("settings.reason.extra_byte_order_mark");
const SETTINGS_LINE_UNREADABLE: TemplateKey<1> =
    TemplateKey::new("settings.reason.line_unreadable", ["line"]);
const SETTINGS_NEWER: TextKey = TextKey::new("settings.reason.newer");
const NO_APPDATA: TextKey = TextKey::new("settings.reason.no_appdata");
const NO_LOCALAPPDATA: TextKey = TextKey::new("settings.reason.no_localappdata");
const SETTINGS_READ_ONLY: TextKey = TextKey::new("settings.reason.read_only");

const SECTION_FAULTED: TemplateKey<1> =
    TemplateKey::new("settings.reason.section_faulted", ["line"]);
const VALUE_UNWRITABLE: TextKey = TextKey::new("settings.reason.value_unwritable");
const RECORD_MISSING: TemplateKey<1> =
    TemplateKey::new("settings.reason.record_missing", ["record"]);
const FILE_EMPTIED: TextKey = TextKey::new("settings.reason.file_emptied");
const STALE: TextKey = TextKey::new("settings.reason.stale");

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
        EditRefused::Stale => Phrase::new(STALE),
    }
}
