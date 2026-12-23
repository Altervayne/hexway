//! Why a side file is not saved, and what its headers say of it: a file is
//! saved only under its own header and a schema this build writes.

// -- Crate Imports --
use super::keys::KEY_SCHEMA;
use super::side_file::{HEXPICK_FILE, HEXSNAP_FILE};
use crate::config::ini::IniDocument;
use crate::config::record_span::RecordHealth;
use crate::config::write_lock::LockRefused;

/// The header of Hexway's own `settings.ini`.
const SECTION_HEXWAY: &str = "hexway";
// The only schema this build writes.
pub(super) const SUPPORTED_SCHEMA: &str = "1";
// What a faulted header reports as its schema.
const UNREADABLE_SCHEMA: &str = "unreadable";

// ############
// # Refusals #
// ############

/// Why a save is not attempted. The file on disk was not touched.
#[derive(Debug)]
pub enum HexpickRefused {
    FailedToLoad,
    NoSettingsPath,
    UndecodableLines { line: usize },
    /// The file has no header of its own, so it may be another program's.
    MissingHeader,
    /// The file carries `[hexway]`: Hexway's settings in Hexpick's folder.
    HexwayFile,
    /// Hexsnap's file carries `[hexpick]`: Hexpick's settings in Hexsnap's folder.
    HexpickFile,
    UnsupportedSchema { found: String },
    /// Another writer holds the lock, or it could not be taken.
    #[cfg_attr(not(test), expect(dead_code, reason = "the app saves through snapshots, whose lock outcome is `HexpickSave::Locked`"))]
    Locked(LockRefused),
}

impl std::fmt::Display for HexpickRefused {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            HexpickRefused::FailedToLoad => formatter.write_str("the file did not load"),
            HexpickRefused::NoSettingsPath => formatter.write_str("there is nowhere to save it"),
            HexpickRefused::UndecodableLines { line } => write!(formatter, "line {line} does not decode"),
            HexpickRefused::MissingHeader => formatter.write_str("the file has no header of its own"),
            HexpickRefused::HexwayFile => formatter.write_str("the file is Hexway's"),
            HexpickRefused::HexpickFile => formatter.write_str("the file is Hexpick's"),
            HexpickRefused::UnsupportedSchema { found } => write!(formatter, "schema {found} is not one this build writes"),
            HexpickRefused::Locked(refused) => refused.fmt(formatter),
        }
    }
}

/// What the header says of a file that may not be saved.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum HeaderFault {
    MissingHeader,
    HexwayFile,
    HexpickFile,
    UnsupportedSchema(String),
}

/// What keeps a file with a section or a key from being saved, by its
/// headers, its own being `own`. A header with no schema is schema 1.
pub(super) fn header_fault(document: &IniDocument, own: &str) -> Option<HeaderFault> {
    let named = |name: &str| document.spans().iter().any(|span| span.name.eq_ignore_ascii_case(name));
    if named(SECTION_HEXWAY) {
        return Some(HeaderFault::HexwayFile);
    }
    if own.eq_ignore_ascii_case(HEXSNAP_FILE.header) && named(HEXPICK_FILE.header) {
        return Some(HeaderFault::HexpickFile);
    }
    let header = document.spans().iter().find(|span| {
        span.name.eq_ignore_ascii_case(own) && span.health != RecordHealth::Duplicate
    });
    let Some(header) = header else {
        return Some(HeaderFault::MissingHeader);
    };
    if header.health == RecordHealth::Faulted {
        return Some(HeaderFault::UnsupportedSchema(UNREADABLE_SCHEMA.to_owned()));
    }
    let schema = document
        .section(own)?
        .entry(KEY_SCHEMA)
        .map(|entry| entry.value.as_str())
        .filter(|value| !value.is_empty())?;
    (schema != SUPPORTED_SCHEMA).then(|| HeaderFault::UnsupportedSchema(schema.to_owned()))
}
