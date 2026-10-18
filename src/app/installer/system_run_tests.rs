//! A fresh install run end to end through Setup's own hands, as the release
//! runs it, on scratch places: a default folder under the temp folder whose
//! parent is not there yet, a program and its hash, a scratch registry key
//! for the Installed apps entry, scratch Start menu and desktop folders, and
//! a scratch temp folder for the report. Only the running Hexways, Start
//! with Windows and the settings' save point are held back, by hands wrapped
//! around the real ones.

// -- Std Imports --
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::sync::mpsc::channel;
use std::sync::{Arc, Mutex};

// -- Crate Imports --
use super::facts::{SetupPlaces, gather};
use super::folder_rules::FolderPlaces;
use super::outside_places::OutsidePlaces;
use super::payload::PayloadProgram;
use super::setup_report::REPORT_FILE_NAME;
use super::sign_in::SignIn;
use super::steps::{Answer, LinksWritten, QuitAnswer, RunEnd, SetupHands, StageFailure, SwapFailure, run_install};
use super::steps_harness::fresh;
use super::system_hands::SystemHands;
use super::work::{SetupWork, WorkLink};
use crate::app::install_folder::{resolved_folder, same_path_text, trusted_record_against};
use crate::app::uninstall::scratch_harness::ScratchFolder;
use crate::config::{HEXWAY_SHORTCUT, VersionChange, sha256_hex};
use crate::platform::{ComApartment, RunValue, WorkerPoster, read_run_value, remove_apps_entry};
use crate::ui::{FinishProblem, FolderRefusal, InstallerFlow, LinksMissing, ProgressStep, RunFailure};

/// Keys no one else uses.
const SCRATCH_ROOT: &str = r"Software\HexwayTestScratchSetupRun";
const SCRATCH_KEY: &str = r"Software\HexwayTestScratchSetupRun\Hexway";

/// Setup's own hands, with what reaches the running Hexways, Start with
/// Windows and the settings held back.
struct ScratchHands(SystemHands);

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
    fn finds_running(&mut self) -> bool {
        false
    }
    fn quit_hexways(&mut self, _end: bool) -> QuitAnswer {
        QuitAnswer::Ended
    }
    fn settle_taskbar(&mut self) {}
    fn pin_settings(&mut self, _change: VersionChange) -> Result<(), String> {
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
    fn set_sign_in(&mut self, _sign_in: SignIn) {}
    fn start_new(&mut self) -> Result<(), FinishProblem> {
        Ok(())
    }
    fn clean_up(&mut self) {
        self.0.clean_up();
    }
}

/// A real program of many pieces, as the build carries one, with its hash:
/// the shell reads the program a shortcut names, and refuses a broken one.
fn payload() -> &'static PayloadProgram {
    let bytes = std::fs::read(std::env::current_exe().expect("the test program")).expect("readable");
    let sha256 = Box::leak(sha256_hex(&bytes).into_boxed_str());
    let bytes = Box::leak(bytes.into_boxed_slice());
    Box::leak(Box::new(PayloadProgram { name: "hexway.exe", bytes, sha256, version: "1.0.0" }))
}

/// One fresh install into Setup's default folder under `scratch`, as the
/// first page leaves it, its Installed apps entry under `apps_entry_key`.
fn fresh_install(scratch: &ScratchFolder, apps_entry_key: &str) -> (RunEnd, PathBuf) {
    let _apartment = ComApartment::enter_multithreaded();
    let payload = payload();
    let written = scratch.path.join("Local").join("Programs").join("Hexway");
    assert!(!scratch.path.join("Local").exists(), "a new account's programs folder is not there yet");
    let places = FolderPlaces { profile: resolved_folder(&scratch.path), ..FolderPlaces::default() };
    let setting = SetupPlaces::new(&written, places);
    let mut facts = gather(payload, setting.default_folder.clone(), &setting);
    assert_eq!(facts.flow, InstallerFlow::Install);
    facts.running_programs.clear();
    let folder = facts.folder.clone();
    let outside = OutsidePlaces {
        apps_entry_key: apps_entry_key.to_owned(),
        links: ["Start menu", "Desktop"].map(|name| Some(scratch.path.join(name))),
        temp: scratch.path.join("Temp"),
    };
    for place in [&outside.temp].into_iter().chain(outside.links.iter().flatten()) {
        std::fs::create_dir_all(place).expect("scratch");
    }
    let (_, answers) = channel();
    let link = WorkLink {
        work: Arc::new(Mutex::new(SetupWork::default())),
        poster: WorkerPoster::nowhere(),
        answers,
        stop: Arc::new(AtomicBool::new(false)),
        asked: Arc::new(AtomicBool::new(false)),
    };
    let job = fresh();
    let hands = SystemHands::new(payload, facts, link, None, job.links, outside);
    let end = run_install(&mut ScratchHands(hands), &job);
    (end, folder)
}

