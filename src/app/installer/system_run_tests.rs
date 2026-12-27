//! A fresh install run end to end through Setup's own hands, as the release
//! runs it, on scratch places (`system_run_harness.rs`): a default folder
//! under the temp folder whose parent is not there yet, a program and its
//! hash, a failure past the commit point that puts everything back, and
//! Start with Windows through the sign-in task or, refused, the `Run` value.

// -- Std Imports --
use std::path::PathBuf;

// -- Crate Imports --
use super::facts::{SetupPlaces, gather};
use super::folder_rules::FolderPlaces;
use super::module_run::RunPrograms;
use super::payload::PayloadProgram;
use super::steps::{RunEnd, run_install};
use super::steps_harness::fresh;
use super::scratch_key_harness::{SCRATCH_ROOT, ScratchKey};
use super::system_run_harness::{hands_for, installed, names_in, outside, payload, places, report, run};
use super::test_program::test_program;
use crate::app::install_folder::{resolved_folder, same_path_text, trusted_record_against};
use crate::app::start_with_windows::SignInReadings;
use crate::app::start_with_windows::run_command;
use crate::app::start_with_windows::sign_in_harness::{FakeEntries, FakeSignIn, task_for};
use crate::app::uninstall::scratch_harness::ScratchFolder;
use crate::config::HEXWAY_SHORTCUT;
use crate::platform::{ComApartment, RunValue, read_run_value};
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
    let facts = gather(payload, setting.default_folder.clone(), &setting, &SignInReadings::default());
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
    assert_eq!(names_in(&folder), installed(&["hexway.exe", "install.ini"]), "no staging or probe left");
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
    let found = gather(&again, folder, &setting, &SignInReadings::default());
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

#[test]
fn a_ticked_fresh_install_starts_with_windows_by_the_task_or_by_the_run_value_when_it_is_refused() {
    let _apartment = ComApartment::enter_multithreaded();
    for refused in [false, true] {
        let scratch = ScratchFolder::new(if refused { "setup_run_task_refused" } else { "setup_run_task" });
        let key = ScratchKey::new(&format!(r"{SCRATCH_ROOT}SignIn\Hexway"));
        let payload = payload("1.0.0", b"");
        let setting = SetupPlaces::new(&scratch.path.join("Hexway"), places(&scratch));
        // Another copy's value, which the install takes over.
        let found = SignInReadings { run: Some(r#""D:\Old\Hexway\hexway.exe""#.to_owned()), ..SignInReadings::default() };
        let facts = gather(payload, setting.default_folder.clone(), &setting, &found);
        assert!(facts.shown.run_other, "the first page says the value is pointed here");
        let program = facts.folder.join("hexway.exe");
        let job = fresh();
        let entries = FakeEntries { run: found.run.clone(), task_refused: refused, ..FakeEntries::default() };
        let sign_in = FakeSignIn::with(entries);
        let mut hands = hands_for(RunPrograms::hexway_alone(payload), facts, outside(&scratch, &key.0), &job);
        hands.0.sign_in = Box::new(sign_in.clone());
        let end = run_install(&mut hands, &job);
        let report = report(&scratch);
        assert!(matches!(end, RunEnd::Finished(_)), "{end:?}\n{report}");
        let entries = sign_in.entries();
        let (task, run) = (entries.task.clone(), entries.run.clone());
        if refused {
            assert_eq!((task, run), (None, Some(run_command(&program))), "the Run value names the install");
            assert!(report.contains("the sign-in task was refused (the Task Scheduler refused"), "{report}");
        } else {
            assert_eq!((task, run), (Some(task_for(&program.to_string_lossy())), None), "the task alone");
            assert!(report.contains("hexway: Start with Windows: the sign-in task starts the installed program\r\n"));
        }
    }
}
