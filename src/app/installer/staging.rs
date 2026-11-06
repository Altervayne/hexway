//! The programs in the install folder, as one set: the new ones staged in
//! `.incoming` beside the old, on the same volume, written in pieces so a
//! stop is heard between them, read back and checked; the swap, which keeps
//! each old one in `.previous` as a second name of the same file, then
//! renames the new one over it, so the folder never holds no program, and
//! takes away a module's program the person unticked, kept the same way; its
//! undo, which puts the whole set back, so a swap that fails part way leaves
//! every program as it was; and the repair of what a run that died left. A
//! staging folder that is a link is never written into or followed. A step
//! that fails says what Windows said of it, for Setup's report.

// -- Std Imports --
use std::fs::File;
use std::io::{ErrorKind, Write};
use std::path::PathBuf;

// -- Crate Imports --
use super::facts::{INCOMING, PREVIOUS};
use super::payload::PayloadProgram;
use super::staging_error::{
    StagingCause, StagingError, read_with_retries, remove_with_retries, rename_with_retries, said_by_windows,
    stage_failure,
};
use super::steps::{StageFailure, SwapFailure};
use crate::app::uninstall::is_link;
use crate::config::{HEXWAY_PROGRAM, MODULE_PROGRAMS, sha256_hex};

/// How much is written between two looks at a stop.
const PIECE: usize = 1 << 20;

/// What the swap did to one program, for its undo.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Swapped {
    /// The new one is in place; whether an old one is kept.
    Placed { name: &'static str, had_old: bool },
    /// The old one went, kept.
    Removed { name: &'static str },
}

/// The program files of one install folder, and what the swap left.
pub(super) struct Staging {
    folder: PathBuf,
    /// What the swap did, in order.
    swapped: Vec<Swapped>,
    /// The swap's undo did not land: a new program stays in place, and an
    /// old one's second name is the only copy of it left.
    stuck: bool,
}

/// Every program file a setup may stage, keep or take away.
fn program_names() -> impl Iterator<Item = &'static str> {
    std::iter::once(HEXWAY_PROGRAM).chain(MODULE_PROGRAMS.iter().map(|module| module.file))
}

impl Staging {
    pub(super) fn new(folder: PathBuf) -> Staging {
        Staging { folder, swapped: Vec::new(), stuck: false }
    }

    /// Whether the swap's undo did not land.
    pub(super) fn stuck(&self) -> bool {
        self.stuck
    }

    fn incoming(&self) -> PathBuf {
        self.folder.join(INCOMING)
    }

    fn previous(&self) -> PathBuf {
        self.folder.join(PREVIOUS)
    }

    /// Write `programs` as the staged set, saying how far it got over all of
    /// them and stopping when `stopped` says so; then read each back and
    /// check it hashes to its SHA-256.
    pub(super) fn stage(
        &self,
        programs: &[&PayloadProgram],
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
        let total = programs.iter().map(|program| program.bytes.len()).sum::<usize>().max(1);
        let mut written = 0;
        for program in programs {
            let staged = incoming.join(program.name);
            let mut file = File::create(&staged).map_err(stage_failure)?;
            for piece in program.bytes.chunks(PIECE) {
                if stopped() {
                    return Err(StagingError::new(StageFailure::Cancelled, StagingCause::Stopped));
                }
                file.write_all(piece).map_err(stage_failure)?;
                written += piece.len();
                progress(written as f32 / total as f32);
            }
            file.sync_all().map_err(stage_failure)?;
            drop(file);
            let found = sha256_hex(&read_with_retries(&staged).map_err(stage_failure)?);
            if found != program.sha256 {
                let cause = StagingCause::ReadBack { found, wanted: program.sha256.to_owned() };
                return Err(StagingError::new(StageFailure::Other, cause));
            }
        }
        Ok(())
    }

    /// Remove the staged programs and their emptied folder.
    pub(super) fn unstage(&self) {
        let incoming = self.incoming();
        if std::fs::symlink_metadata(&incoming).is_ok_and(|metadata| is_link(&metadata)) {
            return;
        }
        for name in program_names() {
            let _ = std::fs::remove_file(incoming.join(name));
        }
        // Never recursive: a folder still holding anything else stays.
        let _ = std::fs::remove_dir(&incoming);
    }

