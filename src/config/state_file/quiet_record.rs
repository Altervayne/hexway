//! `[quiet]` in `state.ini`: when Quiet mode ends (`until`, a UTC instant or
//! `off_by_hand` for "until you turn it off"), when the focus session began
//! and ends, and the length last chosen for Focus. Instants are written as
//! `2026-10-12T15:40:00Z`. A value that does not read is no value: Quiet mode
//! and Focus read as off, the safe direction. Written only when the person
//! turns either on or off, each key set or taken out.

// -- Std Imports --
use std::path::Path;

// -- Crate Imports --
use super::super::ini::IniDocument;
use super::super::settings::StoreOperation;
use crate::calendar::{CivilDate, SECONDS_PER_DAY};

const SECTION_QUIET: &str = "quiet";
const KEY_UNTIL: &str = "until";
const KEY_FOCUS_STARTED: &str = "focus_started";
const KEY_FOCUS_UNTIL: &str = "focus_until";
const KEY_FOCUS_MINUTES: &str = "focus_minutes";
const BY_HAND: &str = "off_by_hand";
/// The lengths Focus offers, in minutes.
pub const FOCUS_LENGTHS: [u32; 3] = [25, 50, 90];

/// When Quiet mode ends.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QuietUntil {
    /// At this instant, in seconds since 1970 UTC.
    At(i64),
    /// When the person turns it off.
    ByHand,
}

/// What `[quiet]` holds.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct QuietRecord {
    pub until: Option<QuietUntil>,
    /// The focus session's start and end, in seconds since 1970 UTC.
    pub focus: Option<(i64, i64)>,
    /// The length last chosen for Focus: 25, 50 or 90.
    pub focus_minutes: Option<u32>,
}

/// `instant`, in seconds since 1970 UTC, as written.
pub(in crate::config) fn format_instant(instant: i64) -> Option<String> {
    let date = CivilDate::from_day_number(instant.div_euclid(SECONDS_PER_DAY))?;
    let second = instant.rem_euclid(SECONDS_PER_DAY);
    Some(format!(
        "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}Z",
        date.year,
        date.month,
        date.day,
        second / 3600,
        second / 60 % 60,
        second % 60
    ))
}

/// An instant as written, or `None` for anything else.
pub(in crate::config) fn parse_instant(text: &str) -> Option<i64> {
    let text = text.trim();
    let bytes = text.as_bytes();
    if bytes.len() != 20 || !text.is_ascii() || bytes[19] != b'Z' || bytes[10] != b'T' {
        return None;
    }
    let number = |range: std::ops::Range<usize>| -> Option<i64> {
        let digits = &text[range];
        digits.bytes().all(|byte| byte.is_ascii_digit()).then(|| digits.parse().ok())?
    };
    let separators = [(4, b'-'), (7, b'-'), (13, b':'), (16, b':')];
    if separators.iter().any(|(at, separator)| bytes[*at] != *separator) {
        return None;
    }
    let (hour, minute, second) = (number(11..13)?, number(14..16)?, number(17..19)?);
    if hour > 23 || minute > 59 || second > 59 {
        return None;
    }
    let date = CivilDate::new(i32::try_from(number(0..4)?).ok()?, u8::try_from(number(5..7)?).ok()?, u8::try_from(number(8..10)?).ok()?)?;
    Some(date.day_number() * SECONDS_PER_DAY + hour * 3600 + minute * 60 + second)
}

impl QuietRecord {
    pub(super) fn from_document(document: &IniDocument) -> QuietRecord {
        let Some(section) = document.section(SECTION_QUIET) else {
            return QuietRecord::default();
        };
        let value = |key: &str| section.entry(key).map(|entry| entry.value.trim().to_owned());
        let until = value(KEY_UNTIL).and_then(|text| {
            if text.eq_ignore_ascii_case(BY_HAND) {
                Some(QuietUntil::ByHand)
            } else {
                parse_instant(&text).map(QuietUntil::At)
            }
        });
        let started = value(KEY_FOCUS_STARTED).and_then(|text| parse_instant(&text));
        let ends = value(KEY_FOCUS_UNTIL).and_then(|text| parse_instant(&text));
        let minutes = value(KEY_FOCUS_MINUTES).and_then(|text| text.parse::<u32>().ok());
        QuietRecord {
            until,
            focus: started.zip(ends),
            focus_minutes: minutes.filter(|minutes| FOCUS_LENGTHS.contains(minutes)),
        }
    }

