//! The program in the install folder: the new one staged in `.incoming`
//! beside the old, on the same volume, written in pieces so a stop is heard
//! between them, read back and checked; the swap, which keeps the old one in
//! `.previous` as a second name of the same file and then renames the new
//! one over it, so the folder never holds no program; its undo; and the
//! repair of what a run that died left. A staging folder that is a link is
//! never written into or followed. A step that fails says what Windows said
//! of it, for Setup's report.

// -- Std Imports --
use std::fmt::{self, Debug, Display, Formatter};
use std::fs::File;
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

// -- Crate Imports --
use super::facts::{INCOMING, PREVIOUS};
use super::steps::{StageFailure, SwapFailure};
use crate::app::uninstall::is_link;
use crate::config::{HEXWAY_PROGRAM, sha256_hex};

/// How much is written between two looks at a stop.
const PIECE: usize = 1 << 20;
/// How often and how long a refused rename is tried again: an antivirus
/// reading the new file holds it for a moment.
const RENAME_TRIES: u32 = 10;
const RENAME_PAUSE: Duration = Duration::from_millis(300);
/// Windows' "disk full" errors.
const DISK_FULL: [i32; 2] = [112, 39];
/// Windows' errors for a file another program holds: a sharing violation, a
/// lock violation, and a file open as a mapped section.
const HELD: [i32; 3] = [32, 33, 1224];

/// The program files of one install folder, and what the swap left.
pub(super) struct Staging {
    folder: PathBuf,
    /// The swap kept an old program in `.previous`.
    had_old: bool,
    /// The swap's undo did not land: the new program stays in place, and the
    /// old one's second name is the only copy of it left.
    stuck: bool,
}

/// A step that failed, and why.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct StagingError<F> {
    pub(super) failure: F,
    pub(super) cause: StagingCause,
}

/// Why a step failed.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum StagingCause {
    /// What Windows said.
    Windows(String),
    NoFolder,
    /// A staging folder is a link.
    Linked,
    Stopped,
    /// The staged program reads back as another: its hash, and the one it
    /// should have.
    ReadBack { found: String, wanted: String },
}

impl<F> StagingError<F> {
    fn new(failure: F, cause: StagingCause) -> StagingError<F> {
        StagingError { failure, cause }
    }
}

impl<F: Debug> Display for StagingError<F> {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        write!(formatter, "{:?}: ", self.failure)?;
        match &self.cause {
            StagingCause::Windows(said) => write!(formatter, "{said}"),
            StagingCause::NoFolder => write!(formatter, "the install folder is not there"),
            StagingCause::Linked => write!(formatter, "a staging folder is a link"),
            StagingCause::Stopped => write!(formatter, "the person stopped it"),
            StagingCause::ReadBack { found, wanted } => write!(formatter, "it reads back as {found}, not {wanted}"),
        }
    }
}

/// `failure`, with what Windows said of the error that caused it.
fn said_by_windows<F>(failure: F) -> impl FnOnce(std::io::Error) -> StagingError<F> {
    move |error| StagingError::new(failure, StagingCause::Windows(error.to_string()))
}

impl Staging {
    pub(super) fn new(folder: PathBuf) -> Staging {
        Staging { folder, had_old: false, stuck: false }
    }

    /// Whether the swap's undo did not land.
    pub(super) fn stuck(&self) -> bool {
        self.stuck
    }

    fn program(&self) -> PathBuf {
        self.folder.join(HEXWAY_PROGRAM)
    }

    fn incoming(&self) -> PathBuf {
        self.folder.join(INCOMING)
    }

    fn previous(&self) -> PathBuf {
        self.folder.join(PREVIOUS)
    }

