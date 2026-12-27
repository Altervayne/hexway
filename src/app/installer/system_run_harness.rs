//! Setup's own hands run end to end on scratch places, for the system run
//! tests: a scratch registry key for the Installed apps entry, scratch Start
//! menu and desktop folders, a scratch temp folder for the report, and
//! Start with Windows' entries held in memory. Only the running Hexways and
//! the settings' save point are held back, by hands wrapped around the real
//! ones; the save points a run asks for are listed instead.

// -- Std Imports --
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::sync::mpsc::channel;
use std::sync::{Arc, Mutex};

// -- Crate Imports --
use super::facts::SetupFacts;
use super::folder_rules::FolderPlaces;
use super::job::InstallJob;
use super::link_plan::{commit_step, link_plan};
use super::module_run::RunPrograms;
use super::module_settle::HexboardPlaces;
use super::outside_places::OutsidePlaces;
use super::payload::PayloadProgram;
use super::setup_report::{REPORT_FILE_NAME, SetupReport};
use super::sign_in::SignIn;
use super::steps::{
    Answer, LinksWritten, QuitAnswer, RunEnd, Running, SetupHands, StageFailure, SwapFailure, run_install,
};
use super::system_hands::SystemHands;
use super::test_program::test_program;
use super::work::{SetupWork, WorkLink};
use crate::app::install_folder::resolved_folder;
use crate::app::start_with_windows::sign_in_harness::FakeSignIn;
use crate::app::uninstall::scratch_harness::ScratchFolder;
use crate::config::{LICENCE_FILES, VersionChange};
use crate::sha256::sha256_hex;
use crate::platform::{ComApartment, WorkerPoster, remove_apps_entry};
use crate::ui::{FinishProblem, FolderRefusal, ModulesUndone, ProgressStep, RunFailure};

/// Keys no one else uses.
pub(super) const SCRATCH_ROOT: &str = r"Software\HexwayTestScratchSetupRun";

/// A scratch Installed apps key under the current user's hive, its root
/// removed when the test begins and again when it ends, even when an
/// assertion fails.
pub(super) struct ScratchKey(pub(super) String);

impl ScratchKey {
    pub(super) fn new(key: &str) -> ScratchKey {
        assert!(Self::root_of(key).starts_with(SCRATCH_ROOT), "{key} is not under a scratch root");
        let _ = remove_apps_entry(Self::root_of(key));
        ScratchKey(key.to_owned())
    }

    /// The scratch root above `key`, the whole of what a test writes.
    fn root_of(key: &str) -> &str {
        key.rsplit_once('\\').map_or(key, |(root, _)| root)
    }
}

impl Drop for ScratchKey {
    fn drop(&mut self) {
        let _ = remove_apps_entry(Self::root_of(&self.0));
    }
}

/// Setup's own hands, with what reaches the running Hexways and the
/// settings held back, and the save points asked for.
pub(super) struct ScratchHands(pub(super) SystemHands, pub(super) Vec<VersionChange>);

impl SetupHands for ScratchHands {
    fn report(&mut self, step: ProgressStep) {
        self.0.report(step);
    }
    fn cancelled(&self) -> bool {
        self.0.cancelled()
    }
    fn wait_while_asked(&mut self) {
        self.0.wait_while_asked();
    }
    fn ask(&mut self, _failure: RunFailure) -> Answer {
        Answer::Stop
    }
    fn prepare_folder(&mut self) -> Result<(), FolderRefusal> {
        self.0.prepare_folder()
    }
    fn unprepare_folder(&mut self) {
        self.0.unprepare_folder();
    }
    fn repair_leftovers(&mut self) {
        self.0.repair_leftovers();
    }
    fn has_room(&self) -> bool {
        self.0.has_room()
    }
    fn stage(&mut self) -> Result<(), StageFailure> {
        self.0.stage()
    }
    fn unstage(&mut self) {
        self.0.unstage();
    }
    fn finds_running(&mut self) -> Running {
        Running::Nothing
    }
    fn quit_hexways(&mut self, _end: bool) -> QuitAnswer {
        QuitAnswer::Ended
    }
    fn settle_taskbar(&mut self) {}
    fn settle_taskbar_once(&mut self) {}
    fn pin_settings(&mut self, change: VersionChange) -> Result<(), String> {
        self.1.push(change);
        Ok(())
    }
    fn reopen_old(&mut self) {}
    fn mark_installing(&mut self) -> Result<(), String> {
        self.0.mark_installing()
    }
    fn restore_record(&mut self) {
        self.0.restore_record();
    }
    fn swap(&mut self) -> Result<(), SwapFailure> {
        self.0.swap()
    }
    fn unswap(&mut self) {
        self.0.unswap();
    }
    fn write_shortcuts(&mut self) -> LinksWritten {
        self.0.write_shortcuts()
    }
    fn unwrite_shortcuts(&mut self) {
        self.0.unwrite_shortcuts();
    }
    fn finish_record(&mut self) -> Result<(), String> {
        self.0.finish_record()
    }
    fn write_apps_entry(&mut self) -> Result<(), String> {
        self.0.write_apps_entry()
    }
    fn unwrite_apps_entry(&mut self) {
        self.0.unwrite_apps_entry();
    }
    fn settle_modules(&mut self, hexway_runs: bool) -> ModulesUndone {
        self.0.settle_modules(hexway_runs)
    }
    fn set_sign_in(&mut self, sign_in: SignIn) {
        self.0.set_sign_in(sign_in);
    }
    fn start_new(&mut self) -> Result<(), FinishProblem> {
        Ok(())
    }
    fn clean_up(&mut self) {
        self.0.clean_up();
    }
}

