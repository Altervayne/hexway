//! `%LOCALAPPDATA%\Hexway\update.ini`: what this PC remembers between checks.
//! It never roams and keeps no save point. A missing or damaged file, or a
//! value that does not read, counts as nothing remembered, and the next write
//! replaces it. Hexway and Setup both write it, each under the writer lock.

// -- Std Imports --
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

// -- Crate Imports --
use super::version::UpdateVersion;
use crate::config::decode::decode;
use crate::config::ini::parse;
use crate::config::paths::hexway_folder;
use crate::config::settings::{SaveOutcome, SaveSnapshot, SettingsPaths, read_settings_bytes, save_without_save_points};
use crate::config::state_file::{format_instant, parse_instant};
use crate::config::write_lock::WriteLock;

const UPDATE_FOLDER_NAME: &str = "update";
const UPDATE_FILE_NAME: &str = "update.ini";
const HEADER: &str = "; What Hexway remembers about looking for updates. Deleting it is harmless.";
const SECTION: &str = "update";
const KEY_LAST_SUCCESS: &str = "last_success";
const KEY_HIGHEST_SERIAL: &str = "highest_serial";
const KEY_SKIPPED: &str = "skipped";
const KEY_FROM: &str = "from";
const KEY_TO: &str = "to";

/// `%LOCALAPPDATA%\Hexway\update.ini`.
pub fn default_update_record_path() -> Option<PathBuf> {
    Some(hexway_folder("LOCALAPPDATA")?.join(UPDATE_FILE_NAME))
}

/// `%LOCALAPPDATA%\Hexway\update`: where a downloaded Setup waits to start.
pub fn default_update_folder() -> Option<PathBuf> {
    Some(hexway_folder("LOCALAPPDATA")?.join(UPDATE_FOLDER_NAME))
}

/// An update handed to Setup whose end has not been seen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UpdateUnderWay {
    pub from: UpdateVersion,
    pub to: UpdateVersion,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct UpdateRecord {
    /// When a check last succeeded, to the second.
    pub last_success: Option<SystemTime>,
    pub highest_serial: u64,
    /// The version no automatic check offers again.
    pub skipped: Option<UpdateVersion>,
    pub under_way: Option<UpdateUnderWay>,
}

impl UpdateRecord {
    /// Note a check that succeeded. The highest serial never goes down.
    pub fn note_success(&mut self, serial: u64, now: SystemTime) {
        self.last_success = Some(now);
        self.highest_serial = self.highest_serial.max(serial);
    }

    fn from_bytes(bytes: &[u8]) -> UpdateRecord {
        let Ok(text) = decode(bytes) else {
            return UpdateRecord::default();
        };
        let document = parse(&text, &mut Vec::new());
        let Some(section) = document.section(SECTION) else {
            return UpdateRecord::default();
        };
        let value = |key: &str| section.entry(key).map(|entry| entry.value.as_str());
        let version = |key: &str| value(key).and_then(UpdateVersion::parse);
        UpdateRecord {
            last_success: value(KEY_LAST_SUCCESS)
                .and_then(parse_instant)
                .and_then(|seconds| u64::try_from(seconds).ok())
                .map(|seconds| UNIX_EPOCH + Duration::from_secs(seconds)),
            highest_serial: value(KEY_HIGHEST_SERIAL).and_then(|serial| serial.parse().ok()).unwrap_or(0),
            skipped: version(KEY_SKIPPED),
            under_way: version(KEY_FROM).zip(version(KEY_TO)).map(|(from, to)| UpdateUnderWay { from, to }),
        }
    }

    fn lines(&self) -> Vec<String> {
        let last_success = self
            .last_success
            .and_then(|at| at.duration_since(UNIX_EPOCH).ok())
            .and_then(|since| format_instant(i64::try_from(since.as_secs()).ok()?));
        let entries = [
            (KEY_LAST_SUCCESS, last_success),
            (KEY_HIGHEST_SERIAL, Some(self.highest_serial.to_string())),
            (KEY_SKIPPED, self.skipped.map(|version| version.to_string())),
            (KEY_FROM, self.under_way.map(|under_way| under_way.from.to_string())),
            (KEY_TO, self.under_way.map(|under_way| under_way.to.to_string())),
        ];
        let mut lines = vec![HEADER.to_owned(), format!("[{SECTION}]")];
        lines.extend(entries.into_iter().filter_map(|(key, value)| Some(format!("{key} = {}", value?))));
        lines
    }
}

