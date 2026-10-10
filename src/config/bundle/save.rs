//! Writing a setup file to where the person chose, through the shipped save
//! sequence with no save point: the bytes on disk compared with those read
//! just before, a temporary file that must read back as the lines meant,
//! then the rename. Hexway's own files are never a setup file's place: not
//! one of its file names anywhere, the file `config.ini` is renamed to
//! included, and nothing inside its own folders.

// -- Std Imports --
use std::path::{Path, PathBuf};

// -- Crate Imports --
use super::BUNDLE_CAP;
use crate::config::paths::{CONFIG_FILE_NAME, SETTINGS_FILE_NAME};
use crate::config::settings::{
    SaveOutcome, SaveSnapshot, SettingsPaths, read_settings_bytes, save_without_save_points,
};

/// Hexway's own file names, never written as a setup file.
const OWN_FILES: [&str; 4] = [
    CONFIG_FILE_NAME,
    SETTINGS_FILE_NAME,
    "trust.ini",
    "state.ini",
];
/// The start of every name `config.ini` takes when it is handed over.
const HANDED_OVER: &str = "config.before-handover";

/// Why a setup file was not written.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BundleSaveFailed {
    /// The place is one of Hexway's own files or folders.
    HexwayOwn,
    TooLarge,
    /// The save sequence failed or was refused, with its words for stderr.
    Save(String),
}

/// Whether `path` lies inside `folder`, compared as Windows compares names.
fn inside(path: &Path, folder: &Path) -> bool {
    let folder = folder.to_string_lossy();
    let folder = folder.trim_end_matches(['\\', '/']);
    path.ancestors().skip(1).any(|ancestor| {
        let ancestor = ancestor.to_string_lossy();
        ancestor
            .trim_end_matches(['\\', '/'])
            .eq_ignore_ascii_case(folder)
    })
}

/// Write `text` as the setup file at `path`, every line ended by CRLF, never
/// as one of Hexway's own files nor inside `own_folders`.
pub fn save_bundle(
    path: &Path,
    text: &str,
    own_folders: &[PathBuf],
) -> Result<(), BundleSaveFailed> {
    let name = path
        .file_name()
        .map(|name| name.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();
    let own_name = OWN_FILES.contains(&name.as_str()) || name.starts_with(HANDED_OVER);
    if own_name || own_folders.iter().any(|folder| inside(path, folder)) {
        return Err(BundleSaveFailed::HexwayOwn);
    }
    let lines: Vec<String> = text.lines().map(str::to_owned).collect();
    let mut bytes = Vec::with_capacity(text.len() + lines.len());
    for line in &lines {
        bytes.extend_from_slice(line.as_bytes());
        bytes.extend_from_slice(b"\r\n");
    }
    if bytes.len() > BUNDLE_CAP {
        return Err(BundleSaveFailed::TooLarge);
    }
    let paths = SettingsPaths {
        settings_file: path.to_path_buf(),
        backup_directory: None,
    };
    for _ in 0..2 {
        let baseline =
            read_settings_bytes(path).map_err(|error| BundleSaveFailed::Save(error.to_string()))?;
        let snapshot = SaveSnapshot {
            revision: 0,
            bytes: bytes.clone(),
            lines: lines.clone(),
            baseline,
            pins: Vec::new(),
        };
        match save_without_save_points(&paths, &snapshot) {
            SaveOutcome::Saved { .. } => return Ok(()),
            SaveOutcome::ChangedOnDisk { .. } => continue,
            other => return Err(BundleSaveFailed::Save(format!("{other:?}"))),
        }
    }
    Err(BundleSaveFailed::Save("the file kept changing".to_owned()))
}
