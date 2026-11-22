//! Trust: which records that run something the person has looked at and said
//! yes to on this machine. `%LOCALAPPDATA%\Hexway\trust.ini` holds one line per
//! record, its section name and the fingerprint of what it ran when trusted
//! (`fingerprint`), so any later change to what it runs makes it ask again.
//! The file is machine-local and read from nowhere else, so a copied,
//! roamed or imported `settings.ini` can never carry trust with it. Only the
//! person's explicit Trust writes it; it is saved through the shipped
//! sequence with no save point, since losing it costs a question again.

// Submodules.
mod fingerprint;
mod sha256;
#[cfg(test)]
mod trust_tests;

// -- Std Imports --
use std::path::{Path, PathBuf};

// -- Crate Imports --
use super::decode::{DecodedLine, TextEncoding, decode};
use super::ini::parse;
use super::settings::{
    LineEditor, SaveOutcome, SaveSnapshot, SettingsPaths, StoreOperation, read_settings_bytes,
    save_without_save_points,
};

pub(crate) use sha256::sha256_hex;
pub(in crate::config) use fingerprint::{
    canonical_text, fingerprint_of, ran_fingerprint, resolved_open_text, resolved_step_text,
    resolved_text,
};

const TRUST_FILE_NAME: &str = "trust.ini";
const SECTION_TRUST: &str = "trust";

/// The lines a fresh `trust.ini` starts from.
const FRESH_FILE_LINES: [&str; 3] = [
    "; Hexway trust on this PC: what you allowed to run. Never copied to another PC.",
    "",
    "[trust]",
];

// ##############
// # Trust file #
// ##############

/// The records trusted on this machine, with the fingerprint each was trusted
/// at.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TrustFile {
    entries: Vec<(String, String)>,
}

impl TrustFile {
    /// Whether `record` is trusted as it is now, with `fingerprint`.
    pub fn trusts(&self, record: &str, fingerprint: &str) -> bool {
        self.entries
            .iter()
            .any(|(name, trusted)| name.eq_ignore_ascii_case(record) && trusted == fingerprint)
    }

    /// Trust `record` at `fingerprint` from now on, replacing what it was
    /// trusted at before.
    pub fn trust(&mut self, record: &str, fingerprint: &str) {
        let record = record.to_ascii_lowercase();
        self.entries.retain(|(name, _)| *name != record);
        self.entries.push((record, fingerprint.to_owned()));
    }

    /// The record ids its entries name: a new record never takes one, so
    /// stale trust can never meet a new record by name.
    pub fn record_ids(&self) -> Vec<String> {
        self.entries
            .iter()
            .filter_map(|(name, _)| crate::config::start::id_part(name))
            .collect()
    }

    /// The trust a file's bytes hold. Problems are pushed as report lines.
    fn from_bytes(bytes: &[u8], problems: &mut Vec<String>) -> TrustFile {
        let Ok(text) = decode(bytes) else {
            problems.push("trust.ini cannot be read; everything asks first".to_owned());
            return TrustFile::default();
        };
        let document = parse(&text, &mut Vec::new());
        let mut trust = TrustFile::default();
        let Some(section) = document.section(SECTION_TRUST) else {
            return trust;
        };
        for entry in section.entries() {
            if is_fingerprint(&entry.value) {
                trust.trust(&entry.key, &entry.value);
            } else {
                problems.push(format!(
                    "trust.ini line {}: {} is not a fingerprint; {} asks first",
                    entry.line_number, entry.value, entry.key
                ));
            }
        }
        trust
    }
}