    /// Put each staged program of `placed` in place, then take each of
    /// `removed` away; every old one keeps a second name in `.previous`
    /// first. A step that fails puts back what the steps before it did.
    pub(super) fn swap(
        &mut self,
        placed: &[&'static str],
        removed: &[&'static str],
    ) -> Result<(), StagingError<SwapFailure>> {
        let steps = placed.iter().map(|name| (*name, true)).chain(removed.iter().map(|name| (*name, false)));
        for (name, place) in steps {
            let done = if place { self.place(name) } else { self.take_away(name) };
            match done {
                Ok(Some(swapped)) => self.swapped.push(swapped),
                Ok(None) => {}
                Err(error) => {
                    // What did not land leaves the staging stuck, said in
                    // the report by the undo's caller.
                    let _ = self.unswap();
                    return Err(error);
                }
            }
        }
        Ok(())
    }

    /// Keep the old program `name` in `.previous`, when there is one.
    /// Returns whether there was.
    fn keep_old(&self, name: &str) -> Result<bool, StagingError<SwapFailure>> {
        let program = self.folder.join(name);
        if !program.exists() {
            return Ok(false);
        }
        let previous = self.previous();
        if std::fs::symlink_metadata(&previous).is_ok_and(|metadata| is_link(&metadata)) {
            return Err(StagingError::new(SwapFailure::Other, StagingCause::Linked));
        }
        std::fs::create_dir_all(&previous).map_err(said_by_windows(SwapFailure::Other))?;
        let kept = previous.join(name);
        let _ = std::fs::remove_file(&kept);
        std::fs::hard_link(&program, &kept).map_err(said_by_windows(SwapFailure::Other))?;
        Ok(true)
    }

    fn place(&self, name: &'static str) -> Result<Option<Swapped>, StagingError<SwapFailure>> {
        let had_old = self.keep_old(name)?;
        rename_with_retries(&self.incoming().join(name), &self.folder.join(name))?;
        Ok(Some(Swapped::Placed { name, had_old }))
    }

    /// Take the program `name` away, kept; none there is nothing to do.
    fn take_away(&self, name: &'static str) -> Result<Option<Swapped>, StagingError<SwapFailure>> {
        if !self.keep_old(name)? {
            return Ok(None);
        }
        remove_with_retries(&self.folder.join(name))?;
        Ok(Some(Swapped::Removed { name }))
    }

    /// Undo the swap, the last step first: each old program back in place,
    /// a new one with none before taken away. Returns what Windows said when
    /// the undo did not land, which leaves the staging stuck.
    pub(super) fn unswap(&mut self) -> Result<(), String> {
        let mut said = Ok(());
        while let Some(swapped) = self.swapped.pop() {
            let undone = match swapped {
                Swapped::Placed { name, had_old: false } => match std::fs::remove_file(self.folder.join(name)) {
                    Err(error) if error.kind() != ErrorKind::NotFound => Err(error.to_string()),
                    _ => Ok(()),
                },
                Swapped::Placed { name, .. } | Swapped::Removed { name } => {
                    let back = rename_with_retries(&self.previous().join(name), &self.folder.join(name));
                    back.map_err(|error| error.to_string())
                }
            };
            if undone.is_err() {
                self.stuck = true;
                said = said.and(undone);
            }
        }
        said
    }

    /// Take away what a run that stops left of the staging: the staged
    /// programs, and the old ones' second names, unless the swap's undo did
    /// not land, which leaves those names the only copies of the old ones.
    pub(super) fn undo_staging(&self) {
        if self.stuck {
            self.unstage();
        } else {
            self.repair();
        }
    }

    /// Repair what a run that died left: staged programs go, and each kept
    /// old one goes when its program is in place, or comes back when it is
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
        for name in program_names() {
            let (kept, program) = (previous.join(name), self.folder.join(name));
            if !program.exists() && kept.exists() {
                let _ = std::fs::rename(&kept, program);
            }
        }
        self.clean_previous();
    }

    /// Remove the kept old programs and their emptied folder, best effort.
    pub(super) fn clean_previous(&self) {
        let previous = self.previous();
        if std::fs::symlink_metadata(&previous).is_ok_and(|metadata| is_link(&metadata)) {
            return;
        }
        for name in program_names() {
            let _ = std::fs::remove_file(previous.join(name));
        }
        let _ = std::fs::remove_dir(&previous);
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{Staging, StagingCause};
    use crate::app::installer::payload::PayloadProgram;
    use crate::app::installer::steps::{StageFailure, SwapFailure};
    use crate::config::sha256_hex;
    use std::path::Path;

    /// A carried program `name` holding `bytes`, whole.
    fn program(name: &'static str, bytes: &[u8]) -> &'static PayloadProgram {
        let bytes: &'static [u8] = Box::leak(bytes.to_vec().into_boxed_slice());
        let sha256 = Box::leak(sha256_hex(bytes).into_boxed_str());
        Box::leak(Box::new(PayloadProgram { name, bytes, sha256, version: "1.1.0" }))
    }

    fn stage(staging: &Staging, programs: &[&PayloadProgram]) {
        staging.stage(programs, &mut |_| {}, &|| false).expect("staged");
    }

    fn read(path: &Path) -> Vec<u8> {
        std::fs::read(path).unwrap_or_default()
    }

    #[test]
    fn an_undo_that_does_not_land_keeps_the_old_program_s_only_copy() {
        use std::os::windows::fs::OpenOptionsExt;
        let folder = scratch("stuck");
        std::fs::write(folder.join("hexway.exe"), b"old").expect("old program");
        let mut staging = Staging::new(folder.clone());
        stage(&staging, &[program("hexway.exe", b"new")]);
        assert_eq!(staging.swap(&["hexway.exe"], &[]), Ok(()));
        // Another program holds the new one, sharing nothing, past every retry.
        let held = std::fs::OpenOptions::new().read(true).share_mode(0).open(folder.join("hexway.exe")).expect("held");
        assert!(staging.unswap().is_err() && staging.stuck(), "the undo did not land");
        staging.undo_staging();
        drop(held);
        assert_eq!(read(&folder.join(".previous/hexway.exe")), b"old", "still kept");
        assert_eq!(read(&folder.join("hexway.exe")), b"new", "in place");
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
        assert_eq!(read(&folder.join("hexway.exe")), b"old", "kept in place");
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
        std::fs::write(folder.join("hexway.exe"), b"old").expect("old program");
        let mut staging = Staging::new(folder.clone());
        let new = vec![7u8; (1 << 20) + 5];
        let mut steps = Vec::new();
        staging.stage(&[program("hexway.exe", &new)], &mut |fraction| steps.push(fraction), &|| false).expect("staged");
        assert_eq!(steps.last().copied(), Some(1.0), "the last piece reports the whole");
        assert!(steps.len() == 2, "{steps:?}");
        assert_eq!(staging.swap(&["hexway.exe"], &[]), Ok(()));
        assert_eq!(read(&folder.join("hexway.exe")), new);
        assert_eq!(read(&folder.join(".previous/hexway.exe")), b"old");
        staging.unswap().expect("the old program back");
        assert!(!staging.stuck());
        assert_eq!(read(&folder.join("hexway.exe")), b"old");
        staging.unstage();
        staging.clean_previous();
        assert!(!folder.join(".incoming").exists() && !folder.join(".previous").exists());
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn two_programs_stage_swap_and_unswap_as_one_set() {
        let folder = scratch("two");
        std::fs::write(folder.join("hexway.exe"), b"old way").expect("old program");
        let mut staging = Staging::new(folder.clone());
        let mut steps = Vec::new();
        let set = [program("hexway.exe", b"new way"), program("hexpick.exe", b"new pick")];
        staging.stage(&set, &mut |fraction| steps.push(fraction), &|| false).expect("staged");
        assert_eq!(steps, [7.0 / 15.0, 1.0], "one fraction over both programs");
        assert_eq!(staging.swap(&["hexway.exe", "hexpick.exe"], &[]), Ok(()));
        assert_eq!((read(&folder.join("hexway.exe")), read(&folder.join("hexpick.exe"))), (b"new way".to_vec(), b"new pick".to_vec()));
        staging.unswap().expect("both undone");
        assert_eq!(read(&folder.join("hexway.exe")), b"old way");
        assert!(!folder.join("hexpick.exe").exists(), "it was not there before");
        staging.undo_staging();
        assert!(!folder.join(".incoming").exists() && !folder.join(".previous").exists());
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn a_failed_second_swap_rolls_back_the_first() {
        let folder = scratch("second_fails");
        std::fs::write(folder.join("hexway.exe"), b"old way").expect("old program");
        let mut staging = Staging::new(folder.clone());
        stage(&staging, &[program("hexway.exe", b"new way")]);
        // Hexpick's staged copy is missing, so its rename fails after
        // Hexway's landed.
        let failed = staging.swap(&["hexway.exe", "hexpick.exe"], &[]).expect_err("the second fails");
        assert_eq!(failed.failure, SwapFailure::Other);
        assert!(!staging.stuck());
        assert_eq!(read(&folder.join("hexway.exe")), b"old way", "the first put back");
        staging.undo_staging();
        assert!(!folder.join(".incoming").exists() && !folder.join(".previous").exists());
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn an_unticked_module_s_program_goes_kept_and_the_undo_brings_it_back() {
        let folder = scratch("removed");
        std::fs::write(folder.join("hexway.exe"), b"old way").expect("old program");
        std::fs::write(folder.join("hexpick.exe"), b"old pick").expect("old module");
        let mut staging = Staging::new(folder.clone());
        stage(&staging, &[program("hexway.exe", b"new way")]);
        assert_eq!(staging.swap(&["hexway.exe"], &["hexpick.exe"]), Ok(()));
        assert!(!folder.join("hexpick.exe").exists(), "the unticked module's program went");
        assert_eq!(read(&folder.join(".previous/hexpick.exe")), b"old pick", "kept until the run ends");
        staging.unswap().expect("undone");
        assert_eq!((read(&folder.join("hexway.exe")), read(&folder.join("hexpick.exe"))), (b"old way".to_vec(), b"old pick".to_vec()));
        assert_eq!(staging.swap(&[], &["hexpick.exe", "hexpick.exe"]), Ok(()), "one already gone is nothing to do");
        staging.clean_previous();
        assert!(!folder.join("hexpick.exe").exists() && !folder.join(".previous").exists());
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn a_stop_or_a_bad_hash_stages_nothing_usable() {
        let folder = scratch("stop");
        let staging = Staging::new(folder.clone());
        let bytes = vec![1u8; 3 << 20];
        let whole = program("hexway.exe", &bytes);
        let stopped = staging.stage(&[whole], &mut |_| {}, &|| true);
        assert_eq!(stopped.map_err(|error| error.failure), Err(StageFailure::Cancelled));
        let wrong = PayloadProgram { sha256: Box::leak("0".repeat(64).into_boxed_str()), ..*whole };
        let wrong = staging.stage(&[&wrong], &mut |_| {}, &|| false).expect_err("a wrong hash");
        assert_eq!(wrong.failure, StageFailure::Other, "what was written does not hash as it should");
        let read_back = StagingCause::ReadBack { found: sha256_hex(&bytes), wanted: "0".repeat(64) };
        assert_eq!(wrong.cause, read_back, "the report names both hashes");
        staging.unstage();
        assert!(!folder.join(".incoming").exists());
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn a_run_that_died_mid_swap_gets_its_programs_back() {
        let folder = scratch("repair");
        std::fs::create_dir_all(folder.join(".previous")).expect("scratch");
        std::fs::create_dir_all(folder.join(".incoming")).expect("scratch");
        std::fs::write(folder.join(".previous/hexway.exe"), b"old").expect("kept");
        std::fs::write(folder.join(".previous/hexpick.exe"), b"old pick").expect("kept");
        std::fs::write(folder.join(".incoming/hexway.exe"), b"half").expect("staged");
        std::fs::write(folder.join(".incoming/hexpick.exe"), b"half").expect("staged");
        Staging::new(folder.clone()).repair();
        assert_eq!(read(&folder.join("hexway.exe")), b"old");
        assert_eq!(read(&folder.join("hexpick.exe")), b"old pick");
        assert!(!folder.join(".incoming").exists() && !folder.join(".previous").exists());
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn a_fresh_install_has_no_old_program_and_its_undo_removes_the_new_one() {
        let folder = scratch("fresh");
        let mut staging = Staging::new(folder.clone());
        stage(&staging, &[program("hexway.exe", b"new")]);
        assert_eq!(staging.swap(&["hexway.exe"], &[]), Ok(()));
        staging.unswap().expect("the new program taken away");
        assert!(!folder.join("hexway.exe").exists());
        staging.unstage();
        let missing = folder.join("Missing").join("Hexway");
        let nowhere = Staging::new(missing.clone()).stage(&[program("hexway.exe", b"new")], &mut |_| {}, &|| false);
        let nowhere = nowhere.map_err(|error| error.failure);
        assert_eq!(nowhere, Err(StageFailure::Other), "a folder the run did not make is never made here");
        assert!(!folder.join("Missing").exists());
        let _ = std::fs::remove_dir_all(&folder);
    }
}
