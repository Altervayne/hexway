//! The names a capture is saved under. A name is a word from the language's
//! catalog, a date and a 24-hour time: "Screenshot 2026-11-04 145203.png".
//! The bytes are written to a partial name first, and a name that is taken
//! gets " (2)" to " (999)" before its extension. The two kinds of partial
//! file differ in what becomes of a leftover: a still's is swept once it is a
//! day old, a recording's is never touched, since it may be all that is left
//! of a long recording. An edited recording's export has a partial name of
//! its own, so the recovery of recordings never takes one for a recording;
//! a leftover one holds nothing a person made and goes at the next start.

// -- Std Imports --
use std::time::Duration;

/// The highest number a taken name is tried with.
pub const MAXIMUM_SUFFIX: u32 = 999;

/// The extension of an edited recording's export while it is being written,
/// without the dot.
pub const EXPORT_PARTIAL_EXTENSION: &str = "hexsnap-export";

/// How old a still's partial file must be before it is swept.
const STILL_PARTIAL_AGE: Duration = Duration::from_secs(24 * 60 * 60);

/// What a file holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileKind {
    Still,
    Recording,
}

impl FileKind {
    /// The finished file's extension, without the dot.
    pub fn extension(self) -> &'static str {
        match self {
            FileKind::Still => "png",
            FileKind::Recording => "mp4",
        }
    }

    /// The extension of the file while it is being written, without the dot.
    pub fn partial_extension(self) -> &'static str {
        match self {
            FileKind::Still => "hexsnap-partial",
            FileKind::Recording => "hexsnap-recording",
        }
    }

    /// How old a leftover partial file must be to be swept; `None` when it
    /// is never swept.
    pub fn sweep_age(self) -> Option<Duration> {
        match self {
            FileKind::Still => Some(STILL_PARTIAL_AGE),
            FileKind::Recording => None,
        }
    }
}

/// A local wall-clock moment, to the second.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StampTime {
    pub year: u16,
    /// 1 for January.
    pub month: u8,
    pub day: u8,
    pub hour: u8,
    pub minute: u8,
    pub second: u8,
}

/// `word`, a space, the date as `2026-11-04`, a space and the time as
/// `145203`. A character a file name cannot hold becomes a hyphen, and an
/// empty word leaves the stamp alone. The clock repeats an hour when summer
/// time ends, so two stems can be equal; the suffix tells their files apart.
pub fn file_stem(word: &str, time: StampTime) -> String {
    let stamp = format!(
        "{:04}-{:02}-{:02} {:02}{:02}{:02}",
        time.year, time.month, time.day, time.hour, time.minute, time.second
    );
    let word: String = word
        .chars()
        .map(|character| if is_unusable(character) { '-' } else { character })
        .collect();
    let word = word.trim_matches([' ', '.']);
    if word.is_empty() { stamp } else { format!("{word} {stamp}") }
}

fn is_unusable(character: char) -> bool {
    character.is_control() || ['\\', '/', ':', '*', '?', '"', '<', '>', '|'].contains(&character)
}

/// The file name for `stem` with `number` and `extension`: number 1 is the
/// plain name, 2 and up go in parentheses before the dot.
pub fn numbered_name(stem: &str, number: u32, extension: &str) -> String {
    if number <= 1 { format!("{stem}.{extension}") } else { format!("{stem} ({number}).{extension}") }
}

/// Whether a file `name` that was last written `age` ago is a still's partial
/// file old enough to sweep. A recording's partial file and every other file
/// are never swept.
pub fn is_sweepable(name: &str, age: Duration) -> bool {
    let kind = FileKind::Still;
    has_extension(name, kind.partial_extension()) && kind.sweep_age().is_some_and(|least| age >= least)
}

/// Whether a file `name` is an edited recording's export partial.
pub fn is_export_partial(name: &str) -> bool {
    has_extension(name, EXPORT_PARTIAL_EXTENSION)
}