/// A whole program of many pieces at `version`, with `extra` bytes after it
/// for another build: the shell reads the program a shortcut names, and refuses
/// a broken one.
pub(super) fn payload(version: &'static str, extra: &[u8]) -> &'static PayloadProgram {
    let mut bytes = test_program();
    bytes.extend_from_slice(extra);
    let sha256 = Box::leak(sha256_hex(&bytes).into_boxed_str());
    let bytes = Box::leak(bytes.into_boxed_slice());
    Box::leak(Box::new(PayloadProgram { name: "hexway.exe", bytes, sha256, version }))
}

/// The places a folder is checked against: the scratch folder as the
/// person's profile, and nothing else.
pub(super) fn places(scratch: &ScratchFolder) -> FolderPlaces {
    FolderPlaces { profile: resolved_folder(&scratch.path), ..FolderPlaces::default() }
}

/// The scratch places outside the install folder, made, with the Installed
/// apps entry under `apps_entry_key`.
pub(super) fn outside(scratch: &ScratchFolder, apps_entry_key: &str) -> OutsidePlaces {
    let outside = OutsidePlaces {
        apps_entry_key: apps_entry_key.to_owned(),
        links: ["Start menu", "Desktop"].map(|name| Some(scratch.path.join(name))),
        temp: scratch.path.join("Temp"),
        hexboard: hexboard_places(scratch),
    };
    for place in [&outside.temp].into_iter().chain(outside.links.iter().flatten()) {
        std::fs::create_dir_all(place).expect("scratch");
    }
    outside
}

/// Hexboard's settings and store in the scratch folder, not made.
pub(super) fn hexboard_places(scratch: &ScratchFolder) -> HexboardPlaces {
    HexboardPlaces {
        settings: Some(scratch.path.join("Roaming").join("Hexboard").join("settings.ini")),
        store: Some(scratch.path.join("Local").join("Hexboard").join("store")),
    }
}

/// The job a first page starts for `facts`, both shortcut boxes ticked and
/// Start with Windows left as it is.
pub(super) fn job_for(facts: &SetupFacts) -> InstallJob {
    let links = link_plan(facts.flow, true, true);
    let recorded = facts.shown.start_menu_recorded || facts.shown.desktop_recorded;
    InstallJob {
        flow: facts.flow,
        running: false,
        version_change: facts.version_change,
        sign_in: SignIn::Leave,
        links,
        commit: commit_step(facts.flow, links, recorded),
        settings_found: false,
    }
}

/// Setup's hands for `job` and `programs` over `facts`, on `outside`, with
/// nothing running and no entry starting Hexway at sign-in.
pub(super) fn hands_for(
    programs: RunPrograms,
    mut facts: SetupFacts,
    outside: OutsidePlaces,
    job: &InstallJob,
) -> ScratchHands {
    facts.running_programs.clear();
    let (_, answers) = channel();
    let link = WorkLink {
        work: Arc::new(Mutex::new(SetupWork::default())),
        poster: WorkerPoster::nowhere(),
        answers,
        stop: Arc::new(AtomicBool::new(false)),
        asked: Arc::new(AtomicBool::new(false)),
    };
    let report = SetupReport::new(&outside.temp, format!("hexway: Setup {}", programs.hexway.version));
    let mut hands = SystemHands::new(programs, facts, link, None, job.links, outside, report);
    hands.sign_in = Box::new(FakeSignIn::default());
    ScratchHands(hands, Vec::new())
}

/// Run `job` for `payload` alone over `facts` through Setup's hands on
/// `outside`: how it ended, and the save points it asked for.
pub(super) fn run(
    payload: &'static PayloadProgram,
    facts: SetupFacts,
    outside: OutsidePlaces,
    job: &InstallJob,
) -> (RunEnd, Vec<VersionChange>) {
    run_programs(RunPrograms::hexway_alone(payload), facts, outside, job)
}

/// Run `job` for `programs` over `facts`, as `run` does.
pub(super) fn run_programs(
    programs: RunPrograms,
    facts: SetupFacts,
    outside: OutsidePlaces,
    job: &InstallJob,
) -> (RunEnd, Vec<VersionChange>) {
    let _apartment = ComApartment::enter_multithreaded();
    let mut hands = hands_for(programs, facts, outside, job);
    let end = run_install(&mut hands, job);
    (end, hands.1)
}

/// A real program of many pieces carried as `name`, at `version`, with
/// `extra` bytes after it, as `payload` makes one.
pub(super) fn program_named(name: &'static str, version: &'static str, extra: &[u8]) -> &'static PayloadProgram {
    let program = payload(version, extra);
    Box::leak(Box::new(PayloadProgram { name, ..*program }))
}

/// The report the last run left in the scratch temp folder.
pub(super) fn report(scratch: &ScratchFolder) -> String {
    std::fs::read_to_string(scratch.path.join("Temp").join(REPORT_FILE_NAME)).expect("the report")
}

/// The names in `folder`, sorted.
pub(super) fn names_in(folder: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(folder)
        .map(|entries| entries.flatten().map(|entry| entry.file_name().to_string_lossy().into_owned()).collect())
        .unwrap_or_default();
    names.sort();
    names
}

/// What an install holding `files` leaves in its folder, the licence files with
/// them, as `names_in` lists it.
pub(super) fn installed(files: &[&str]) -> Vec<String> {
    let mut names: Vec<String> = LICENCE_FILES.iter().chain(files).map(|name| (*name).to_owned()).collect();
    names.sort();
    names
}

/// A scratch folder `name` under `scratch`, made.
pub(super) fn made(scratch: &ScratchFolder, name: &str) -> PathBuf {
    let folder = scratch.path.join(name);
    std::fs::create_dir_all(&folder).expect("scratch");
    folder
}
