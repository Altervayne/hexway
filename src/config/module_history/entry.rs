//! One history entry as it reads: its id, when it was made, and what it
//! holds per kind. A screenshot or recording points to its file (path,
//! size, last-write FILETIME, its volume's serial and, on NTFS, the file
//! id); a clipboard-only
//! screenshot keeps its image as a payload until the payload cap drops it.
//! Text read from the screen keeps its counts, and its full text only when
//! the person turned that on. A measure keeps what was copied, on one line.

// -- Std Imports --
use std::path::PathBuf;

// -- Crate Imports --
use super::HistoryModule;
use super::entry_id::EntryId;
use crate::config::{CaptureMode, RulerMode};

/// The most text a text entry keeps; longer text keeps its counts only.
pub const TEXT_KEPT_MOST_BYTES: usize = 1024 * 1024;
/// The most characters a measure keeps of what it copied.
pub const COPIED_MOST_CHARACTERS: usize = 128;

/// One entry of a store.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HistoryEntry {
    pub id: EntryId,
    /// When it was made, in seconds since 1970 UTC.
    pub created: i64,
    pub body: EntryBody,
}

/// What an entry is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EntryKind {
    Screenshot,
    Recording,
    Text,
    Measure,
}

/// What an entry holds, per kind.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EntryBody {
    Screenshot(Screenshot),
    Recording(Recording),
    Text(TextRead),
    Measure(Measure),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Screenshot {
    pub mode: CaptureMode,
    pub width: u32,
    pub height: u32,
    /// The saved file; `None` when it was never saved, or its path is not
    /// valid Unicode.
    pub file: Option<FileReference>,
    pub payload: Option<Payload>,
    /// When an editor last saved over the file.
    pub edited: Option<i64>,
    /// The revision of its thumbnail, raised on every editor save.
    pub thumb_rev: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Recording {
    pub file: Option<FileReference>,
    /// The frame size, known once the file's first frame is read.
    pub width: Option<u32>,
    pub height: Option<u32>,
    /// Absent only for a recovered recording.
    pub duration_ms: Option<u64>,
    pub sound: Sound,
    /// Saved from a recording a crash cut short.
    pub recovered: bool,
    /// When an editor last saved over the file.
    pub edited: Option<i64>,
    /// The revision of its thumbnail, raised on every editor save.
    pub thumb_rev: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TextRead {
    pub characters: u32,
    pub lines: u32,
    /// Whether the full text is kept in `payloads\<id>.txt`.
    pub text_kept: bool,
    /// Kept text was asked for, but this one is past the cap and was left out.
    pub too_long: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Measure {
    pub mode: RulerMode,
    pub width: u32,
    pub height: u32,
    /// What was copied, one line of at most 128 characters.
    pub copied: String,
}

/// A file as it was when the entry last saw it: a file whose size or write
/// time differs is no longer the one captured.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileReference {
    pub path: PathBuf,
    pub size: u64,
    /// The last-write time as a FILETIME, 100 ns since 1601.
    pub written: u64,
    pub file_id: Option<FileId>,
    /// The serial of the volume it was on, on any file system: a card that
    /// keeps no file id is still told from another in the same drive.
    /// `None` when it was not read, as in an entry older than the field.
    pub volume: Option<u32>,
}

/// An NTFS file id: the volume serial and the 128-bit id on it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FileId {
    pub volume: u64,
    pub id: [u8; 16],
}

/// A clipboard-only image beside the store, `payloads\<id>.png`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Payload {
    Kept { bytes: u64 },
    /// Dropped by the payload cap: the entry stays, its image is gone.
    Dropped,
}

/// What a recording's sound was taken from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sound {
    None,
    System,
    Microphone,
    Both,
}

pub(super) const ENTRY_KINDS: [(EntryKind, &str); 4] = [
    (EntryKind::Screenshot, "screenshot"),
    (EntryKind::Recording, "recording"),
    (EntryKind::Text, "text"),
    (EntryKind::Measure, "measure"),
];
pub(super) const SOUNDS: [(Sound, &str); 4] =
    [(Sound::None, "none"), (Sound::System, "system"), (Sound::Microphone, "microphone"), (Sound::Both, "both")];
pub(super) const CAPTURE_MODES: [CaptureMode; 5] =
    [CaptureMode::Region, CaptureMode::Window, CaptureMode::Screen, CaptureMode::AllScreens, CaptureMode::Text];
pub(super) const RULER_MODES: [RulerMode; 3] = [RulerMode::Spacing, RulerMode::Line, RulerMode::Box];

impl HistoryEntry {
    pub fn kind(&self) -> EntryKind {
        match self.body {
            EntryBody::Screenshot(_) => EntryKind::Screenshot,
            EntryBody::Recording(_) => EntryKind::Recording,
            EntryBody::Text(_) => EntryKind::Text,
            EntryBody::Measure(_) => EntryKind::Measure,
        }
    }