fn report(scratch: &ScratchFolder) -> String {
    std::fs::read_to_string(scratch.path.join("Temp").join(REPORT_FILE_NAME)).expect("the report")
}

fn names_in(folder: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(folder)
        .map(|entries| entries.flatten().map(|entry| entry.file_name().to_string_lossy().into_owned()).collect())
        .unwrap_or_default();
    names.sort();
    names
}

#[test]
fn a_fresh_install_in_the_default_folder_finishes_and_is_the_install() {
    let scratch = ScratchFolder::new("setup_run_fresh");
    let _ = remove_apps_entry(SCRATCH_ROOT);
    let (end, folder) = fresh_install(&scratch, SCRATCH_KEY);
    let report = report(&scratch);
    let RunEnd::Finished(case) = end else {
        panic!("{end:?}\n{report}");
    };
    assert_eq!((case.missing, case.problem, case.no_start_entry), (LinksMissing::default(), None, false));
    let default = resolved_folder(&scratch.path).expect("scratch").join(r"Local\Programs\Hexway");
    assert!(same_path_text(&folder, &default) && !folder.to_string_lossy().starts_with(r"\\?\"), "{}", folder.display());
    assert_eq!(names_in(&folder), ["hexway.exe", "install.ini"], "no staging or probe left");
    let program = std::fs::read(std::env::current_exe().expect("the test program")).expect("readable");
    assert!(std::fs::read(folder.join("hexway.exe")).expect("placed") == program, "the program placed whole");
    let record = trusted_record_against(&folder, None).expect("the record names its folder");
    assert!(!record.interrupted() && record.version == "1.0.0", "{record:?}");
    for place in ["Start menu", "Desktop"] {
        assert!(scratch.path.join(place).join(HEXWAY_SHORTCUT).exists(), "{place}");
    }
    let location = read_run_value(RunValue { key_path: SCRATCH_KEY, value_name: "InstallLocation" }).expect("read");
    assert_eq!(location.as_deref(), Some(folder.to_string_lossy().as_ref()));
    assert!(report.starts_with("hexway: Setup 1.0.0, Install, in "), "{report}");
    assert!(report.contains("hexway: step Check\r\n") && report.contains("hexway: step Shortcuts\r\n"), "{report}");
    assert!(report.contains("writing install.ini as under way: done"), "{report}");
    let again = PayloadProgram { name: "hexway.exe", bytes: b"", sha256: "", version: "1.0.0" };
    let setting = SetupPlaces { default_folder: default, places: FolderPlaces::default() };
    let found = gather(&again, folder, &setting);
    assert!(found.flow == InstallerFlow::Repair && !found.shown.unfinished, "the next Setup finds it whole");
    remove_apps_entry(SCRATCH_ROOT).expect("scratch removed");
}

#[test]
fn a_failure_past_the_commit_point_puts_everything_back_and_the_report_says_why() {
    let scratch = ScratchFolder::new("setup_run_failed");
    // A key name the registry refuses: longer than 255 characters.
    let refused = format!(r"{SCRATCH_ROOT}Refused\{}", "x".repeat(300));
    let (end, folder) = fresh_install(&scratch, &refused);
    let report = report(&scratch);
    assert_eq!(end, RunEnd::Failed(RunFailure::Other), "{report}");
    assert!(!folder.exists(), "the folder the run made goes with what it held");
    for place in ["Start menu", "Desktop"] {
        assert!(names_in(&scratch.path.join(place)).is_empty(), "{place}: the shortcuts the run made go");
    }
    let failed = report.lines().find(|line| line.contains(": failed: ")).expect("a failure line");
    assert!(failed.contains("Installed apps entry") && failed.contains("win32 error"), "{report}");
    let _ = remove_apps_entry(&format!("{SCRATCH_ROOT}Refused"));
}
