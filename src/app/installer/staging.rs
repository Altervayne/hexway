//! The programs and the licence files in the install folder, as one set: the
//! new ones staged in `.incoming` beside the old, on the same volume, written
//! in pieces so a stop is heard between them, read back and checked; the swap,
//! which keeps each old one in `.previous` as a second name of the same file, then
//! renames the new one over it, so the folder never holds no program, and
//! takes away a module's program the person unticked, kept the same way; its
//! undo, which puts the whole set back, so a swap that fails part way leaves
//! every program as it was; and the repair of what a run that died left,
//! which rolls back only a swap its under-way record shows died part way. While
//! `.previous` holds a version that can still be put back (`way_back`), a run
//! leaves it alone and keeps what it replaces in `.replaced`. A
//! staging folder that is a link is never written into or followed. A step
//! that fails says what Windows said of it, for Setup's report.

// -- Std Imports --
use std::fs::File;
use std::io::{ErrorKind, Write};
use std::path::PathBuf;

// -- Crate Imports --
use super::facts::{INCOMING, PREVIOUS, REPLACED};
use super::payload::PayloadProgram;
use super::staging_error::{
    StagingCause, StagingError, read_with_retries, remove_with_retries, rename_with_retries, said_by_windows,
    stage_failure,
};
use super::steps::{StageFailure, SwapFailure};
use super::way_back::WayBack;
use crate::app::uninstall::is_link;
use crate::config::{HEXWAY_PROGRAM, LICENCE_FILES, MODULE_PROGRAMS};
use crate::sha256::sha256_hex;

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
    pub(super) folder: PathBuf,
    /// The folder this run keeps the old programs in, for its undo.
    pub(super) undo: &'static str,
    /// What the swap did, in order.
    swapped: Vec<Swapped>,
    /// The swap's undo did not land: a new program stays in place, and an
    /// old one's second name is the only copy of it left.
    pub(super) stuck: bool,
}

/// Whether a repair puts the kept old programs back: only for a run whose
/// record is still `under_way` and that left a program `staged`, which its
/// swap had not yet moved.
fn rolls_back(under_way: bool, staged: bool) -> bool {
    under_way && staged
}

/// Every file a setup may stage, keep or take away: the programs, then the
/// licence files.
pub(super) fn file_names() -> impl Iterator<Item = &'static str> {
    let modules = MODULE_PROGRAMS.iter().filter_map(|module| module.file);
    std::iter::once(HEXWAY_PROGRAM).chain(modules).chain(LICENCE_FILES)
}

impl Staging {
    pub(super) fn new(folder: PathBuf) -> Staging {
        let undo = if WayBack::kept_in(&folder).is_some() { REPLACED } else { PREVIOUS };
        Staging { folder, undo, swapped: Vec::new(), stuck: false }
    }

    /// Whether a version from an earlier run is kept, which this one leaves.
    pub(super) fn leaves_kept(&self) -> bool {
        self.undo != PREVIOUS
    }

    /// Whether the swap's undo did not land.
    pub(super) fn stuck(&self) -> bool {
        self.stuck
    }

    fn incoming(&self) -> PathBuf {
        self.folder.join(INCOMING)
    }

    fn previous(&self) -> PathBuf {
        self.folder.join(self.undo)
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
        for name in file_names() {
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

    /// Keep the old program `name` in the undo's folder, when there is one.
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
    /// the undo did not land, which leaves the staging stuck, and what did not
    /// land to try again.
    pub(super) fn unswap(&mut self) -> Result<(), String> {
        let mut said = Ok(());
        let mut left = Vec::new();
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
                left.insert(0, swapped);
                said = said.and(undone);
            }
        }
        self.stuck = !left.is_empty();
        self.swapped = left;
        said
    }

    /// Take away what a run that stops left of the staging: the staged
    /// programs, and the old ones' second names, unless the swap's undo did
    /// not land, which leaves those names the only copies of the old ones.
    /// The undo already put every old one back, so none is renamed here.
    pub(super) fn undo_staging(&self) {
        if self.stuck {
            self.unstage();
        } else {
            self.repair(false);
        }
    }

