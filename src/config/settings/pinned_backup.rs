//! Pinned save points: copies of `settings.ini` kept outside the rolling
//! rotation because of what was about to happen to it. Each is named
//! `settings-<UTC>-<reason>.ini`; the newest twenty are kept, and only files
//! of that exact shape are ever pruned, so a read-only one, a rolling save
//! point or anything else in the folder is never touched.

// -- Std Imports --
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

// -- Crate Imports --
use super::backup::{newest_rolling_backup, parse_utc_stamp, utc_stamp, write_save_point};
use super::save::{SettingsPaths, read_settings_bytes};

const PINNED_PREFIX: &str = "settings-";
const PINNED_SUFFIX: &str = ".ini";

/// How many pinned save points are kept.
const KEPT_PINNED_COUNT: usize = 20;

/// Whether a pruning failure was already said: it is said once a run.
static PRUNE_FAILURE_SAID: AtomicBool = AtomicBool::new(false);

// ##########
// # Reason #
// ##########

/// Why a save point is pinned.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BackupPin {
    /// The save resets Start's layout.
    BeforeReset,
    /// The save removes ten records or more.
    LargeDelete,
    /// The file was deleted under Hexway: the copy holds what it held.
    Removed,
    /// The file loaded empty: the copy is the newest rolling save point, the
    /// last one that held anything.
    BeforeEmpty,
    /// The save takes `config.ini`'s settings over, or imports a setup.
    BeforeHandover,
    BeforeImport,
    /// A newer Hexway is about to be installed over this one.
    BeforeUpgrade,
    /// An older Hexway is about to be installed over this one.
    BeforeDowngrade,
    /// Stored pins and tiles are about to be pointed at the apps that run
    /// their programs: the copy holds their old targets.
    BeforeMigration,
}

impl BackupPin {
    const ALL: [BackupPin; 9] = [
        BackupPin::BeforeReset,
        BackupPin::LargeDelete,
        BackupPin::Removed,
        BackupPin::BeforeEmpty,
        BackupPin::BeforeHandover,
        BackupPin::BeforeImport,
        BackupPin::BeforeUpgrade,
        BackupPin::BeforeDowngrade,
        BackupPin::BeforeMigration,
    ];

    /// The reason as a file name carries it.
    pub fn token(self) -> &'static str {
        match self {
            BackupPin::BeforeReset => "before-reset",
            BackupPin::LargeDelete => "large-delete",
            BackupPin::Removed => "removed",
            BackupPin::BeforeEmpty => "before-empty",
            BackupPin::BeforeHandover => "before-handover",
            BackupPin::BeforeImport => "before-import",
            BackupPin::BeforeUpgrade => "before-upgrade",
            BackupPin::BeforeDowngrade => "before-downgrade",
            BackupPin::BeforeMigration => "before-migration",
        }
    }
}

// ###########
// # Writing #
// ###########

/// The name of a pinned save point for a moment and a reason.
pub fn pinned_backup_name(seconds_since_epoch: u64, pin: BackupPin) -> String {
    format!(
        "{PINNED_PREFIX}{}-{}{PINNED_SUFFIX}",
        utc_stamp(seconds_since_epoch),
        pin.token()
    )
}

/// Write `bytes` as a pinned save point for `pin`, then prune the pinned ones
/// to the newest twenty. A name already taken this second is left alone.
/// Returns the path written.
pub(super) fn keep_pinned_backup(
    bytes: &[u8],
    backup_directory: &Path,
    now_seconds: u64,
    pin: BackupPin,
) -> io::Result<PathBuf> {
    std::fs::create_dir_all(backup_directory)?;
    let target = backup_directory.join(pinned_backup_name(now_seconds, pin));
    if !target.exists() {
        write_save_point(&target, bytes)?;
    }
    // The copy is kept whatever pruning meets: an old one that cannot go
    // never costs the save.
    if let Err(error) = prune_pinned(backup_directory, &target) {
        if !PRUNE_FAILURE_SAID.swap(true, Ordering::Relaxed) {
            eprintln!("hexway: old pinned save points could not be pruned: {error}");
        }
    }
    Ok(target)
}