/// Whether `name` is a name followed by `.extension`, in any case.
fn has_extension(name: &str, extension: &str) -> bool {
    name.len() > extension.len() + 1
        && name.is_char_boundary(name.len() - extension.len())
        && name[name.len() - extension.len()..].eq_ignore_ascii_case(extension)
        && name[..name.len() - extension.len()].ends_with('.')
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{EXPORT_PARTIAL_EXTENSION, FileKind, MAXIMUM_SUFFIX, StampTime, file_stem, is_export_partial, is_sweepable, numbered_name};
    use std::time::Duration;

    fn at(hour: u8, minute: u8, second: u8) -> StampTime {
        StampTime { year: 2026, month: 11, day: 4, hour, minute, second }
    }

    #[test]
    fn a_stem_is_the_word_the_date_and_a_24_hour_time() {
        assert_eq!(file_stem("Screenshot", at(14, 52, 3)), "Screenshot 2026-11-04 145203");
        assert_eq!(file_stem("Capture d'\u{e9}cran", at(14, 52, 3)), "Capture d'\u{e9}cran 2026-11-04 145203");
    }

    #[test]
    fn midnight_is_hour_zero_and_the_day_does_not_roll_back() {
        assert_eq!(file_stem("Screenshot", at(0, 0, 0)), "Screenshot 2026-11-04 000000");
        let last = StampTime { year: 2026, month: 12, day: 31, hour: 23, minute: 59, second: 59 };
        let first = StampTime { year: 2027, month: 1, day: 1, hour: 0, minute: 0, second: 0 };
        assert_eq!(file_stem("Screenshot", last), "Screenshot 2026-12-31 235959");
        assert_eq!(file_stem("Screenshot", first), "Screenshot 2027-01-01 000000");
    }

    #[test]
    fn a_character_a_file_name_cannot_hold_never_reaches_it() {
        assert_eq!(file_stem("a/b:c", at(1, 2, 3)), "a-b-c 2026-11-04 010203");
        assert_eq!(file_stem("  ..", at(1, 2, 3)), "2026-11-04 010203");
        assert_eq!(file_stem("", at(1, 2, 3)), "2026-11-04 010203");
    }

    #[test]
    fn numbers_start_at_two_and_end_at_the_highest() {
        assert_eq!(numbered_name("Screen", 1, "png"), "Screen.png");
        assert_eq!(numbered_name("Screen", 2, "png"), "Screen (2).png");
        assert_eq!(numbered_name("Screen", MAXIMUM_SUFFIX, "mp4"), "Screen (999).mp4");
        assert_eq!(numbered_name("Screen", 1, FileKind::Still.partial_extension()), "Screen.hexsnap-partial");
        assert_eq!(numbered_name("Screen", 3, FileKind::Recording.partial_extension()), "Screen (3).hexsnap-recording");
    }

    #[test]
    fn only_a_still_s_partial_file_a_day_old_is_swept() {
        let day = Duration::from_secs(24 * 60 * 60);
        assert!(is_sweepable("Screenshot 2026-11-04 145203.hexsnap-partial", day));
        assert!(is_sweepable("Screenshot (2).HEXSNAP-PARTIAL", day * 3));
        assert!(!is_sweepable("Screenshot.hexsnap-partial", day - Duration::from_secs(1)));
        assert!(!is_sweepable("Screenshot.hexsnap-recording", day * 30), "a recording's partial stays");
        assert!(!is_sweepable("Screenshot.png", day * 30));
        assert!(!is_sweepable("Screenshot.mp4", day * 30));
        assert!(!is_sweepable(".hexsnap-partial", day * 30), "no name before the extension");
        assert!(!is_sweepable("Screenshot-hexsnap-partial", day * 30));
        assert!(!is_sweepable("\u{e9}.png", day * 30));
        assert!(!is_sweepable("Screen Recording.hexsnap-export", day * 30), "an export's partial is not a still's");
    }

    #[test]
    fn an_export_partial_is_named_apart_from_both_kinds_of_partial() {
        assert_eq!(numbered_name("Clip (edited)", 2, EXPORT_PARTIAL_EXTENSION), "Clip (edited) (2).hexsnap-export");
        assert!(is_export_partial("Clip (edited).hexsnap-export"));
        assert!(is_export_partial("Clip.HEXSNAP-EXPORT"));
        assert!(!is_export_partial("Clip.hexsnap-recording"), "a recording's partial");
        assert!(!is_export_partial("Clip.hexsnap-partial"), "a still's partial");
        assert!(!is_export_partial("Clip.mp4"));
        assert!(!is_export_partial(".hexsnap-export"), "no name before the extension");
        assert!(!is_export_partial("Clip-hexsnap-export"));
    }
}