    /// Repair what a run that died left: staged programs go, and the kept
    /// old ones go too, unless that run died part way through its swap: its
    /// record still `under_way`, a program still staged beside those it had
    /// swapped. Then every kept old one comes back, so the set is never half
    /// new. A swap that finished stays as it is, a module's program it took
    /// away included; old copies kept from another run never replace a
    /// program in place.
    pub(super) fn repair(&self, under_way: bool) {
        let incoming = self.incoming();
        let staged_left = !std::fs::symlink_metadata(&incoming).is_ok_and(|metadata| is_link(&metadata))
            && file_names().any(|name| incoming.join(name).exists());
        self.unstage();
        let previous = self.previous();
        let Ok(metadata) = std::fs::symlink_metadata(&previous) else {
            return;
        };
        if is_link(&metadata) {
            return;
        }
        if rolls_back(under_way, staged_left) {
            for name in file_names() {
                let kept = previous.join(name);
                if kept.exists() {
                    let _ = std::fs::rename(&kept, self.folder.join(name));
                }
            }
        }
        self.clean_previous();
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
    use crate::sha256::sha256_hex;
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
        Staging::new(folder.clone()).repair(false);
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

    const FOUR: [&str; 4] = ["hexway.exe", "hexpick.exe", "hexsnap.exe", "hexspan.exe"];

    /// A scratch folder holding every program of `FOUR` as it was.
    fn old_four(name: &str) -> std::path::PathBuf {
        let folder = scratch(name);
        for file in FOUR {
            std::fs::write(folder.join(file), format!("old {file}")).expect("old program");
        }
        folder
    }

    #[test]
    fn four_programs_stage_swap_and_unswap_as_one_set() {
        let folder = old_four("four");
        let mut staging = Staging::new(folder.clone());
        let set: Vec<_> = FOUR.iter().map(|&file| program(file, format!("new {file}").as_bytes())).collect();
        stage(&staging, &set);
        assert_eq!(staging.swap(&FOUR, &[]), Ok(()));
        for file in FOUR {
            assert_eq!(read(&folder.join(file)), format!("new {file}").as_bytes(), "{file}");
            assert_eq!(read(&folder.join(".previous").join(file)), format!("old {file}").as_bytes(), "{file} kept");
        }
        staging.unswap().expect("all four undone");
        for file in FOUR {
            assert_eq!(read(&folder.join(file)), format!("old {file}").as_bytes(), "{file}");
        }
        staging.undo_staging();
        assert!(!folder.join(".incoming").exists() && !folder.join(".previous").exists());
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn a_failure_on_the_last_of_four_rolls_back_the_three_before_it() {
        let folder = old_four("four_fails");
        let mut staging = Staging::new(folder.clone());
        // Hexspan's staged copy is missing, so its rename fails after the
        // other three landed.
        let set: Vec<_> = FOUR[..3].iter().map(|&file| program(file, format!("new {file}").as_bytes())).collect();
        stage(&staging, &set);
        let failed = staging.swap(&FOUR, &[]).expect_err("the fourth fails");
        assert_eq!(failed.failure, SwapFailure::Other);
        assert!(!staging.stuck());
        for file in FOUR {
            assert_eq!(read(&folder.join(file)), format!("old {file}").as_bytes(), "{file} put back");
        }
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
        Staging::new(folder.clone()).repair(true);
        assert_eq!(read(&folder.join("hexway.exe")), b"old");
        assert_eq!(read(&folder.join("hexpick.exe")), b"old pick");
        assert!(!folder.join(".incoming").exists() && !folder.join(".previous").exists());
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn a_run_that_died_after_a_whole_swap_keeps_the_new_programs_and_clears_the_old() {
        let folder = scratch("died_after");
        std::fs::create_dir_all(folder.join(".previous")).expect("scratch");
        std::fs::write(folder.join("hexway.exe"), b"new way").expect("swapped in");
        std::fs::write(folder.join("hexpick.exe"), b"new pick").expect("swapped in");
        std::fs::write(folder.join(".previous/hexway.exe"), b"old way").expect("kept");
        Staging::new(folder.clone()).repair(true);
        assert_eq!((read(&folder.join("hexway.exe")), read(&folder.join("hexpick.exe"))), (b"new way".to_vec(), b"new pick".to_vec()));
        assert!(!folder.join(".previous").exists(), "the old copies go");
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn a_stale_old_copy_never_replaces_a_healthy_install_when_a_later_run_died_while_staging() {
        let folder = scratch("stale_previous");
        std::fs::create_dir_all(folder.join(".previous")).expect("scratch");
        std::fs::create_dir_all(folder.join(".incoming")).expect("scratch");
        std::fs::write(folder.join("hexway.exe"), b"1.2").expect("the healthy install");
        std::fs::write(folder.join(".previous/hexway.exe"), b"1.0").expect("left by an earlier run");
        std::fs::write(folder.join(".incoming/hexway.exe"), b"1.3 half").expect("staging died");
        // The dying run never marked the record under way: staging comes first.
        Staging::new(folder.clone()).repair(false);
        assert_eq!(read(&folder.join("hexway.exe")), b"1.2", "never downgraded");
        assert!(!folder.join(".incoming").exists() && !folder.join(".previous").exists());
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn a_run_that_died_taking_hexpick_away_after_placing_everything_never_brings_it_back() {
        let folder = scratch("died_taking_away");
        std::fs::create_dir_all(folder.join(".previous")).expect("scratch");
        std::fs::write(folder.join("hexway.exe"), b"new way").expect("placed");
        std::fs::write(folder.join(".previous/hexway.exe"), b"old way").expect("kept");
        std::fs::write(folder.join(".previous/hexpick.exe"), b"old pick").expect("kept as it went");
        Staging::new(folder.clone()).repair(true);
        assert_eq!(read(&folder.join("hexway.exe")), b"new way");
        assert!(!folder.join("hexpick.exe").exists(), "the unticked module stays gone");
        assert!(!folder.join(".previous").exists());
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn only_a_run_under_way_that_left_a_program_staged_rolls_back() {
        assert!(super::rolls_back(true, true));
        assert!(!super::rolls_back(true, false), "its swap finished: forward");
        assert!(!super::rolls_back(false, true), "it died while staging: nothing was swapped");
        assert!(!super::rolls_back(false, false));
    }

    #[test]
    fn a_run_that_died_part_way_through_the_swap_puts_the_whole_old_set_back() {
        let folder = scratch("died_part_way");
        std::fs::create_dir_all(folder.join(".previous")).expect("scratch");
        std::fs::create_dir_all(folder.join(".incoming")).expect("scratch");
        // Hexway's swap landed; Hexpick's staged copy never moved.
        std::fs::write(folder.join("hexway.exe"), b"new way").expect("swapped in");
        std::fs::write(folder.join(".previous/hexway.exe"), b"old way").expect("kept");
        std::fs::write(folder.join("hexpick.exe"), b"old pick").expect("not swapped yet");
        std::fs::write(folder.join(".incoming/hexpick.exe"), b"new pick").expect("staged");
        Staging::new(folder.clone()).repair(true);
        assert_eq!(read(&folder.join("hexway.exe")), b"old way", "never half new");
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