/// Keep the newest pinned save points, never the one just written. Every
/// old one is tried; the first failure is returned.
fn prune_pinned(backup_directory: &Path, just_written: &Path) -> io::Result<()> {
    let mut pinned: Vec<(u64, PathBuf)> = Vec::new();
    for entry in std::fs::read_dir(backup_directory)? {
        let entry = entry?;
        let metadata = match entry.metadata() {
            Ok(metadata) => metadata,
            Err(error) if error.kind() == io::ErrorKind::NotFound => continue,
            Err(error) => return Err(error),
        };
        if !metadata.is_file() || metadata.permissions().readonly() {
            continue;
        }
        let name = entry.file_name().to_string_lossy().into_owned();
        if let Some(seconds) = parse_pinned_name(&name) {
            if entry.path() != just_written {
                pinned.push((seconds, entry.path()));
            }
        }
    }
    pinned.sort_by_key(|(seconds, _)| std::cmp::Reverse(*seconds));
    let mut failure = None;
    for (_, path) in pinned.iter().skip(KEPT_PINNED_COUNT - 1) {
        if let Err(error) = std::fs::remove_file(path) {
            failure.get_or_insert(error);
        }
    }
    failure.map_or(Ok(()), Err)
}

/// The moment a pinned save point's name stands for, or `None` for any other
/// name.
fn parse_pinned_name(name: &str) -> Option<u64> {
    let rest = name
        .strip_prefix(PINNED_PREFIX)?
        .strip_suffix(PINNED_SUFFIX)?;
    let (stamp, reason) = rest.split_once('-')?;
    BackupPin::ALL
        .iter()
        .any(|pin| pin.token() == reason)
        .then(|| parse_utc_stamp(stamp))
        .flatten()
}

/// The save points taken before a version change, the newest first.
pub(super) fn newest_before_a_version(paths: &SettingsPaths) -> io::Result<Vec<PathBuf>> {
    let Some(folder) = &paths.backup_directory else {
        return Ok(Vec::new());
    };
    let mut found = Vec::new();
    for entry in std::fs::read_dir(folder)? {
        let entry = entry?;
        let name = entry.file_name().to_string_lossy().into_owned();
        let changes = [BackupPin::BeforeUpgrade, BackupPin::BeforeDowngrade];
        if changes.iter().any(|pin| name.ends_with(&format!("-{}{PINNED_SUFFIX}", pin.token()))) {
            found.extend(parse_pinned_name(&name).map(|seconds| (seconds, entry.path())));
        }
    }
    found.sort_by_key(|(seconds, _)| std::cmp::Reverse(*seconds));
    Ok(found.into_iter().map(|(_, path)| path).collect())
}

/// Take the pinned save points a save carries: a copy of the file it replaces
/// before a reset or a large removal, and the newest rolling save point when
/// the file loaded empty at startup, with nothing of it read before. Taken before the rolling save point, so
/// the newest one is still the last that held anything.
pub(super) fn take_pinned_backups(
    replaced: &[u8],
    backup_directory: &Path,
    now_seconds: u64,
    pins: &[BackupPin],
) -> io::Result<()> {
    for pin in pins {
        match pin {
            BackupPin::BeforeReset
            | BackupPin::LargeDelete
            | BackupPin::Removed
            | BackupPin::BeforeHandover
            | BackupPin::BeforeImport
            | BackupPin::BeforeUpgrade
            | BackupPin::BeforeDowngrade
            | BackupPin::BeforeMigration => {
                keep_pinned_backup(replaced, backup_directory, now_seconds, *pin)?;
            }
            BackupPin::BeforeEmpty => {
                if let Some(newest) = newest_rolling_backup(backup_directory)? {
                    let bytes = std::fs::read(newest)?;
                    keep_pinned_backup(&bytes, backup_directory, now_seconds, *pin)?;
                }
            }
        }
    }
    Ok(())
}

/// Keep the last bytes Hexway loaded or wrote of a `settings.ini` deleted or
/// emptied under it as a pinned save point for `pin`, at once. Returns the
/// file written.
pub fn keep_copy(
    paths: &SettingsPaths,
    bytes: &[u8],
    pin: BackupPin,
    now: SystemTime,
) -> io::Result<PathBuf> {
    let Some(backup_directory) = &paths.backup_directory else {
        return Err(io::Error::new(
            ErrorKind::NotFound,
            "there is no folder for save points",
        ));
    };
    let now_seconds = now
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_secs());
    keep_pinned_backup(bytes, backup_directory, now_seconds, pin)
}

