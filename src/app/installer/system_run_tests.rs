//! A fresh install run end to end through Setup's own hands, as the release
//! runs it, on scratch places (`system_run_harness.rs`): a default folder
//! under the temp folder whose parent is not there yet, a program and its
//! hash, and a failure past the commit point that puts everything back.

// -- Std Imports --
use std::path::PathBuf;

// -- Crate Imports --
use super::facts::{SetupPlaces, gather};
use super::folder_rules::FolderPlaces;
use super::payload::PayloadProgram;
use super::steps::RunEnd;
use super::steps_harness::fresh;
use super::system_run_harness::{
    SCRATCH_ROOT, ScratchKey, names_in, outside, payload, places, report, run, test_program,
};
use crate::app::install_folder::{resolved_folder, same_path_text, trusted_record_against};
use crate::app::uninstall::scratch_harness::ScratchFolder;
use crate::config::HEXWAY_SHORTCUT;
use crate::platform::{RunValue, read_run_value};
use crate::ui::{InstallerFlow, LinksMissing, RunFailure};

/// A key no one else uses.
const SCRATCH_KEY: &str = r"Software\HexwayTestScratchSetupRun\Hexway";

/// One fresh install into Setup's default folder under `scratch`, as the
/// first page leaves it, its Installed apps entry under `apps_entry_key`.
fn fresh_install(scratch: &ScratchFolder, apps_entry_key: &str) -> (RunEnd, PathBuf) {
    let payload = payload("1.0.0", b"");
    let written = scratch.path.join("Local").join("Programs").join("Hexway");
    assert!(!scratch.path.join("Local").exists(), "a new account's programs folder is not there yet");
    let setting = SetupPlaces::new(&written, places(scratch));
    let facts = gather(payload, setting.default_folder.clone(), &setting);
    assert_eq!(facts.flow, InstallerFlow::Install);
    let folder = facts.folder.clone();
    let (end, _) = run(payload, facts, outside(scratch, apps_entry_key), &fresh());
    (end, folder)
}

#[test]
fn a_fresh_install_in_the_default_folder_finishes_and_is_the_install() {
    let scratch = ScratchFolder::new("setup_run_fresh");
    let _key = ScratchKey::new(SCRATCH_KEY);
    let (end, folder) = fresh_install(&scratch, SCRATCH_KEY);
    let report = report(&scratch);
    let RunEnd::Finished(case) = end else {
        panic!("{end:?}\n{report}");
    };
    assert_eq!((case.missing, case.problem, case.no_start_entry), (LinksMissing::default(), None, false));
    let default = resolved_folder(&scratch.path).expect("scratch").join(r"Local\Programs\Hexway");
    assert!(same_path_text(&folder, &default) && !folder.to_string_lossy().starts_with(r"\\?\"), "{}", folder.display());
    assert_eq!(names_in(&folder), ["hexway.exe", "install.ini"], "no staging or probe left");
    assert!(std::fs::read(folder.join("hexway.exe")).expect("placed") == test_program(), "the program placed whole");
    let record = trusted_record_against(&folder, None).expect("the record names its folder");
    assert!(!record.interrupted() && record.version == "1.0.0", "{record:?}");
    for place in ["Start menu", "Desktop"] {
        assert!(scratch.path.join(place).join(HEXWAY_SHORTCUT).exists(), "{place}");
    }
    let location = read_run_value(RunValue { key_path: SCRATCH_KEY, value_name: "InstallLocation" }).expect("read");
    assert_eq!(location.as_deref(), Some(folder.to_string_lossy().as_ref()));
    assert!(report.starts_with("hexway: Setup 1.0.0\r\nhexway: the run: 1.0.0 Install, in "), "{report}");
    assert!(report.contains("hexway: step Check\r\n") && report.contains("hexway: step Shortcuts\r\n"), "{report}");
    assert!(report.contains("writing install.ini as under way: done"), "{report}");
    let again = PayloadProgram { name: "hexway.exe", bytes: b"", sha256: "", version: "1.0.0" };
    let setting = SetupPlaces { default_folder: default, places: FolderPlaces::default() };
    let found = gather(&again, folder, &setting);
    assert!(found.flow == InstallerFlow::Repair && !found.shown.unfinished, "the next Setup finds it whole");
}

#[test]
fn a_failure_past_the_commit_point_puts_everything_back_and_the_report_says_why() {
    let scratch = ScratchFolder::new("setup_run_failed");
    // A key name the registry refuses: longer than 255 characters.
    let refused = ScratchKey::new(&format!(r"{SCRATCH_ROOT}Refused\{}", "x".repeat(300)));
    let (end, folder) = fresh_install(&scratch, &refused.0);
    let report = report(&scratch);
    assert_eq!(end, RunEnd::Failed(RunFailure::Other), "{report}");
    assert!(!folder.exists(), "the folder the run made goes with what it held");
    for place in ["Start menu", "Desktop"] {
        assert!(names_in(&scratch.path.join(place)).is_empty(), "{place}: the shortcuts the run made go");
    }
    let failed = report.lines().find(|line| line.contains(": failed: ")).expect("a failure line");
    assert!(failed.contains("Installed apps entry") && failed.contains("win32 error"), "{report}");
}