    /// The size of the clipboard-only image it still keeps.
    pub fn kept_payload_bytes(&self) -> Option<u64> {
        match &self.body {
            EntryBody::Screenshot(Screenshot { payload: Some(Payload::Kept { bytes }), .. }) => Some(*bytes),
            _ => None,
        }
    }
}

impl EntryKind {
    /// The module whose store keeps it: a measure Hexspan's, the rest
    /// Hexsnap's.
    pub fn module(self) -> HistoryModule {
        match self {
            EntryKind::Measure => HistoryModule::Hexspan,
            EntryKind::Screenshot | EntryKind::Recording | EntryKind::Text => HistoryModule::Hexsnap,
        }
    }
}

impl Measure {
    /// A measure of `width` by `height` pixels in `mode` that copied
    /// `copied`, kept as one line.
    pub fn new(mode: RulerMode, (width, height): (u32, u32), copied: &str) -> Measure {
        Measure { mode, width, height, copied: one_line(copied) }
    }
}

impl TextRead {
    /// The entry for `text` read from the screen, and the text to keep
    /// beside it: kept only when `keep_text` is on and it fits the cap,
    /// never cut short. A text turned away by the cap is marked too long.
    pub fn of(text: &str, keep_text: bool) -> (TextRead, Option<&str>) {
        let fits = text.len() <= TEXT_KEPT_MOST_BYTES;
        let kept = (keep_text && fits).then_some(text);
        let count = |number: usize| u32::try_from(number).unwrap_or(u32::MAX);
        let read = TextRead {
            characters: count(text.chars().count()),
            lines: count(text.lines().count()),
            text_kept: kept.is_some(),
            too_long: keep_text && !fits,
        };
        (read, kept)
    }
}

/// `copied` as a measure keeps it: its first line, trimmed, at most 128
/// characters.
pub(super) fn one_line(copied: &str) -> String {
    let line = copied.lines().next().unwrap_or_default().trim();
    line.chars().take(COPIED_MOST_CHARACTERS).collect()
}

/// The token of `value` in `table`.
pub(super) fn token_of<Value: PartialEq + Copy>(table: &[(Value, &'static str)], value: Value) -> &'static str {
    table.iter().find(|(candidate, _)| *candidate == value).map_or("", |(_, token)| token)
}

/// The value `text` names in `table`, ignoring ASCII case.
pub(super) fn value_of<Value: Copy>(table: &[(Value, &'static str)], text: &str) -> Option<Value> {
    table.iter().find(|(_, token)| text.eq_ignore_ascii_case(token)).map(|(value, _)| *value)
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{COPIED_MOST_CHARACTERS, TEXT_KEPT_MOST_BYTES, TextRead, one_line};

    #[test]
    fn the_cap_counts_bytes_exactly_and_not_characters() {
        let edge = "a".repeat(TEXT_KEPT_MOST_BYTES);
        let (read, kept) = TextRead::of(&edge, true);
        assert!(read.text_kept && !read.too_long && kept.is_some(), "exactly the cap is kept");
        // Two bytes a character: under the cap in characters, over it in bytes.
        let wide = "\u{e9}".repeat(TEXT_KEPT_MOST_BYTES / 2 + 1);
        assert!(wide.chars().count() < TEXT_KEPT_MOST_BYTES && wide.len() > TEXT_KEPT_MOST_BYTES);
        let (read, kept) = TextRead::of(&wide, true);
        assert!(!read.text_kept && read.too_long && kept.is_none(), "too long by its bytes");
    }

    #[test]
    fn text_is_counted_always_and_kept_only_when_the_setting_says_so() {
        let text = "Invoice 2026-114\nTotal 1 420,00 EUR\nDue 30 days";
        let (read, kept) = TextRead::of(text, false);
        assert_eq!((read.characters, read.lines, read.text_kept), (47, 3, false));
        assert_eq!(kept, None, "nothing kept by default");
        let (read, kept) = TextRead::of(text, true);
        assert!(read.text_kept);
        assert_eq!(kept, Some(text), "kept whole when turned on");
        let long = "a".repeat(TEXT_KEPT_MOST_BYTES + 1);
        let (read, kept) = TextRead::of(&long, true);
        assert_eq!((read.text_kept, kept), (false, None), "too long is not kept, never cut short");
        assert_eq!(read.characters as usize, TEXT_KEPT_MOST_BYTES + 1);
        assert!(read.too_long, "and it says so");
        let (read, _) = TextRead::of(&long, false);
        assert!(!read.too_long, "with the setting off the setting is the reason");
        assert!(!TextRead::of(text, true).0.too_long && !TextRead::of(text, false).0.too_long);
    }

    #[test]
    fn a_copied_measure_keeps_one_trimmed_line_of_128_characters() {
        assert_eq!(one_line("  142 x 68 px \nsecond line"), "142 x 68 px");
        assert_eq!(one_line(""), "");
        assert_eq!(one_line(&"\u{e9}".repeat(200)).chars().count(), COPIED_MOST_CHARACTERS);
    }
}
