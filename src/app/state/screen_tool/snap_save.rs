//! Saving an encoded capture into a folder without ever losing or replacing
//! a file. The bytes go to a partial file first, created exclusively, synced
//! and read back, so nothing half written ever has a real name; the finished
//! file is then renamed to its name only while that name is free, and a taken
//! name gets a number. Free space is checked before anything is written. A
//! still's partial file left behind by a crash is swept on the next save into
//! the same folder once it is a day old; a recording's is never swept. The
//! folder is never created here: only the default folders are, by the
//! platform when it names them.

// -- Std Imports --
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

// -- Crate Imports --
use crate::config::write_once;
use crate::platform::{MoveRefused, rename_keeping_others};
use crate::screen_tools::{FileKind, MAXIMUM_SUFFIX, is_sweepable, numbered_name};

/// Room left on the volume beyond the file itself.
const SPACE_RESERVE: u64 = 1 << 20;

/// Why a capture was not saved.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::app::state) enum SaveFailure {
    /// The folder does not exist or is not a folder.
    NoFolder,
    /// The volume has less room than the file needs.
    NoSpace,
    /// Writing the partial file failed.
    Write(ErrorKind),
    /// Windows refused the rename, with its error code.
    Rename(u32),
    /// Every number up to the highest was taken.
    NamesTaken,
    /// The image could not be encoded, so there was nothing to save.
    NotEncoded,
}

/// Save `bytes` in `folder` as `stem`'s file of `kind`, and give its path.
/// `free` is the room on the folder's volume when known; `now` dates the
/// partial files the sweep considers.
pub(in crate::app::state) fn save_file(
    folder: &Path,
    stem: &str,
    kind: FileKind,
    bytes: &[u8],
    free: Option<u64>,
    now: SystemTime,
) -> Result<PathBuf, SaveFailure> {
    save_numbered(folder, stem, kind, bytes, free, now, MAXIMUM_SUFFIX)
}

fn save_numbered(
    folder: &Path,
    stem: &str,
    kind: FileKind,
    bytes: &[u8],
    free: Option<u64>,
    now: SystemTime,
    highest: u32,
) -> Result<PathBuf, SaveFailure> {
    has_room(folder, bytes, free)?;
    sweep_partials(folder, now);
    let partial = written_partial(folder, stem, kind, bytes, highest)?;
    for number in 1..=highest {
        let path = folder.join(numbered_name(stem, number, kind.extension()));
        match rename_keeping_others(&partial, &path) {
            Ok(()) => return Ok(path),
            Err(MoveRefused::NameTaken) => {}
            Err(MoveRefused::Failed(code)) => {
                let _ = std::fs::remove_file(&partial);
                return Err(SaveFailure::Rename(code));
            }
        }
    }
    let _ = std::fs::remove_file(&partial);
    Err(SaveFailure::NamesTaken)
}

/// Whether `folder` is a folder whose volume, with `free` room when known,
/// takes `bytes` and the reserve.
fn has_room(folder: &Path, bytes: &[u8], free: Option<u64>) -> Result<(), SaveFailure> {
    if !folder.is_dir() {
        return Err(SaveFailure::NoFolder);
    }
    let needed = (bytes.len() as u64).saturating_add(SPACE_RESERVE);
    if free.is_some_and(|free| free < needed) {
        return Err(SaveFailure::NoSpace);
    }
    Ok(())
}

/// A still's partial file holding `bytes` in `folder`, named after `stem`,
/// once the volume has room for it: the first half of a file that then
/// replaces another rather than taking a free name.
pub(in crate::app::state) fn partial_with_room(
    folder: &Path,
    stem: &str,
    bytes: &[u8],
    free: Option<u64>,
) -> Result<PathBuf, SaveFailure> {
    has_room(folder, bytes, free)?;
    written_partial(folder, stem, FileKind::Still, bytes, MAXIMUM_SUFFIX)
}