/// 64 lower-case hex characters.
fn is_fingerprint(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

// ###########
// # Loading #
// ###########

/// `%LOCALAPPDATA%\Hexway\trust.ini`, which never roams.
pub fn default_trust_path() -> Option<PathBuf> {
    Some(super::hexway_folder("LOCALAPPDATA")?.join(TRUST_FILE_NAME))
}

/// Read `trust.ini`. A missing file trusts nothing; an unreadable one trusts
/// nothing and is reported. Nothing is ever written here.
pub fn load_trust(path: Option<&Path>) -> TrustFile {
    let Some(path) = path else {
        return TrustFile::default();
    };
    let bytes = match read_settings_bytes(path) {
        Ok(Some(bytes)) => bytes,
        Ok(None) => return TrustFile::default(),
        Err(error) => {
            eprintln!("hexway: trust.ini cannot be read ({error}); everything asks first");
            return TrustFile::default();
        }
    };
    let mut problems = Vec::new();
    let trust = TrustFile::from_bytes(&bytes, &mut problems);
    for problem in problems {
        eprintln!("hexway: {problem}");
    }
    trust
}

// ##########
// # Saving #
// ##########

/// Why trust could not be saved. It still holds for the session.
#[derive(Debug)]
pub enum TrustSaveError {
    /// The file on disk does not decode, so it is never saved over.
    Unreadable,
    /// A fingerprint or record name cannot be written as a line.
    InvalidEntry,
    Failed(String),
}

impl std::fmt::Display for TrustSaveError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            TrustSaveError::Unreadable => {
                formatter.write_str("trust.ini cannot be read, so it is not saved over")
            }
            TrustSaveError::InvalidEntry => formatter.write_str("a trust entry cannot be written"),
            TrustSaveError::Failed(reason) => formatter.write_str(reason),
        }
    }
}

/// Add `trusted` (record, fingerprint) to the `trust.ini` at `path`: its own
/// lines are kept, each record's line is set, and the file goes through the
/// temporary file and read-back with no save point. A file changed between
/// the read and the save is read again once.
pub fn save_trust(path: &Path, trusted: &[(String, String)]) -> Result<(), TrustSaveError> {
    let paths = SettingsPaths {
        settings_file: path.to_path_buf(),
        backup_directory: None,
    };
    for _ in 0..2 {
        let current =
            read_settings_bytes(path).map_err(|error| TrustSaveError::Failed(error.to_string()))?;
        let snapshot = trust_snapshot(current, trusted)?;
        match save_without_save_points(&paths, &snapshot) {
            SaveOutcome::Saved { .. } => return Ok(()),
            SaveOutcome::ChangedOnDisk { .. } => continue,
            SaveOutcome::Refused(refused) => {
                return Err(TrustSaveError::Failed(format!("{refused:?}")));
            }
            SaveOutcome::Failed(failed) => {
                return Err(TrustSaveError::Failed(format!("{failed:?}")));
            }
        }
    }
    Err(TrustSaveError::Failed(
        "trust.ini kept changing while Hexway saved it".to_owned(),
    ))
}

/// The file `current` becomes with `trusted` set in its `[trust]` section.
fn trust_snapshot(
    current: Option<Vec<u8>>,
    trusted: &[(String, String)],
) -> Result<SaveSnapshot, TrustSaveError> {
    let (encoding, lines) = match &current {
        Some(bytes) => {
            let text = decode(bytes).map_err(|_| TrustSaveError::Unreadable)?;
            if text.lines.iter().any(|line| !line.is_valid()) {
                return Err(TrustSaveError::Unreadable);
            }
            (text.encoding, text.lines)
        }
        None => (
            TextEncoding::Utf8,
            FRESH_FILE_LINES
                .iter()
                .map(|line| DecodedLine::from_text((*line).to_owned()))
                .collect(),
        ),
    };
    let mut editor = LineEditor::new(encoding, lines);
    for (record, fingerprint) in trusted {
        if !is_fingerprint(fingerprint) {
            return Err(TrustSaveError::InvalidEntry);
        }
        let operation = StoreOperation::SetKey {
            section: SECTION_TRUST.to_owned(),
            key: record.to_ascii_lowercase(),
            value: fingerprint.clone(),
        };
        editor
            .apply(&operation)
            .map_err(|_| TrustSaveError::InvalidEntry)?;
    }
    let lines: Vec<String> = editor
        .into_lines()
        .into_iter()
        .map(|line| line.text)
        .collect();
    let mut bytes = Vec::new();
    for line in &lines {
        bytes.extend_from_slice(line.as_bytes());
        bytes.extend_from_slice(b"\r\n");
    }
    Ok(SaveSnapshot {
        revision: 0,
        bytes,
        lines,
        baseline: current,
        pins: Vec::new(),
    })
}
