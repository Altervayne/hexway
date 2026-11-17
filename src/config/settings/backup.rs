//! Rolling save points for `settings.ini`, kept in a per-machine folder. A save
//! copies the file it is about to replace when it is the first save of the
//! session or the newest save point is old enough, then keeps the newest few.
//! Only files with names of the exact save-point shape are ever pruned, so
//! nothing else in the folder is touched, and a read-only save point is pinned:
//! it is neither counted nor deleted. Names carry a UTC stamp from a hand-rolled civil-date
//! conversion, with the time passed in.

// -- Std Imports --
use std::io::{self, Write};
use std::path::Path;

// ###############
// # Save points #
// ###############

const BACKUP_PREFIX: &str = "settings-";
const BACKUP_SUFFIX: &str = ".ini";

/// How many save points are kept.
const KEPT_BACKUP_COUNT: usize = 10;

/// How old the newest save point must be before another is taken, in seconds.
const BACKUP_SPACING_SECONDS: u64 = 10 * 60;

const SECONDS_PER_DAY: u64 = 86_400;

/// Copy `current_file` into `backup_directory` when a save point is due, then
/// prune to `KEPT_BACKUP_COUNT`. A save point is due on the first save of the
/// session, when none exists, when the newest is old enough, and when the newest
/// is in the future (the clock moved back). A name already taken this second is
/// left alone rather than overwritten. Pruning orders the others by the stamp in
/// their names, newest first, and never removes the save point just written:
/// after the clock moved back it carries the oldest stamp of all.
pub(super) fn take_rolling_backup(
    current_file: &Path,
    backup_directory: &Path,
    now_seconds: u64,
    first_save_of_session: bool,
) -> io::Result<()> {
    std::fs::create_dir_all(backup_directory)?;
    let mut save_points = list_save_points(backup_directory)?;
    let mut written = false;
    let newest = save_points.iter().map(|(seconds, _)| *seconds).max();
    let is_due = first_save_of_session
        || newest.is_none_or(|newest| {
            newest > now_seconds || now_seconds - newest >= BACKUP_SPACING_SECONDS
        });
    if is_due {
        let name = backup_name(now_seconds);
        let target = backup_directory.join(&name);
        if !target.exists() {
            write_save_point(&target, &std::fs::read(current_file)?)?;
            written = true;
        }
    }

    save_points.sort_by_key(|(seconds, _)| std::cmp::Reverse(*seconds));
    let kept_others = KEPT_BACKUP_COUNT - usize::from(written);
    for (_, name) in save_points.iter().skip(kept_others) {
        std::fs::remove_file(backup_directory.join(name))?;
    }
    Ok(())
}

/// Write `bytes` as the save point at `target`: to `<target>.tmp` first,
/// created new, synced and read back, then renamed to its name, so a write
/// cut short never leaves a truncated save point under a valid name. A
/// temporary file a cut left there is replaced; one that fails is removed.
pub(super) fn write_save_point(target: &Path, bytes: &[u8]) -> io::Result<()> {
    let mut name = target.as_os_str().to_owned();
    name.push(".tmp");
    let temporary = std::path::PathBuf::from(name);
    match std::fs::remove_file(&temporary) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
        _ => {}
    }
    let written = write_temporary(&temporary, bytes).and_then(|()| std::fs::rename(&temporary, target));
    if written.is_err() {
        let _ = std::fs::remove_file(&temporary);
    }
    written
}

/// Write `bytes` into `temporary`, created new and synced; it must read back
/// as written.
fn write_temporary(temporary: &Path, bytes: &[u8]) -> io::Result<()> {
    let mut file = std::fs::OpenOptions::new().write(true).create_new(true).open(temporary)?;
    file.write_all(bytes).and_then(|()| file.sync_all())?;
    drop(file);
    if std::fs::read(temporary)? != bytes {
        return Err(io::Error::other("the save point did not read back as written"));
    }
    Ok(())
}

/// The newest rolling save point in the folder, if there is one.
pub(super) fn newest_rolling_backup(
    backup_directory: &Path,
) -> io::Result<Option<std::path::PathBuf>> {
    if !backup_directory.is_dir() {
        return Ok(None);
    }
    let newest = list_save_points(backup_directory)?
        .into_iter()
        .max_by_key(|(seconds, _)| *seconds);
    Ok(newest.map(|(_, name)| backup_directory.join(name)))
}

/// Every rolling save point in the folder, as its stamp in seconds and its file
/// name. A folder with a save point's name is not one, and a read-only save
/// point is pinned.
fn list_save_points(backup_directory: &Path) -> io::Result<Vec<(u64, String)>> {
    let mut save_points = Vec::new();
    for entry in std::fs::read_dir(backup_directory)? {
        let entry = entry?;
        // An entry removed since the listing is simply not there any more.
        let metadata = match entry.metadata() {
            Ok(metadata) => metadata,
            Err(error) if error.kind() == io::ErrorKind::NotFound => continue,
            Err(error) => return Err(error),
        };
        if !metadata.is_file() || metadata.permissions().readonly() {
            continue;
        }
        let name = entry.file_name().to_string_lossy().into_owned();
        if let Some(seconds) = parse_backup_name(&name) {
            save_points.push((seconds, name));
        }
    }
    Ok(save_points)
}

