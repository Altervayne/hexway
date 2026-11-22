//! Hexsnap's `[record]` values in its `settings.ini`: the countdown, the
//! sound tracks, the pointer, the click rings and the recordings folder. A
//! key absent or blank reads as its default; a value that does not read
//! falls back to the default, reported. The countdown is clamped into its
//! range and reported. The keys themselves are rows of the key table.

// -- Crate Imports --
use super::keys::{SECTION_RECORD, names_in};
use crate::config::diagnostic::Diagnostic;
use crate::config::ini::IniSection;
use crate::config::values::{clamp_reported, parse_bool, read_value, report_unknown_keys};

/// The countdown's range in whole seconds; 0 is none.
pub(super) const COUNTDOWN_RANGE: (i64, i64) = (0, 30);
const EXPECTED_COUNTDOWN: &str = "a whole number of seconds, 0 to 30";

/// What a recording does.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RecordSettings {
    /// Whole seconds before recording starts, 0 to 30; 0 is none.
    pub countdown: u32,
    pub microphone: bool,
    pub system_sound: bool,
    /// Whether the pointer is in the recording.
    pub pointer: bool,
    /// Whether a ring marks each click in the recording.
    pub clicks: bool,
    /// The folder as written, `%VAR%` kept; `None` is Videos\Screen Recordings.
    pub folder: Option<String>,
}

impl Default for RecordSettings {
    fn default() -> RecordSettings {
        RecordSettings { countdown: 3, microphone: false, system_sound: false, pointer: true, clicks: false, folder: None }
    }
}

/// Read the `[record]` keys of `section` into `record`, reporting each value
/// that does not read and each key the table does not know.
pub(super) fn read_record(section: &IniSection, record: &mut RecordSettings, diagnostics: &mut Vec<Diagnostic>) {
    report_unknown_keys(section, &names_in(SECTION_RECORD), diagnostics);
    let whole = |text: &str| text.parse::<i64>().map_err(|_| EXPECTED_COUNTDOWN);
    if let Some((seconds, entry)) = read_value(section, "countdown", whole, 3, diagnostics) {
        let (minimum, maximum) = COUNTDOWN_RANGE;
        let clamped = clamp_reported(section, entry, seconds, minimum, maximum, diagnostics);
        record.countdown = u32::try_from(clamped).unwrap_or_default();
    }
    if let Some((microphone, _)) = read_value(section, "microphone", parse_bool, false, diagnostics) {
        record.microphone = microphone;
    }
    if let Some((system_sound, _)) = read_value(section, "system_sound", parse_bool, false, diagnostics) {
        record.system_sound = system_sound;
    }
    if let Some((pointer, _)) = read_value(section, "pointer", parse_bool, true, diagnostics) {
        record.pointer = pointer;
    }
    if let Some((clicks, _)) = read_value(section, "clicks", parse_bool, false, diagnostics) {
        record.clicks = clicks;
    }
    let folder = read_value(section, "folder", |text| Ok(text.to_owned()), "", diagnostics);
    record.folder = folder.map(|(text, _)| text);
}