/// Which way an install changes Hexway's version.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VersionChange {
    Upgrade,
    Downgrade,
}

/// Pin `settings.ini` as it is on disk before an install changes Hexway's
/// version: its bytes copied unread, whatever they hold. `None` when there
/// is no `settings.ini` to keep. A failure is the install's reason to stop.
pub fn pin_before_version_change(
    paths: &SettingsPaths,
    change: VersionChange,
    now: SystemTime,
) -> io::Result<Option<PathBuf>> {
    let Some(bytes) = read_settings_bytes(&paths.settings_file)? else {
        return Ok(None);
    };
    let pin = match change {
        VersionChange::Upgrade => BackupPin::BeforeUpgrade,
        VersionChange::Downgrade => BackupPin::BeforeDowngrade,
    };
    keep_copy(paths, &bytes, pin, now).map(Some)
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{
        BackupPin, KEPT_PINNED_COUNT, keep_pinned_backup, parse_pinned_name, pinned_backup_name,
    };
    use crate::config::scratch::ScratchDirectory;

    // 2026-10-06T12:00:00Z.
    const NOON: u64 = 1_791_288_000;

    #[test]
    fn a_pinned_name_carries_its_moment_and_reason_and_nothing_else_parses() {
        let name = pinned_backup_name(NOON, BackupPin::BeforeReset);
        assert_eq!(name, "settings-20261006T120000Z-before-reset.ini");
        assert_eq!(parse_pinned_name(&name), Some(NOON));
        for other in [
            "settings-20261006T120000Z.ini",
            "settings-20261006T120000Z-mine.ini",
            "settings-20261006T120000Z-removed.ini.bak",
        ] {
            assert_eq!(parse_pinned_name(other), None, "{other}");
        }
    }

    #[test]
    fn pinned_save_points_keep_the_newest_twenty_and_spare_every_other_file() {
        let scratch = ScratchDirectory::new("pinned_prune");
        let backups = scratch.path.join("backups");
        std::fs::create_dir_all(&backups).unwrap();
        std::fs::write(backups.join("settings-20261006T120000Z.ini"), b"rolling").unwrap();
        std::fs::write(backups.join("notes.txt"), b"mine").unwrap();

        for index in 0..25 {
            keep_pinned_backup(b"layout", &backups, NOON + index, BackupPin::LargeDelete).unwrap();
        }
        let pinned = std::fs::read_dir(&backups)
            .unwrap()
            .filter(|entry| {
                let name = entry
                    .as_ref()
                    .unwrap()
                    .file_name()
                    .to_string_lossy()
                    .into_owned();
                name.ends_with("-large-delete.ini")
            })
            .count();
        assert_eq!(pinned, KEPT_PINNED_COUNT);
        assert!(backups.join("settings-20261006T120000Z.ini").exists());
        assert!(backups.join("notes.txt").exists());
        assert!(
            backups
                .join(pinned_backup_name(NOON + 24, BackupPin::LargeDelete))
                .exists()
        );
        assert!(
            !backups
                .join(pinned_backup_name(NOON, BackupPin::LargeDelete))
                .exists()
        );
    }

    #[test]
    fn a_version_change_pins_the_file_as_it_is_named_by_direction_and_nothing_when_absent() {
        use super::{SettingsPaths, VersionChange, pin_before_version_change};
        use std::time::{Duration, UNIX_EPOCH};
        let scratch = ScratchDirectory::new("pinned_version_change");
        let backups = scratch.path.join("backups");
        let paths = SettingsPaths {
            settings_file: scratch.path.join("settings.ini"),
            backup_directory: Some(backups.clone()),
        };
        let now = UNIX_EPOCH + Duration::from_secs(NOON);
        assert_eq!(pin_before_version_change(&paths, VersionChange::Upgrade, now).unwrap(), None);
        assert!(!backups.exists(), "no settings.ini, nothing written");
        let bytes = b"\xFF\xFEnot even text";
        std::fs::write(&paths.settings_file, bytes).unwrap();
        let upgrade = pin_before_version_change(&paths, VersionChange::Upgrade, now).unwrap().unwrap();
        assert_eq!(upgrade, backups.join("settings-20261006T120000Z-before-upgrade.ini"));
        assert_eq!(std::fs::read(&upgrade).unwrap(), bytes, "copied unread");
        let later = now + Duration::from_secs(1);
        let downgrade = pin_before_version_change(&paths, VersionChange::Downgrade, later).unwrap().unwrap();
        assert_eq!(downgrade, backups.join("settings-20261006T120001Z-before-downgrade.ini"));
        let no_folder = SettingsPaths { backup_directory: None, ..paths };
        let refused = pin_before_version_change(&no_folder, VersionChange::Upgrade, now);
        assert!(refused.is_err(), "a pin that cannot be kept stops the install");
    }

    #[test]
    fn the_twenty_pin_pruning_counts_the_version_change_and_migration_pins() {
        let scratch = ScratchDirectory::new("pinned_version_prune");
        let backups = scratch.path.join("backups");
        for pin in [BackupPin::BeforeUpgrade, BackupPin::BeforeDowngrade, BackupPin::BeforeMigration] {
            let name = pinned_backup_name(NOON, pin);
            assert_eq!(parse_pinned_name(&name), Some(NOON), "{name}");
        }
        for index in 0..15 {
            keep_pinned_backup(b"old", &backups, NOON + index, BackupPin::BeforeUpgrade).unwrap();
        }
        for index in 15..25 {
            keep_pinned_backup(b"new", &backups, NOON + index, BackupPin::LargeDelete).unwrap();
        }
        let left = std::fs::read_dir(&backups).unwrap().count();
        assert_eq!(left, KEPT_PINNED_COUNT);
        assert!(!backups.join(pinned_backup_name(NOON, BackupPin::BeforeUpgrade)).exists());
        assert!(backups.join(pinned_backup_name(NOON + 5, BackupPin::BeforeUpgrade)).exists());
    }

    #[test]
    fn a_read_only_pinned_save_point_is_never_pruned() {
        let scratch = ScratchDirectory::new("pinned_read_only");
        let backups = scratch.path.join("backups");
        std::fs::create_dir_all(&backups).unwrap();
        let oldest = backups.join(pinned_backup_name(NOON, BackupPin::LargeDelete));
        std::fs::write(&oldest, b"kept by hand").unwrap();
        let mut permissions = std::fs::metadata(&oldest).unwrap().permissions();
        permissions.set_readonly(true);
        std::fs::set_permissions(&oldest, permissions).unwrap();
        for index in 1..25 {
            keep_pinned_backup(b"layout", &backups, NOON + index, BackupPin::LargeDelete).unwrap();
        }
        let survived = oldest.exists();
        // Writable again, as any other save point, so the folder can go.
        let newest = backups.join(pinned_backup_name(NOON + 24, BackupPin::LargeDelete));
        let writable = std::fs::metadata(newest).unwrap().permissions();
        std::fs::set_permissions(&oldest, writable).unwrap();
        assert!(survived, "a read-only save point is left alone");
    }

    #[test]
    fn a_save_point_that_cannot_be_pruned_never_costs_the_new_one() {
        use std::os::windows::fs::OpenOptionsExt;
        let scratch = ScratchDirectory::new("pinned_prune_failure");
        let backups = scratch.path.join("backups");
        std::fs::create_dir_all(&backups).unwrap();
        for index in 0..20 {
            keep_pinned_backup(b"layout", &backups, NOON + index, BackupPin::LargeDelete).unwrap();
        }
        let oldest = backups.join(pinned_backup_name(NOON, BackupPin::LargeDelete));
        // Opened without sharing: it cannot be removed while the handle lives.
        let held = std::fs::OpenOptions::new()
            .read(true)
            .share_mode(0)
            .open(&oldest)
            .unwrap();
        let kept = keep_pinned_backup(b"newest", &backups, NOON + 40, BackupPin::LargeDelete);
        drop(held);
        let written = kept.expect("the new save point is kept");
        assert_eq!(std::fs::read(written).unwrap(), b"newest");
    }
}