    /// Write `bytes` as the staged program, saying how far it got and
    /// stopping when `stopped` says so; then read it back and check it
    /// hashes to `sha256`.
    pub(super) fn stage(
        &self,
        bytes: &[u8],
        sha256: &str,
        progress: &mut dyn FnMut(f32),
        stopped: &dyn Fn() -> bool,
    ) -> Result<(), StagingError<StageFailure>> {
        let incoming = self.incoming();
        // The run made and checked the folder already; it is never made here,
        // nor its parents.
        if !self.folder.is_dir() {
            return Err(StagingError::new(StageFailure::Other, StagingCause::NoFolder));
        }
        if std::fs::symlink_metadata(&incoming).is_ok_and(|metadata| is_link(&metadata)) {
            return Err(StagingError::new(StageFailure::Other, StagingCause::Linked));
        }
        std::fs::create_dir_all(&incoming).map_err(stage_failure)?;
        let staged = incoming.join(HEXWAY_PROGRAM);
        let mut file = File::create(&staged).map_err(stage_failure)?;
        for (index, piece) in bytes.chunks(PIECE).enumerate() {
            if stopped() {
                return Err(StagingError::new(StageFailure::Cancelled, StagingCause::Stopped));
            }
            file.write_all(piece).map_err(stage_failure)?;
            progress(((index + 1) * PIECE).min(bytes.len()) as f32 / bytes.len().max(1) as f32);
        }
        file.sync_all().map_err(stage_failure)?;
        drop(file);
        let written = read_with_retries(&staged).map_err(stage_failure)?;
        let found = sha256_hex(&written);
        if found != sha256 {
            let cause = StagingCause::ReadBack { found, wanted: sha256.to_owned() };
            return Err(StagingError::new(StageFailure::Other, cause));
        }
        Ok(())
    }

    /// Remove the staged program and its emptied folder.
    pub(super) fn unstage(&self) {
        let incoming = self.incoming();
        if std::fs::symlink_metadata(&incoming).is_ok_and(|metadata| is_link(&metadata)) {
            return;
        }
        let _ = std::fs::remove_file(incoming.join(HEXWAY_PROGRAM));
        // Never recursive: a folder still holding anything else stays.
        let _ = std::fs::remove_dir(&incoming);
    }

    /// Put the staged program in place. The old one, when there is one,
    /// keeps a second name in `.previous` first. Returns whether there was
    /// an old one.
    pub(super) fn swap(&mut self) -> Result<bool, StagingError<SwapFailure>> {
        self.had_old = self.swap_in()?;
        Ok(self.had_old)
    }

    fn swap_in(&self) -> Result<bool, StagingError<SwapFailure>> {
        let program = self.program();
        let had_old = program.exists();
        if had_old {
            let previous = self.previous();
            if std::fs::symlink_metadata(&previous).is_ok_and(|metadata| is_link(&metadata)) {
                return Err(StagingError::new(SwapFailure::Other, StagingCause::Linked));
            }
            std::fs::create_dir_all(&previous).map_err(said_by_windows(SwapFailure::Other))?;
            let kept = previous.join(HEXWAY_PROGRAM);
            let _ = std::fs::remove_file(&kept);
            std::fs::hard_link(&program, &kept).map_err(said_by_windows(SwapFailure::Other))?;
        }
        rename_with_retries(&self.incoming().join(HEXWAY_PROGRAM), &program)?;
        Ok(had_old)
    }

    /// Undo the swap: the old program back in place, or none when there was
    /// none. Returns what Windows said when the undo did not land, which
    /// leaves the staging stuck.
    pub(super) fn unswap(&mut self) -> Result<(), String> {
        let program = self.program();
        let undone = if self.had_old {
            rename_with_retries(&self.previous().join(HEXWAY_PROGRAM), &program).map_err(|error| error.to_string())
        } else {
            match std::fs::remove_file(&program) {
                Err(error) if error.kind() != ErrorKind::NotFound => Err(error.to_string()),
                _ => Ok(()),
            }
        };
        self.stuck |= undone.is_err();
        undone
    }

    /// Take away what a run that stops left of the staging: the staged
    /// program, and the old one's second name, unless the swap's undo did
    /// not land, which leaves that name the only copy of the old program.
    pub(super) fn undo_staging(&self) {
        if self.stuck {
            self.unstage();
        } else {
            self.repair();
        }
    }

    /// Repair what a run that died left: a staged program goes, and a kept
    /// old one goes when the program is in place, or comes back when it is
    /// not.
    pub(super) fn repair(&self) {
        self.unstage();
        let previous = self.previous();
        let Ok(metadata) = std::fs::symlink_metadata(&previous) else {
            return;
        };
        if is_link(&metadata) {
            return;
        }
        let kept = previous.join(HEXWAY_PROGRAM);
        if !self.program().exists() && kept.exists() {
            let _ = std::fs::rename(&kept, self.program());
        }
        self.clean_previous();
    }

