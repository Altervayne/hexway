//! The ruler's keys moving into Hexspan's own `settings.ini`: they were kept
//! in Hexpick's file's `[ruler]` before Hexspan was a module of its own. When
//! Hexspan's file does not exist yet and Hexpick's has a `[ruler]` with keys,
//! every key line of it, one this build does not know included, is copied
//! into a new Hexspan file through the safe save, once: the file it makes is
//! the mark the copy happened, and a Hexspan file that exists, whoever made
//! it, always wins. The app runs the copy once per start, as it reads the
//! side files, and again before Hexspan's file is first written when that
//! copy failed, so the old keys are never lost to a new file.
//!
//! Hexpick's `[ruler]` is never touched, so an older Hexway still reads its
//! keys there. Two things follow, by design: deleting Hexspan's folder by
//! hand brings the old `[ruler]` back on the next start, and a change an
//! older build makes to Hexpick's `[ruler]` after the copy is not seen. A
//! later cleanup would remove that section once no supported Hexway reads
//! it, behind a save point of Hexpick's file.

// -- Std Imports --
use std::time::SystemTime;

// -- Crate Imports --
use super::keys::SECTION_RULER;
use super::save::{HexpickSave, save_hexpick_snapshot};
use super::side_file::{HEXPICK_FILE, HEXSPAN_FILE};
use super::store::HexpickStore;
use crate::config::decode::decode;
use crate::config::ini::parse;
use crate::config::settings::{SettingsPaths, StoreOperation, read_settings_bytes};

/// What the copy did.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RulerCopy {
    /// Hexspan's file exists: it wins, and nothing is copied.
    HexspanExists,
    /// Hexpick's file sets no ruler key, or there is no file or folder.
    NothingToCopy,
    Copied,
    /// Hexpick's file could not be read or decoded: nothing is copied.
    Unreadable(String),
    /// Hexspan's new file could not be saved.
    NotSaved(String),
}

/// Copy the ruler's keys from Hexpick's file at the first paths into a new
/// Hexspan file at the second, unless one exists. What does not read is
/// said on the error stream, with no path in it. `now` stamps the save.
pub fn copy_ruler_once(
    (hexpick, hexspan): (Option<&SettingsPaths>, Option<&SettingsPaths>),
    now: SystemTime,
) -> RulerCopy {
    let (Some(hexpick), Some(hexspan)) = (hexpick, hexspan) else {
        return RulerCopy::NothingToCopy;
    };
    if std::fs::symlink_metadata(&hexspan.settings_file).is_ok() {
        return RulerCopy::HexspanExists;
    }
    let operations = match ruler_operations(hexpick) {
        Ok(operations) if operations.is_empty() => return RulerCopy::NothingToCopy,
        Ok(operations) => operations,
        Err(reason) => {
            eprintln!("hexway: {} does not read ({reason}), so the ruler's keys were not copied", HEXPICK_FILE.reported);
            return RulerCopy::Unreadable(reason);
        }
    };
    let fresh = HexpickStore::empty(HEXSPAN_FILE, crate::config::settings::StoreSource::Absent);
    let store = match fresh.with_changes(&operations) {
        Ok((store, _)) => store,
        Err(refused) => return not_saved(format!("{refused:?}")),
    };
    // No baseline: a file that appeared meanwhile is never saved over.
    match save_hexpick_snapshot(hexspan, &store.snapshot(None, 0), now, true) {
        HexpickSave::Saved { .. } => RulerCopy::Copied,
        HexpickSave::ChangedOnDisk { .. } => RulerCopy::HexspanExists,
        refused => not_saved(format!("{refused:?}")),
    }
}

/// The copy was not saved, for `reason`: said on the error stream.
fn not_saved(reason: String) -> RulerCopy {
    eprintln!("hexway: the ruler's keys were not copied into {}: {reason}", HEXSPAN_FILE.reported);
    RulerCopy::NotSaved(reason)
}

