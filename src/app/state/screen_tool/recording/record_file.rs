//! The names a recording's file goes under. The recorder opens on the first
//! free partial name, created only while it is free; the finished file is
//! renamed to the first free real name, never replacing a file. A rename
//! refused because something still has the file open (an indexer, a virus
//! scanner) is tried again a few times before the partial is kept. A partial
//! that holds no frame is removed, and so is one the person discarded; one
//! discarded that cannot be removed is marked so no start saves it. Any
//! other is never removed here.

// -- Std Imports --
use std::path::{Path, PathBuf};
use std::time::Duration;

// -- Crate Imports --
use super::RecordingCause;
use super::record_run::RecordingHost;
use crate::platform::{MoveRefused, RecordingSetup, rename_keeping_others};
use crate::screen_tools::{FileKind, MAXIMUM_SUFFIX, numbered_name};

/// Windows' code for a file another program has open without sharing it,
/// as an hresult and as the error itself.
const SHARING_VIOLATION: u32 = 0x8007_0020;
const SHARING_VIOLATION_CODE: i32 = 32;

/// The extension of a discarded partial that could not be removed, and of
/// the empty file that marks one as discarded.
pub(super) const DISCARDED_EXTENSION: &str = "hexsnap-discarded";

/// How many times a held file's rename is tried, and the pause between.
const RENAME_TRIES: u32 = 5;
const RENAME_PAUSE: Duration = Duration::from_millis(200);

/// Open the recorder on the first free partial name: a partial a crash left,
/// or one another recording in the same second holds, keeps its own.
pub(super) fn open_partial<Host: RecordingHost>(
    host: &mut Host,
    folder: &Path,
    stem: &str,
    setup: &mut RecordingSetup,
) -> Result<Host::Engine, RecordingCause> {
    for number in 1..=MAXIMUM_SUFFIX {
        setup.partial = folder.join(numbered_name(stem, number, FileKind::Recording.partial_extension()));
        if setup.partial.symlink_metadata().is_ok() {
            continue;
        }
        match host.open(setup) {
            Ok(engine) => return Ok(engine),
            // Taken between the look and the create.
            Err(failure) if failure.is_name_taken() => {}
            Err(failure) => return Err(RecordingCause::Engine(failure)),
        }
    }
    Err(RecordingCause::NamesTaken)
}

/// Rename the finished `partial` to the first free real name, trying names
/// up to `highest`; it is never removed, whatever the rename says.
pub(super) fn rename_finished(partial: &Path, folder: &Path, stem: &str, highest: u32) -> Result<PathBuf, RecordingCause> {
    rename_finished_pausing(partial, folder, stem, highest, &mut || std::thread::sleep(RENAME_PAUSE))
}

/// `rename_finished`, with `pause` between two tries of a held file's rename.
pub(super) fn rename_finished_pausing(
    partial: &Path,
    folder: &Path,
    stem: &str,
    highest: u32,
    pause: &mut dyn FnMut(),
) -> Result<PathBuf, RecordingCause> {
    for number in 1..=highest {
        let path = folder.join(numbered_name(stem, number, FileKind::Recording.extension()));
        match rename_when_released(partial, &path, pause) {
            Ok(()) => return Ok(path),
            Err(MoveRefused::NameTaken) => {}
            Err(MoveRefused::Failed(code)) => return Err(RecordingCause::Rename(code)),
        }
    }
    Err(RecordingCause::NamesTaken)
}

/// Rename `from` to `to`, trying again while another program holds `from`.
fn rename_when_released(from: &Path, to: &Path, pause: &mut dyn FnMut()) -> Result<(), MoveRefused> {
    let mut tries = 1;
    loop {
        match rename_keeping_others(from, to) {
            Err(MoveRefused::Failed(SHARING_VIOLATION)) if tries < RENAME_TRIES => {
                tries += 1;
                pause();
            }
            moved => return moved,
        }
    }
}

/// Remove a partial that holds no frame, saying so when it cannot be.
pub(super) fn remove_empty_partial(partial: &Path) {
    if let Err(error) = std::fs::remove_file(partial) {
        eprintln!("hexway: an empty recording file could not be removed ({error})");
    }
}

/// Remove the partial of a recording the person discarded, trying again
/// while another program holds it, as a rename does. When it still cannot
/// be removed it is marked as discarded, so no later start saves it as a
/// video: renamed to its discarded name, else an empty file of that name
/// beside it. The cause says so, with where the file is now.
pub(super) fn remove_discarded_partial(partial: &Path) -> Result<(), (RecordingCause, PathBuf)> {
    let mut tries = 1;
    loop {
        match std::fs::remove_file(partial) {
            Ok(()) => return Ok(()),
            Err(error) if error.raw_os_error() == Some(SHARING_VIOLATION_CODE) && tries < RENAME_TRIES => {
                tries += 1;
                std::thread::sleep(RENAME_PAUSE);
            }
            Err(error) => {
                eprintln!("hexway: a discarded recording's file could not be removed ({error}); it is left in its folder");
                let code = error.raw_os_error().map_or(0, |code| 0x8007_0000 | (code as u32 & 0xFFFF));
                return Err((RecordingCause::NotRemoved(code), mark_discarded(partial)));
            }
        }
    }
}

/// The name a discarded partial is renamed to, or of the empty file that
/// marks it as discarded.
pub(super) fn discarded_name(partial: &Path) -> PathBuf {
    partial.with_extension(DISCARDED_EXTENSION)
}

/// Mark `partial` as discarded: renamed to its discarded name, else an
/// empty file of that name made beside it, never over another; where the
/// file is now.
fn mark_discarded(partial: &Path) -> PathBuf {
    let discarded = discarded_name(partial);
    if rename_keeping_others(partial, &discarded).is_ok() {
        return discarded;
    }
    match std::fs::OpenOptions::new().write(true).create_new(true).open(&discarded) {
        Ok(_) => {}
        // A file of that name marks it already.
        Err(_) if discarded.exists() => {}
        Err(error) => eprintln!("hexway: a discarded recording's file could not be marked as discarded ({error})"),
    }
    partial.to_path_buf()
}