    /// Remove the kept old program and its emptied folder, best effort.
    pub(super) fn clean_previous(&self) {
        let previous = self.previous();
        if std::fs::symlink_metadata(&previous).is_ok_and(|metadata| is_link(&metadata)) {
            return;
        }
        let _ = std::fs::remove_file(previous.join(HEXWAY_PROGRAM));
        let _ = std::fs::remove_dir(&previous);
    }
}

/// What a write's error means for the run.
fn stage_failure(error: std::io::Error) -> StagingError<StageFailure> {
    let full = error.kind() == ErrorKind::StorageFull || error.raw_os_error().is_some_and(|code| DISK_FULL.contains(&code));
    said_by_windows(if full { StageFailure::DiskFull } else { StageFailure::Other })(error)
}

/// Read `path`, trying again for a moment while another program holds it.
fn read_with_retries(path: &Path) -> std::io::Result<Vec<u8>> {
    let mut tries = 0;
    loop {
        match std::fs::read(path) {
            Err(error) if tries < RENAME_TRIES && held(&error) => {
                tries += 1;
                std::thread::sleep(RENAME_PAUSE);
            }
            read => return read,
        }
    }
}

/// Rename `from` over `to`, trying again for a moment while another program
/// holds either.
fn rename_with_retries(from: &Path, to: &Path) -> Result<(), StagingError<SwapFailure>> {
    let mut tries = 0;
    loop {
        match std::fs::rename(from, to) {
            Ok(()) => return Ok(()),
            Err(error) if held(&error) && tries < RENAME_TRIES => {
                tries += 1;
                std::thread::sleep(RENAME_PAUSE);
            }
            Err(error) if held(&error) => return Err(said_by_windows(SwapFailure::InUse)(error)),
            Err(error) => return Err(said_by_windows(SwapFailure::Other)(error)),
        }
    }
}