/// The save-point file name for a moment: `settings-YYYYMMDDTHHMMSSZ.ini`.
pub(super) fn backup_name(seconds_since_epoch: u64) -> String {
    format!(
        "{BACKUP_PREFIX}{}{BACKUP_SUFFIX}",
        utc_stamp(seconds_since_epoch)
    )
}

/// The moment a save-point name stands for, or `None` for any other name.
fn parse_backup_name(name: &str) -> Option<u64> {
    parse_utc_stamp(
        name.strip_prefix(BACKUP_PREFIX)?
            .strip_suffix(BACKUP_SUFFIX)?,
    )
}

/// The moment a `YYYYMMDDTHHMMSSZ` stamp stands for, or `None` for any other
/// text.
pub(super) fn parse_utc_stamp(stamp: &str) -> Option<u64> {
    let bytes = stamp.as_bytes();
    let is_stamp_shape = bytes.len() == 16
        && bytes[8] == b'T'
        && bytes[15] == b'Z'
        && bytes[..8]
            .iter()
            .chain(&bytes[9..15])
            .all(u8::is_ascii_digit);
    if !is_stamp_shape {
        return None;
    }
    let number = |range: std::ops::Range<usize>| stamp.get(range)?.parse::<u64>().ok();
    let (year, month, day) = (number(0..4)?, number(4..6)?, number(6..8)?);
    let (hour, minute, second) = (number(9..11)?, number(11..13)?, number(13..15)?);
    if !(1..=12).contains(&month)
        || !(1..=31).contains(&day)
        || hour > 23
        || minute > 59
        || second > 59
    {
        return None;
    }
    let days = days_from_civil(year as i64, month as u32, day as u32);
    let days = u64::try_from(days).ok()?;
    Some(days * SECONDS_PER_DAY + hour * 3600 + minute * 60 + second)
}

// ##############
// # UTC stamps #
// ##############

/// A moment as `YYYYMMDDTHHMMSSZ`, in UTC.
pub(super) fn utc_stamp(seconds_since_epoch: u64) -> String {
    let days = (seconds_since_epoch / SECONDS_PER_DAY) as i64;
    let second_of_day = seconds_since_epoch % SECONDS_PER_DAY;
    let (year, month, day) = civil_from_days(days);
    format!(
        "{year:04}{month:02}{day:02}T{:02}{:02}{:02}Z",
        second_of_day / 3600,
        second_of_day % 3600 / 60,
        second_of_day % 60
    )
}

/// The proleptic Gregorian date of a day count from 1970-01-01, by 400-year
/// eras of 146097 days.
fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let shifted = days + 719_468;
    let era = shifted.div_euclid(146_097);
    let day_of_era = shifted.rem_euclid(146_097);
    let year_of_era =
        (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    // Months count from March, so the leap day ends the year.
    let month_from_march = (5 * day_of_year + 2) / 153;
    let day = (day_of_year - (153 * month_from_march + 2) / 5 + 1) as u32;
    let month = if month_from_march < 10 {
        month_from_march + 3
    } else {
        month_from_march - 9
    } as u32;
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    (year, month, day)
}

