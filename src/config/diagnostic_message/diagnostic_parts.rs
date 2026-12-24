//! The parts a loader problem's text is built from: what the records of a
//! misplaced section's part are called, the person's own spelling echoed back
//! cut short, what becomes of the part of a file Hexway does not use, a
//! consequence worded for its file, and why an accent is refused.

// -- Std Imports --
use std::fmt::{self, Display, Formatter};

// -- Crate Imports --
use crate::config::diagnostic::{AccentRefusal, Consequence, FilePolicy};
use crate::config::records::{RecordPart, record_class_of};

// The longest name, key, or value echoed into a message, in characters.
const MAXIMUM_ECHOED_CHARACTERS: usize = 40;

// ############
// # Messages #
// ############

/// What the records of a misplaced section's part are called.
pub(super) fn record_part_noun(name: &str) -> &'static str {
    match record_class_of(name).map(|class| class.part()) {
        Some(RecordPart::Bar) => "bar pins",
        Some(RecordPart::Screens) => "screens",
        Some(RecordPart::Hives) => "hives",
        Some(RecordPart::Look) => "presets",
        Some(RecordPart::Ring) => "quick ring",
        Some(RecordPart::Start) | None => "Start tiles",
    }
}

/// Text echoed from the file, cut to `MAXIMUM_ECHOED_CHARACTERS` on a char
/// boundary with `...` appended when longer.
pub(super) struct Echoed<'a>(pub(super) &'a str);

impl Display for Echoed<'_> {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self.0.char_indices().nth(MAXIMUM_ECHOED_CHARACTERS) {
            Some((cut_index, _)) => write!(formatter, "{}...", &self.0[..cut_index]),
            None => formatter.write_str(self.0),
        }
    }
}

impl FilePolicy {
    /// What happens to a part of the file Hexway does not use.
    pub(super) fn unused(self) -> &'static str {
        match self {
            FilePolicy::ConfigFile => "ignored",
            FilePolicy::SettingsFile => "not used (kept in the file)",
        }
    }
}

/// A consequence worded for its file.
pub(super) struct ConsequenceText<'a>(pub(super) &'a Consequence, pub(super) FilePolicy);

impl Display for ConsequenceText<'_> {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        let unused = self.1.unused();
        match self.0 {
            Consequence::Line => write!(formatter, "line {unused}"),
            Consequence::EnclosingSection { name, line_number } => write!(
                formatter,
                "section [{}] (line {line_number}) {unused}",
                Echoed(name)
            ),
            Consequence::OpenedSection => write!(formatter, "this section is {unused}"),
        }
    }
}

impl Display for AccentRefusal {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            AccentRefusal::TooFaint => "is too faint to read on the bar",
            AccentRefusal::NoReadableText => "leaves no readable text colour on top of it",
            AccentRefusal::TooCloseToAlert => "is too close to the alert red",
        })
    }
}