/// Read `update.ini`. A missing or unreadable file holds nothing.
pub fn load_update_record(path: Option<&Path>) -> UpdateRecord {
    match path.map(read_settings_bytes) {
        Some(Ok(Some(bytes))) => UpdateRecord::from_bytes(&bytes),
        _ => UpdateRecord::default(),
    }
}

/// Apply `change` to the `update.ini` at `path` and save it. It fails at once,
/// nothing written, while another writer holds the file.
pub fn change_update_record(path: &Path, change: impl FnOnce(&mut UpdateRecord)) -> Result<(), String> {
    let _lock = WriteLock::take(path).map_err(|refused| refused.to_string())?;
    let baseline = read_settings_bytes(path).map_err(|error| error.to_string())?;
    let mut record = baseline.as_deref().map(UpdateRecord::from_bytes).unwrap_or_default();
    change(&mut record);
    let lines = record.lines();
    let bytes = lines.iter().flat_map(|line| [line.as_str(), "\r\n"]).collect::<String>().into_bytes();
    let snapshot = SaveSnapshot { revision: 0, bytes, lines, baseline, pins: Vec::new() };
    let paths = SettingsPaths { settings_file: path.to_path_buf(), backup_directory: None };
    match save_without_save_points(&paths, &snapshot) {
        SaveOutcome::Saved { .. } => Ok(()),
        outcome => Err(format!("update.ini was not saved: {outcome:?}")),
    }
}

/// Offer `version` to the person no more, unless they ask.
pub fn skip_update_version(path: &Path, version: UpdateVersion) -> Result<(), String> {
    change_update_record(path, |record| record.skipped = Some(version))
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{
        UpdateRecord, UpdateUnderWay, change_update_record, default_update_folder, default_update_record_path,
        load_update_record, skip_update_version,
    };
    use crate::config::scratch::ScratchDirectory;
    use crate::config::update::UpdateVersion;
    use std::time::{Duration, UNIX_EPOCH};

    #[test]
    fn what_is_written_reads_back_and_the_serial_never_goes_down() {
        let scratch = ScratchDirectory::new("update_record_round_trip");
        let path = scratch.path.join("Hexway").join("update.ini");
        assert_eq!(load_update_record(Some(&path)), UpdateRecord::default());
        let version = |text| UpdateVersion::parse(text).unwrap();
        let now = UNIX_EPOCH + Duration::from_secs(1_800_000_000);
        let under_way = UpdateUnderWay { from: version("1.4.0"), to: version("1.4.1") };
        change_update_record(&path, |record| {
            record.note_success(9, now);
            record.under_way = Some(under_way);
        })
        .unwrap();
        change_update_record(&path, |record| record.note_success(3, now)).unwrap();
        skip_update_version(&path, version("1.4.1")).unwrap();
        let expected = UpdateRecord {
            last_success: Some(now),
            highest_serial: 9,
            skipped: Some(version("1.4.1")),
            under_way: Some(under_way),
        };
        assert_eq!(load_update_record(Some(&path)), expected);
        change_update_record(&path, |record| record.under_way = None).unwrap();
        assert_eq!(load_update_record(Some(&path)).under_way, None);
    }

    #[test]
    fn the_record_is_update_ini() {
        // A path alone: nothing is read or written there.
        assert!(default_update_record_path().is_some_and(|path| path.ends_with("Hexway/update.ini")));
        assert!(default_update_folder().is_some_and(|path| path.ends_with("Hexway/update")));
    }

    #[test]
    fn a_damaged_file_counts_as_empty_and_is_replaced() {
        let scratch = ScratchDirectory::new("update_record_damaged");
        for bytes in [
            &b"\xff\xfe\x00"[..],
            b"not an ini",
            b"[update]\nlast_success = soon\nhighest_serial = -1\nskipped = 1.4\nfrom = 1.4.0\n",
        ] {
            let path = scratch.write("update.ini", bytes);
            assert_eq!(load_update_record(Some(&path)), UpdateRecord::default(), "{bytes:?}");
            skip_update_version(&path, UpdateVersion::parse("2.0.0").unwrap()).unwrap();
            assert!(load_update_record(Some(&path)).skipped.is_some(), "{bytes:?}");
        }
    }
}