/// The day count from 1970-01-01 of a proleptic Gregorian date; the inverse of
/// `civil_from_days`.
fn days_from_civil(year: i64, month: u32, day: u32) -> i64 {
    let year = year - i64::from(month <= 2);
    let era = year.div_euclid(400);
    let year_of_era = year.rem_euclid(400);
    let month_from_march = i64::from((month + 9) % 12);
    let day_of_year = (153 * month_from_march + 2) / 5 + i64::from(day) - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    era * 146_097 + day_of_era - 719_468
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{
        BACKUP_SPACING_SECONDS, KEPT_BACKUP_COUNT, backup_name, parse_backup_name,
        take_rolling_backup, utc_stamp, write_save_point,
    };
    use crate::config::scratch::ScratchDirectory;

    // 2026-10-06T12:00:00Z.
    const NOON: u64 = 1_791_288_000;

    #[test]
    fn a_save_point_lands_whole_under_its_name_through_a_temporary_file() {
        let scratch = ScratchDirectory::new("save_point_temporary");
        let target = scratch.path.join(backup_name(NOON));
        let temporary = scratch.path.join(format!("{}.tmp", backup_name(NOON)));
        // What a cut left: half a file, never under the save point's name.
        std::fs::write(&temporary, b"[hexway]\r\nsch").unwrap();
        assert_eq!(parse_backup_name(&format!("{}.tmp", backup_name(NOON))), None, "never taken for a save point");
        write_save_point(&target, b"[hexway]\r\nschema = 1\r\n").expect("written");
        assert_eq!(std::fs::read(&target).unwrap(), b"[hexway]\r\nschema = 1\r\n");
        assert!(!temporary.exists(), "the temporary file is gone");
        let missing = scratch.path.join("gone").join(backup_name(NOON));
        assert!(write_save_point(&missing, b"x").is_err());
        assert!(!scratch.path.join("gone").exists(), "nothing is made where it could not be written");
    }

    #[test]
    fn stamps_match_golden_dates() {
        assert_eq!(utc_stamp(0), "19700101T000000Z");
        assert_eq!(utc_stamp(951_782_400), "20000229T000000Z");
        assert_eq!(utc_stamp(NOON), "20261006T120000Z");
        assert_eq!(utc_stamp(4_107_542_400), "21000301T000000Z");
        assert_eq!(utc_stamp(4_107_542_399), "21000228T235959Z");
    }

    #[test]
    fn names_parse_back_to_their_moment_and_nothing_else_parses() {
        for seconds in [0, 951_782_400, NOON, 4_107_542_400] {
            assert_eq!(parse_backup_name(&backup_name(seconds)), Some(seconds));
        }
        for name in [
            "settings-20261006T120000Z.ini.bak",
            "settings-20261006T120000.ini",
            "settings-2026100xT120000Z.ini",
            "Settings-20261006T120000Z.ini",
            "settings-20261306T120000Z.ini",
            "notes.txt",
        ] {
            assert_eq!(parse_backup_name(name), None, "{name}");
        }
    }

    fn backup_names(scratch: &ScratchDirectory) -> Vec<String> {
        let mut names: Vec<String> = std::fs::read_dir(scratch.path.join("backups"))
            .unwrap()
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        names
    }

    #[test]
    fn save_points_are_spaced_kept_to_ten_and_never_prune_other_files() {
        let scratch = ScratchDirectory::new("backup_spacing");
        let current = scratch.write("settings.ini", b"[look]\r\n");
        let backups = scratch.path.join("backups");
        std::fs::create_dir_all(&backups).unwrap();
        std::fs::write(backups.join("notes.txt"), b"mine").unwrap();

        take_rolling_backup(&current, &backups, NOON, true).unwrap();
        take_rolling_backup(&current, &backups, NOON + 60, false).unwrap();
        assert_eq!(backup_names(&scratch).len(), 2, "one save point plus notes");

        take_rolling_backup(&current, &backups, NOON + 60, true).unwrap();
        assert_eq!(
            backup_names(&scratch).len(),
            3,
            "the first save of a session always backs up"
        );

        let mut now = NOON + 60;
        for _ in 0..12 {
            now += BACKUP_SPACING_SECONDS;
            take_rolling_backup(&current, &backups, now, false).unwrap();
        }
        let names = backup_names(&scratch);
        assert_eq!(names.len(), KEPT_BACKUP_COUNT + 1);
        assert!(names.contains(&"notes.txt".to_owned()));
        assert!(names.contains(&backup_name(now)));
    }

    #[test]
    fn pruning_removes_the_oldest_stamp_first() {
        let scratch = ScratchDirectory::new("backup_prune_oldest");
        let current = scratch.write("settings.ini", b"[look]\r\n");
        let backups = scratch.path.join("backups");
        std::fs::create_dir_all(&backups).unwrap();
        let stamps: Vec<u64> = (0..KEPT_BACKUP_COUNT as u64)
            .map(|index| NOON + index * BACKUP_SPACING_SECONDS)
            .collect();
        // Written newest first, so neither listing nor write order is the age.
        for stamp in stamps.iter().rev() {
            std::fs::write(backups.join(backup_name(*stamp)), b"old").unwrap();
        }
        let now = stamps[stamps.len() - 1] + BACKUP_SPACING_SECONDS;
        take_rolling_backup(&current, &backups, now, false).unwrap();
        assert!(!backups.join(backup_name(stamps[0])).exists());
        for stamp in &stamps[1..] {
            assert!(backups.join(backup_name(*stamp)).exists(), "{stamp}");
        }
        assert!(backups.join(backup_name(now)).exists());
    }

    #[test]
    fn a_clock_moved_back_takes_a_save_point() {
        let scratch = ScratchDirectory::new("backup_clock_back");
        let current = scratch.write("settings.ini", b"[look]\r\n");
        let backups = scratch.path.join("backups");
        take_rolling_backup(&current, &backups, NOON, true).unwrap();
        take_rolling_backup(&current, &backups, NOON - 3600, false).unwrap();
        assert_eq!(backup_names(&scratch).len(), 2);
    }
}