/// The operations that set, in Hexspan's file, each key line of the
/// `[ruler]` of Hexpick's file at `paths`, as it is written there, in its
/// order; none when there is no file.
fn ruler_operations(paths: &SettingsPaths) -> Result<Vec<StoreOperation>, String> {
    let Some(bytes) = read_settings_bytes(&paths.settings_file).map_err(|error| error.to_string())? else {
        return Ok(Vec::new());
    };
    let text = decode(&bytes).map_err(|undecodable| undecodable.to_string())?;
    let document = parse(&text, &mut Vec::new());
    let Some(section) = document.section(SECTION_RULER) else {
        return Ok(Vec::new());
    };
    let set = section.entries().iter().map(|entry| StoreOperation::SetKey {
        section: SECTION_RULER.to_owned(),
        key: entry.key.clone(),
        value: entry.value.trim().to_owned(),
    });
    Ok(set.collect())
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{RulerCopy, copy_ruler_once};
    use crate::config::hexpick::side_file::{HEXSPAN_FILE, side_settings_paths};
    use crate::config::hexpick::{RulerMode, RulerUnit, read_side_settings};
    use crate::config::scratch::ScratchDirectory;
    use crate::config::settings::SettingsPaths;
    use std::time::SystemTime;

    fn paths(scratch: &ScratchDirectory, folder: &str) -> SettingsPaths {
        SettingsPaths {
            settings_file: scratch.path.join("Roaming").join(folder).join("settings.ini"),
            backup_directory: Some(scratch.path.join("Local").join(folder).join("backups")),
        }
    }

    fn write(paths: &SettingsPaths, bytes: &[u8]) {
        std::fs::create_dir_all(paths.settings_file.parent().unwrap()).unwrap();
        std::fs::write(&paths.settings_file, bytes).unwrap();
    }

    const HEXPICK: &str =
        "[hexpick]\r\nschema = 1\r\n[picker]\r\nzoom = 12\r\n[ruler]\r\nmode = box\r\nunit = dip\r\nlater_key = kept\r\n";

    #[test]
    fn the_ruler_s_keys_are_copied_once_and_hexpick_s_file_is_never_touched() {
        let scratch = ScratchDirectory::new("ruler_copy_once");
        let (hexpick, hexspan) = (paths(&scratch, "Hexpick"), paths(&scratch, "Hexspan"));
        write(&hexpick, HEXPICK.as_bytes());
        let now = SystemTime::now();
        assert_eq!(copy_ruler_once((Some(&hexpick), Some(&hexspan)), now), RulerCopy::Copied);
        let copied = read_side_settings(HEXSPAN_FILE, Some(&hexspan));
        assert_eq!((copied.ruler.mode, copied.ruler.unit), (RulerMode::Box, RulerUnit::Dip));
        let text = std::fs::read_to_string(&hexspan.settings_file).unwrap();
        assert!(text.contains("[hexspan]") && !text.contains("[picker]") && !text.contains("zoom"), "{text}");
        assert!(text.contains("later_key = kept"), "a key this build does not know is copied too: {text}");
        assert_eq!(std::fs::read_to_string(&hexpick.settings_file).unwrap(), HEXPICK, "never touched");
        // Hexspan's own change since, then another start: never copied twice.
        write(&hexspan, b"[hexspan]\r\nschema = 1\r\n[ruler]\r\nmode = line\r\n");
        assert_eq!(copy_ruler_once((Some(&hexpick), Some(&hexspan)), now), RulerCopy::HexspanExists);
        assert_eq!(read_side_settings(HEXSPAN_FILE, Some(&hexspan)).ruler.mode, RulerMode::Line, "Hexspan's file wins");
    }

    #[test]
    fn nothing_is_copied_over_an_existing_file_without_ruler_keys_or_from_a_damaged_file() {
        let scratch = ScratchDirectory::new("ruler_copy_never");
        let (hexpick, hexspan) = (paths(&scratch, "Hexpick"), paths(&scratch, "Hexspan"));
        let now = SystemTime::now();
        assert_eq!(copy_ruler_once((Some(&hexpick), Some(&hexspan)), now), RulerCopy::NothingToCopy, "no file");
        write(&hexpick, b"[hexpick]\r\nschema = 1\r\n[picker]\r\nzoom = 12\r\n");
        assert_eq!(copy_ruler_once((Some(&hexpick), Some(&hexspan)), now), RulerCopy::NothingToCopy, "no ruler");
        assert!(!hexspan.settings_file.exists(), "no empty Hexspan file is made");
        write(&hexpick, &[0xFF, 0xFE, 0x00, 0x00]);
        assert!(matches!(copy_ruler_once((Some(&hexpick), Some(&hexspan)), now), RulerCopy::Unreadable(_)));
        assert!(!hexspan.settings_file.exists(), "a damaged file copies nothing");
        write(&hexpick, HEXPICK.as_bytes());
        write(&hexspan, b"; my own notes\r\n");
        assert_eq!(copy_ruler_once((Some(&hexpick), Some(&hexspan)), now), RulerCopy::HexspanExists);
        assert_eq!(std::fs::read(&hexspan.settings_file).unwrap(), b"; my own notes\r\n", "never written over");
        assert_eq!(copy_ruler_once((None, Some(&hexspan)), now), RulerCopy::NothingToCopy);
        assert!(side_settings_paths(HEXSPAN_FILE).is_some(), "the real paths are only resolved here");
    }
}