    /// The operations that write this record over `[quiet]`.
    fn operations(&self) -> Vec<StoreOperation> {
        let set = |key: &str, value: Option<String>| match value {
            Some(value) => StoreOperation::SetKey { section: SECTION_QUIET.to_owned(), key: key.to_owned(), value },
            None => StoreOperation::RemoveKey { section: SECTION_QUIET.to_owned(), key: key.to_owned() },
        };
        let until = self.until.and_then(|until| match until {
            QuietUntil::At(instant) => format_instant(instant),
            QuietUntil::ByHand => Some(BY_HAND.to_owned()),
        });
        vec![
            set(KEY_UNTIL, until),
            set(KEY_FOCUS_STARTED, self.focus.and_then(|(started, _)| format_instant(started))),
            set(KEY_FOCUS_UNTIL, self.focus.and_then(|(_, ends)| format_instant(ends))),
            set(KEY_FOCUS_MINUTES, self.focus_minutes.map(|minutes| minutes.to_string())),
        ]
    }
}

/// Write `record` as `[quiet]` into the `state.ini` at `path`, keeping every
/// other line.
pub fn save_quiet(path: &Path, record: &QuietRecord) -> Result<(), String> {
    super::save_state_operations(path, &record.operations())
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{QuietRecord, QuietUntil, format_instant, parse_instant, save_quiet};
    use crate::config::load_state;
    use crate::config::scratch::ScratchDirectory;

    #[test]
    fn an_instant_is_written_and_read_back_to_the_second() {
        let instant = 1_791_819_600;
        let written = format_instant(instant).expect("written");
        assert_eq!(written, "2026-10-12T15:40:00Z");
        assert_eq!(parse_instant(&written), Some(instant));
        assert_eq!(parse_instant(" 1970-01-01T00:00:00Z "), Some(0));
        for broken in ["2026-10-12 15:40:00Z", "2026-10-12T15:40:00", "2026-13-12T15:40:00Z", "2026-10-12T24:00:00Z",
            "2026-02-30T10:00:00Z", "+026-10-12T15:40:00Z", "2026-10-12T15:4a:00Z", "", "soon"] {
            assert_eq!(parse_instant(broken), None, "{broken}");
        }
    }

    #[test]
    fn a_record_is_written_on_its_own_section_and_read_back() {
        let folder = ScratchDirectory::new("state_quiet");
        let path = folder.write("state.ini", b"; mine\r\n[notices]\r\nnew_screen = shown\r\n");
        let record = QuietRecord {
            until: Some(QuietUntil::At(1_791_819_600)),
            focus: Some((1_791_818_100, 1_791_819_600)),
            focus_minutes: Some(25),
        };
        save_quiet(&path, &record).expect("saved");
        let state = load_state(Some(&path));
        assert_eq!(state.quiet, record);
        assert!(state.dismissed("new_screen"), "the notices are kept");
        let off = QuietRecord { until: Some(QuietUntil::ByHand), focus: None, focus_minutes: Some(25) };
        save_quiet(&path, &off).expect("saved");
        assert_eq!(load_state(Some(&path)).quiet, off);
        let text = std::fs::read_to_string(&path).expect("read");
        assert!(text.contains("until = off_by_hand") && !text.contains("focus_started"), "{text}");
        assert!(text.starts_with("; mine"), "{text}");
    }

    #[test]
    fn a_value_that_does_not_read_is_no_value() {
        let state = crate::config::state_file::StateFile::from_bytes(
            b"[quiet]\nuntil = later\nfocus_started = 2026-10-12T15:15:00Z\nfocus_minutes = 40\n",
        );
        assert_eq!(state.quiet, QuietRecord::default(), "a start with no end is no session");
    }
}