/// Whether `error` says another program holds the file: denied, a sharing
/// violation, a lock on part of it, or a mapping of it open.
fn held(error: &std::io::Error) -> bool {
    error.kind() == ErrorKind::PermissionDenied || error.raw_os_error().is_some_and(|code| HELD.contains(&code))
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{Staging, StagingCause, held};
    use crate::app::installer::steps::StageFailure;
    use crate::config::sha256_hex;
    use std::io::Error;

    #[test]
    fn a_file_another_program_holds_is_tried_again_and_other_errors_are_not() {
        for code in [5, 32, 33, 1224] {
            assert!(held(&Error::from_raw_os_error(code)), "error {code}");
        }
        for code in [2, 3, 112] {
            assert!(!held(&Error::from_raw_os_error(code)), "error {code}");
        }
    }

    #[test]
    fn an_undo_that_does_not_land_keeps_the_old_program_s_only_copy() {
        use std::os::windows::fs::OpenOptionsExt;
        let folder = scratch("stuck");
        std::fs::write(folder.join("hexway.exe"), b"old").expect("old program");
        let mut staging = Staging::new(folder.clone());
        staging.stage(b"new", &sha256_hex(b"new"), &mut |_| {}, &|| false).expect("staged");
        assert_eq!(staging.swap(), Ok(true));
        // Another program holds the new one, sharing nothing, past every retry.
        let held = std::fs::OpenOptions::new().read(true).share_mode(0).open(folder.join("hexway.exe")).expect("held");
        assert!(staging.unswap().is_err() && staging.stuck(), "the undo did not land");
        staging.undo_staging();
        drop(held);
        assert_eq!(std::fs::read(folder.join(".previous/hexway.exe")).expect("still kept"), b"old");
        assert_eq!(std::fs::read(folder.join("hexway.exe")).expect("in place"), b"new");
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn a_failed_swap_s_cleanup_takes_away_the_old_program_s_second_name() {
        let folder = scratch("failed_swap");
        std::fs::write(folder.join("hexway.exe"), b"old").expect("old program");
        std::fs::create_dir_all(folder.join(".previous")).expect("scratch");
        std::fs::hard_link(folder.join("hexway.exe"), folder.join(".previous/hexway.exe")).expect("kept");
        std::fs::create_dir_all(folder.join(".incoming")).expect("scratch");
        std::fs::write(folder.join(".incoming/hexway.exe"), b"new").expect("staged");
        Staging::new(folder.clone()).repair();
        assert_eq!(std::fs::read(folder.join("hexway.exe")).expect("kept in place"), b"old");
        assert!(!folder.join(".incoming").exists() && !folder.join(".previous").exists());
        let _ = std::fs::remove_dir_all(&folder);
    }

    fn scratch(name: &str) -> std::path::PathBuf {
        let folder = std::env::temp_dir().join(format!("hexway-staging-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).expect("scratch");
        folder
    }

    #[test]
    fn a_staged_program_swaps_in_keeping_the_old_and_the_undo_puts_it_back() {
        let folder = scratch("swap");
        std::fs::create_dir_all(&folder).expect("scratch");
        std::fs::write(folder.join("hexway.exe"), b"old").expect("old program");
        let mut staging = Staging::new(folder.clone());
        let new = vec![7u8; (1 << 20) + 5];
        let mut steps = Vec::new();
        staging.stage(&new, &sha256_hex(&new), &mut |fraction| steps.push(fraction), &|| false).expect("staged");
        assert_eq!(steps.last().copied(), Some(1.0), "the last piece reports the whole");
        assert!(steps.len() == 2, "{steps:?}");
        assert_eq!(staging.swap(), Ok(true));
        assert_eq!(std::fs::read(folder.join("hexway.exe")).expect("read"), new);
        assert_eq!(std::fs::read(folder.join(".previous/hexway.exe")).expect("kept"), b"old");
        staging.unswap().expect("the old program back");
        assert!(!staging.stuck());
        assert_eq!(std::fs::read(folder.join("hexway.exe")).expect("read"), b"old");
        staging.unstage();
        staging.clean_previous();
        assert!(!folder.join(".incoming").exists() && !folder.join(".previous").exists());
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn a_stop_or_a_bad_hash_stages_nothing_usable() {
        let folder = scratch("stop");
        let staging = Staging::new(folder.clone());
        let bytes = vec![1u8; 3 << 20];
        let stopped = staging.stage(&bytes, &sha256_hex(&bytes), &mut |_| {}, &|| true);
        assert_eq!(stopped.map_err(|error| error.failure), Err(StageFailure::Cancelled));
        let wrong = staging.stage(&bytes, &"0".repeat(64), &mut |_| {}, &|| false).expect_err("a wrong hash");
        assert_eq!(wrong.failure, StageFailure::Other, "what was written does not hash as it should");
        let read_back = StagingCause::ReadBack { found: sha256_hex(&bytes), wanted: "0".repeat(64) };
        assert_eq!(wrong.cause, read_back, "the report names both hashes");
        staging.unstage();
        assert!(!folder.join(".incoming").exists());
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn a_run_that_died_mid_swap_gets_its_program_back() {
        let folder = scratch("repair");
        std::fs::create_dir_all(folder.join(".previous")).expect("scratch");
        std::fs::create_dir_all(folder.join(".incoming")).expect("scratch");
        std::fs::write(folder.join(".previous/hexway.exe"), b"old").expect("kept");
        std::fs::write(folder.join(".incoming/hexway.exe"), b"half").expect("staged");
        Staging::new(folder.clone()).repair();
        assert_eq!(std::fs::read(folder.join("hexway.exe")).expect("back"), b"old");
        assert!(!folder.join(".incoming").exists() && !folder.join(".previous").exists());
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn a_fresh_install_has_no_old_program_and_its_undo_removes_the_new_one() {
        let folder = scratch("fresh");
        let mut staging = Staging::new(folder.clone());
        staging.stage(b"new", &sha256_hex(b"new"), &mut |_| {}, &|| false).expect("staged");
        assert_eq!(staging.swap(), Ok(false));
        staging.unswap().expect("the new program taken away");
        assert!(!folder.join("hexway.exe").exists());
        staging.unstage();
        let missing = folder.join("Missing").join("Hexway");
        let nowhere = Staging::new(missing.clone()).stage(b"new", &sha256_hex(b"new"), &mut |_| {}, &|| false);
        let nowhere = nowhere.map_err(|error| error.failure);
        assert_eq!(nowhere, Err(StageFailure::Other), "a folder the run did not make is never made here");
        assert!(!folder.join("Missing").exists());
        let _ = std::fs::remove_dir_all(&folder);
    }
}
