//! `settings.ini` as it was before a version change, put back when Hexway goes
//! back to a version that cannot read what the newer one wrote. Settings that
//! version reads stay as they are, the person's changes since included. What
//! is replaced becomes a save point first, so nothing is ever lost by it.

// -- Std Imports --
use std::io;
use std::path::PathBuf;
use std::time::SystemTime;

// -- Crate Imports --
use super::backup::write_save_point;
use super::pinned_backup::{BackupPin, keep_copy, newest_before_a_version};
use super::save::{SettingsPaths, read_settings_bytes};
use super::section_class::SECTION_HEXWAY;
use super::store_view::KEY_SCHEMA;
use crate::config::decode::decode;
use crate::config::ini::parse;

/// Put the newest save point taken before a version change whose settings are
/// of `schema` back, when those on disk are of another. Returns the save
/// point used; `None` when the settings stay as they are.
pub fn restore_for_schema(paths: &SettingsPaths, schema: u32, now: SystemTime) -> io::Result<Option<PathBuf>> {
    let wanted = Some(schema.to_string());
    let Some(bytes) = read_settings_bytes(&paths.settings_file)? else {
        return Ok(None);
    };
    // A file nobody can read says nothing of its schema: it stays.
    let current = schema_of(&bytes);
    if current.is_none() || current == wanted {
        return Ok(None);
    }
    for save_point in newest_before_a_version(paths)? {
        let kept = std::fs::read(&save_point)?;
        if schema_of(&kept) == wanted {
            keep_copy(paths, &bytes, BackupPin::BeforeDowngrade, now)?;
            write_save_point(&paths.settings_file, &kept)?;
            return Ok(Some(save_point));
        }
    }
    let none = format!("no save point holds settings of schema {schema}");
    Err(io::Error::new(io::ErrorKind::NotFound, none))
}

/// The schema `bytes` declare, 1 when they declare none; `None` for bytes
/// that do not decode.
fn schema_of(bytes: &[u8]) -> Option<String> {
    let document = parse(&decode(bytes).ok()?, &mut Vec::new());
    let declared = document.section(SECTION_HEXWAY).and_then(|section| section.entry(KEY_SCHEMA));
    let declared = declared.map(|entry| entry.value.trim()).filter(|value| !value.is_empty());
    Some(declared.unwrap_or("1").to_owned())
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{SettingsPaths, restore_for_schema};
    use crate::config::scratch::ScratchDirectory;
    use crate::config::{VersionChange, pin_before_version_change};
    use std::time::{Duration, SystemTime, UNIX_EPOCH};

    fn at(seconds: u64) -> SystemTime {
        UNIX_EPOCH + Duration::from_secs(1_791_288_000 + seconds)
    }

    #[test]
    fn settings_go_back_only_when_the_version_put_back_cannot_read_them_and_nothing_is_lost() {
        let scratch = ScratchDirectory::new("restore_schema");
        let paths = SettingsPaths {
            settings_file: scratch.path.join("settings.ini"),
            backup_directory: Some(scratch.path.join("backups")),
        };
        let write = |text: &str| std::fs::write(&paths.settings_file, text).expect("scratch");
        let read = || std::fs::read_to_string(&paths.settings_file).expect("the settings");
        assert_eq!(restore_for_schema(&paths, 1, at(0)).expect("no file"), None);
        let old = "[hexway]\nschema = 1\n[bar]\nside = top\n";
        write(old);
        pin_before_version_change(&paths, VersionChange::Upgrade, at(1)).expect("pinned");
        let changed = "[hexway]\nschema = 1\n[bar]\nside = left\n";
        write(changed);
        assert_eq!(restore_for_schema(&paths, 1, at(2)).expect("read"), None);
        assert_eq!(read(), changed, "1 reads 1: the person's change stays");
        let newer = "[hexway]\nschema = 2\n[bar]\nside = left\n";
        write(newer);
        // A later save point of the newer schema is passed over.
        pin_before_version_change(&paths, VersionChange::Upgrade, at(3)).expect("pinned");
        let from = restore_for_schema(&paths, 1, at(4)).expect("restored").expect("a save point");
        assert_eq!((read().as_str(), std::fs::read_to_string(from).expect("kept").as_str()), (old, old));
        let kept = std::fs::read_dir(scratch.path.join("backups")).expect("backups").filter_map(Result::ok);
        let kept: Vec<_> = kept.filter(|entry| entry.file_name().to_string_lossy().contains("before-downgrade")).collect();
        assert_eq!(kept.len(), 1, "the newer settings are a save point now");
        assert_eq!(std::fs::read_to_string(kept[0].path()).expect("kept"), newer);
        assert!(restore_for_schema(&paths, 7, at(5)).is_err());
        assert_eq!(read(), old, "with none to put back, they stay");
    }
}