/// The partial file holding `bytes`, at the first partial name that is free:
/// one a crash left, or another save in the same second, keeps its own.
fn written_partial(folder: &Path, stem: &str, kind: FileKind, bytes: &[u8], highest: u32) -> Result<PathBuf, SaveFailure> {
    for number in 1..=highest {
        let path = folder.join(numbered_name(stem, number, kind.partial_extension()));
        match write_once(&path, bytes) {
            Ok(()) => return Ok(path),
            Err(error) if error.kind() == ErrorKind::AlreadyExists => {}
            Err(error) => return Err(SaveFailure::Write(error.kind())),
        }
    }
    Err(SaveFailure::NamesTaken)
}

/// Remove the still partial files in `folder` that are a day old or more by
/// their last write, and count them. Nothing else is touched: not a
/// recording's partial file, a finished file, a folder or a link.
pub(super) fn sweep_partials(folder: &Path, now: SystemTime) -> usize {
    let Ok(entries) = std::fs::read_dir(folder) else {
        return 0;
    };
    let mut removed = 0;
    for entry in entries.flatten() {
        let Ok(kind) = entry.file_type() else { continue };
        let name = entry.file_name();
        let age = entry.metadata().and_then(|meta| meta.modified()).ok().and_then(|written| now.duration_since(written).ok());
        let sweepable = kind.is_file() && name.to_str().zip(age).is_some_and(|(name, age)| is_sweepable(name, age));
        if sweepable && std::fs::remove_file(entry.path()).is_ok() {
            removed += 1;
        }
    }
    removed
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{SPACE_RESERVE, SaveFailure, save_file, save_numbered, sweep_partials};
    use crate::config::scratch::ScratchDirectory;
    use crate::screen_tools::FileKind;
    use std::time::{Duration, SystemTime};

    const STEM: &str = "Screenshot 2026-11-04 013000";

    fn names(scratch: &ScratchDirectory) -> Vec<String> {
        let mut found: Vec<String> = std::fs::read_dir(&scratch.path)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        found.sort();
        found
    }

    fn save(scratch: &ScratchDirectory, bytes: &[u8]) -> Result<std::path::PathBuf, SaveFailure> {
        save_file(&scratch.path, STEM, FileKind::Still, bytes, None, SystemTime::now())
    }

    fn age(path: &std::path::Path, by: Duration) {
        let file = std::fs::File::options().write(true).open(path).unwrap();
        file.set_modified(SystemTime::now() - by).unwrap();
    }

    #[test]
    fn a_save_leaves_the_finished_file_and_no_partial() {
        let scratch = ScratchDirectory::new("snap_save_plain");
        let path = save(&scratch, b"png bytes").expect("saved");
        assert_eq!(path, scratch.path.join(format!("{STEM}.png")));
        assert_eq!(std::fs::read(&path).unwrap(), b"png bytes");
        assert_eq!(names(&scratch), [format!("{STEM}.png")]);
    }

    #[test]
    fn a_taken_name_gets_a_number_and_the_file_there_is_never_replaced() {
        let scratch = ScratchDirectory::new("snap_save_taken");
        scratch.write(&format!("{STEM}.png"), b"kept");
        let second = save(&scratch, b"second").expect("saved with a number");
        let third = save(&scratch, b"third").expect("saved with the next number");
        assert_eq!(second, scratch.path.join(format!("{STEM} (2).png")));
        assert_eq!(third, scratch.path.join(format!("{STEM} (3).png")));
        assert_eq!(std::fs::read(scratch.path.join(format!("{STEM}.png"))).unwrap(), b"kept");
        assert_eq!(std::fs::read(&second).unwrap(), b"second");
        assert_eq!(names(&scratch).len(), 3, "no partial is left");
    }

    #[test]
    fn when_every_name_is_taken_nothing_is_replaced_and_no_partial_stays() {
        let scratch = ScratchDirectory::new("snap_save_all_taken");
        for number in ["", " (2)", " (3)"] {
            scratch.write(&format!("{STEM}{number}.png"), b"kept");
        }
        let refused = save_numbered(&scratch.path, STEM, FileKind::Still, b"new", None, SystemTime::now(), 3);
        assert_eq!(refused, Err(SaveFailure::NamesTaken));
        assert_eq!(names(&scratch).len(), 3);
        for name in names(&scratch) {
            assert_eq!(std::fs::read(scratch.path.join(name)).unwrap(), b"kept");
        }
    }

    #[test]
    fn a_partial_file_already_there_is_left_alone_and_the_new_one_takes_the_next_name() {
        let scratch = ScratchDirectory::new("snap_save_partial_taken");
        let leftover = scratch.write(&format!("{STEM}.hexsnap-partial"), b"someone else's");
        let path = save(&scratch, b"mine").expect("saved");
        assert_eq!(path, scratch.path.join(format!("{STEM}.png")));
        assert_eq!(std::fs::read(&leftover).unwrap(), b"someone else's");
        assert_eq!(names(&scratch), [format!("{STEM}.hexsnap-partial"), format!("{STEM}.png")]);
    }

    #[test]
    fn a_missing_folder_or_a_full_drive_writes_nothing() {
        let scratch = ScratchDirectory::new("snap_save_refused");
        let missing = scratch.path.join("missing");
        let gone = save_file(&missing, STEM, FileKind::Still, b"x", None, SystemTime::now());
        assert_eq!(gone, Err(SaveFailure::NoFolder));
        assert!(!missing.exists(), "a folder is never created here");
        let bytes = [0u8; 100];
        let short = Some(bytes.len() as u64 + SPACE_RESERVE - 1);
        let full = save_file(&scratch.path, STEM, FileKind::Still, &bytes, short, SystemTime::now());
        assert_eq!(full, Err(SaveFailure::NoSpace));
        assert!(names(&scratch).is_empty());
        let enough = Some(bytes.len() as u64 + SPACE_RESERVE);
        assert!(save_file(&scratch.path, STEM, FileKind::Still, &bytes, enough, SystemTime::now()).is_ok());
    }

    #[test]
    fn the_sweep_removes_only_still_partial_files_a_day_old() {
        let scratch = ScratchDirectory::new("snap_save_sweep");
        let old_partial = scratch.write("old.hexsnap-partial", b"x");
        let fresh_partial = scratch.write("fresh.hexsnap-partial", b"x");
        let old_recording = scratch.write("old.hexsnap-recording", b"x");
        let old_png = scratch.write("old.png", b"x");
        let old_video = scratch.write("old.mp4", b"x");
        std::fs::create_dir(scratch.path.join("folder.hexsnap-partial")).unwrap();
        let day = Duration::from_secs(24 * 60 * 60);
        for path in [&old_partial, &old_recording, &old_png, &old_video] {
            age(path, day * 3);
        }
        age(&fresh_partial, day - Duration::from_secs(600));
        assert_eq!(sweep_partials(&scratch.path, SystemTime::now()), 1);
        assert!(!old_partial.exists());
        for kept in [&fresh_partial, &old_recording, &old_png, &old_video, &scratch.path.join("folder.hexsnap-partial")] {
            assert!(kept.exists(), "{}", kept.display());
        }
        assert_eq!(sweep_partials(&scratch.path.join("missing"), SystemTime::now()), 0);
    }

    #[test]
    fn a_save_sweeps_the_old_leftovers_of_its_folder() {
        let scratch = ScratchDirectory::new("snap_save_sweeps");
        let leftover = scratch.write("crash.hexsnap-partial", b"x");
        age(&leftover, Duration::from_secs(3 * 24 * 60 * 60));
        save(&scratch, b"png").expect("saved");
        assert!(!leftover.exists());
    }
}
