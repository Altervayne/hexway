//! Hexpick installed beside Hexway, end to end through Setup's own hands on
//! scratch places (`system_run_harness.rs`), as the screen tools page leaves
//! the run: a fresh install with Hexpick ticked places both programs and
//! its two Start menu entries; an update keeps both, never putting back an
//! entry the person deleted; unticking it takes its program and entries
//! away and nothing else; and the uninstaller removes both programs and all
//! their entries. Each scratch key goes with its test, even one that fails.

// -- Std Imports --
use std::path::{Path, PathBuf};

// -- Crate Imports --
use super::facts::{SetupFacts, SetupPlaces, gather};
use super::link_plan::link_plan;
use super::module_run::{ModuleRun, RunPrograms, is_installed, module_wish};
use super::steps::RunEnd;
use super::system_run_harness::{
    SCRATCH_ROOT, ScratchKey, job_for, made, names_in, outside, payload, places, program_named, report, run_programs,
};
use crate::app::install_folder::{resolved_folder, trusted_record_against};
use crate::app::uninstall::scratch_harness::ScratchFolder;
use crate::app::uninstall::scratch_uninstall::uninstall_on_scratch;
use crate::config::{HEXPICK_PROGRAM, InstallRecord};
use crate::platform::shortcut_target;
use crate::ui::InstallerFlow;

/// Keys no one else uses, one per test, each under its own root.
const FRESH_KEY: &str = r"Software\HexwayTestScratchSetupRunModuleFresh\Hexway";
const UNTICKED_KEY: &str = r"Software\HexwayTestScratchSetupRunModuleUnticked\Hexway";
const UPDATE_KEY: &str = r"Software\HexwayTestScratchSetupRunModuleUpdate\Hexway";
const UNTICK_KEY: &str = r"Software\HexwayTestScratchSetupRunModuleUntick\Hexway";
const UNINSTALL_KEY: &str = r"Software\HexwayTestScratchSetupRunModuleUninstall\Hexway";
const ADDED_KEY: &str = r"Software\HexwayTestScratchSetupRunModuleAdded\Hexway";

/// A folder picked under the scratch folder, and Setup's own default.
fn setting_and_folder(scratch: &ScratchFolder) -> (SetupPlaces, PathBuf) {
    let setting = SetupPlaces::new(&scratch.path.join("Unused").join("Hexway"), places(scratch));
    (setting, resolved_folder(&made(scratch, "Apps")).expect("scratch").join("Hexway"))
}

/// Run Setup at `version` over `folder`, Hexpick as `ticked` says and the
/// Start menu box ticked: what it found, and the record it left.
fn install(
    scratch: &ScratchFolder,
    key: &str,
    places: (&SetupPlaces, &Path),
    version_and_tick: (&'static str, bool),
) -> (SetupFacts, InstallRecord) {
    install_with_start(scratch, key, places, version_and_tick, true)
}

/// `install`, the Start menu box as `start_menu` says.
fn install_with_start(
    scratch: &ScratchFolder,
    key: &str,
    (setting, folder): (&SetupPlaces, &Path),
    (version, ticked): (&'static str, bool),
    start_menu: bool,
) -> (SetupFacts, InstallRecord) {
    let hexway = payload(version, version.as_bytes());
    let facts = gather(hexway, folder.to_path_buf(), setting);
    let installed = is_installed(facts.record.as_ref(), &HEXPICK_PROGRAM);
    let program = program_named("hexpick.exe", version, format!("pick {version}").as_bytes());
    let module = ModuleRun { module: &HEXPICK_PROGRAM, program, installed, wish: module_wish(installed, ticked) };
    let programs = RunPrograms { hexway, modules: vec![module] };
    let mut job = job_for(&facts);
    job.links = link_plan(facts.flow, start_menu, true);
    let (end, _) = run_programs(programs, facts.clone(), outside(scratch, key), &job);
    assert!(matches!(end, RunEnd::Finished(_)), "{end:?}\n{}", report(scratch));
    (facts, trusted_record_against(folder, None).expect("the record names its folder"))
}

/// The Start menu entries in the scratch Start menu.
fn entries(scratch: &ScratchFolder) -> Vec<String> {
    names_in(&scratch.path.join("Start menu"))
}

fn hexpick_record(record: &InstallRecord) -> Option<&crate::config::ProgramRecord> {
    record.programs.iter().find(|program| program.token == "hexpick")
}

#[test]
fn a_fresh_install_with_hexpick_places_both_programs_and_its_two_entries() {
    let scratch = ScratchFolder::new("setup_module_fresh");
    let _key = ScratchKey::new(FRESH_KEY);
    let (setting, folder) = setting_and_folder(&scratch);
    let (facts, record) = install(&scratch, FRESH_KEY, (&setting, &folder), ("1.1.0", true));
    assert_eq!(facts.flow, InstallerFlow::Install);
    assert_eq!(names_in(&folder), ["hexpick.exe", "hexway.exe", "install.ini"], "no staging left");
    assert!(std::fs::read(folder.join("hexpick.exe")).expect("placed").ends_with(b"pick 1.1.0"));
    assert_eq!(entries(&scratch), ["Hexpick.lnk", "Hexspan.lnk", "Hexway.lnk"]);
    for entry in ["Hexpick.lnk", "Hexspan.lnk"] {
        let link = scratch.path.join("Start menu").join(entry);
        assert_eq!(shortcut_target(&link), Some(folder.join("hexpick.exe")), "{entry}");
    }
    assert_eq!(names_in(&scratch.path.join("Desktop")), ["Hexway.lnk"], "a module has no desktop shortcut");
    let hexpick = hexpick_record(&record).expect("Hexpick is recorded");
    assert_eq!(hexpick.files, ["hexpick.exe"]);
    assert_eq!(hexpick.shortcuts, ["Hexpick.lnk", "Hexspan.lnk"]);
    assert!(!record.interrupted());
}

#[test]
fn a_fresh_install_without_hexpick_places_hexway_alone() {
    let scratch = ScratchFolder::new("setup_module_unticked");
    let _key = ScratchKey::new(UNTICKED_KEY);
    let (setting, folder) = setting_and_folder(&scratch);
    let (_, record) = install(&scratch, UNTICKED_KEY, (&setting, &folder), ("1.1.0", false));
    assert_eq!(names_in(&folder), ["hexway.exe", "install.ini"]);
    assert_eq!(entries(&scratch), ["Hexway.lnk"]);
    assert!(hexpick_record(&record).is_none());
}

#[test]
fn an_update_keeps_hexpick_and_never_puts_back_an_entry_the_person_deleted() {
    let scratch = ScratchFolder::new("setup_module_update");
    let _key = ScratchKey::new(UPDATE_KEY);
    let (setting, folder) = setting_and_folder(&scratch);
    install(&scratch, UPDATE_KEY, (&setting, &folder), ("1.1.0", true));
    std::fs::remove_file(scratch.path.join("Start menu").join("Hexspan.lnk")).expect("the person deletes it");
    let (facts, record) = install(&scratch, UPDATE_KEY, (&setting, &folder), ("1.2.0", true));
    assert_eq!(facts.flow, InstallerFlow::Update);
    assert!(std::fs::read(folder.join("hexpick.exe")).expect("updated").ends_with(b"pick 1.2.0"));
    assert_eq!(entries(&scratch), ["Hexpick.lnk", "Hexway.lnk"], "Hexspan's entry stays deleted");
    let hexpick = hexpick_record(&record).expect("still recorded");
    assert_eq!((hexpick.version.as_str(), hexpick.shortcuts.clone()), ("1.2.0", vec!["Hexpick.lnk".to_owned()]));
    assert_eq!(names_in(&folder), ["hexpick.exe", "hexway.exe", "install.ini"], "no staging or old copy left");
}

#[test]
fn an_update_that_adds_hexpick_writes_its_entries_beside_hexway_s_and_none_when_hexway_has_none() {
    let scratch = ScratchFolder::new("setup_module_added");
    let _key = ScratchKey::new(ADDED_KEY);
    let (setting, folder) = setting_and_folder(&scratch);
    install(&scratch, ADDED_KEY, (&setting, &folder), ("1.1.0", false));
    let (facts, record) = install(&scratch, ADDED_KEY, (&setting, &folder), ("1.2.0", true));
    assert_eq!(facts.flow, InstallerFlow::Update);
    assert_eq!(entries(&scratch), ["Hexpick.lnk", "Hexspan.lnk", "Hexway.lnk"]);
    assert_eq!(hexpick_record(&record).expect("added").shortcuts, ["Hexpick.lnk", "Hexspan.lnk"]);
    let bare = ScratchFolder::new("setup_module_added_bare");
    let (setting, folder) = setting_and_folder(&bare);
    install_with_start(&bare, ADDED_KEY, (&setting, &folder), ("1.1.0", false), false);
    let (_, record) = install(&bare, ADDED_KEY, (&setting, &folder), ("1.2.0", true));
    assert!(entries(&bare).is_empty(), "Hexway has no entry, so Hexpick gets none");
    assert!(hexpick_record(&record).expect("added").shortcuts.is_empty());
    assert_eq!(names_in(&folder), ["hexpick.exe", "hexway.exe", "install.ini"]);
}

#[test]
fn unticking_an_installed_hexpick_removes_its_program_and_entries_and_nothing_else() {
    let scratch = ScratchFolder::new("setup_module_untick");
    let _key = ScratchKey::new(UNTICK_KEY);
    let (setting, folder) = setting_and_folder(&scratch);
    install(&scratch, UNTICK_KEY, (&setting, &folder), ("1.1.0", true));
    // A file of the person's beside the programs, standing for what Setup
    // never touches; Hexpick's settings live outside the install folder.
    std::fs::write(folder.join("notes.txt"), b"mine").expect("the person's file");
    let (_, record) = install(&scratch, UNTICK_KEY, (&setting, &folder), ("1.2.0", false));
    assert_eq!(names_in(&folder), ["hexway.exe", "install.ini", "notes.txt"], "hexpick.exe and its kept copy went");
    assert_eq!(entries(&scratch), ["Hexway.lnk"], "both of Hexpick's entries went");
    assert!(hexpick_record(&record).is_none(), "no longer recorded: {record:?}");
    let said = report(&scratch);
    assert!(said.contains("hexway: Hexpick: Remove"), "{said}");
}

#[test]
fn the_uninstaller_removes_both_programs_and_every_entry() {
    let scratch = ScratchFolder::new("setup_module_uninstall");
    let _key = ScratchKey::new(UNINSTALL_KEY);
    let (setting, folder) = setting_and_folder(&scratch);
    install(&scratch, UNINSTALL_KEY, (&setting, &folder), ("1.1.0", true));
    let state = scratch.path.join("state.ini");
    let links = ["Start menu", "Desktop"].map(|name| Some(scratch.path.join(name)));
    let uninstaller = scratch.path.join("Temp").join("hexway-uninstall-test.exe");
    let left = uninstall_on_scratch(&folder, &uninstaller, UNINSTALL_KEY, &state, links);
    assert_eq!(left.stopped, None, "{left:?}");
    assert!(!folder.exists() && left.folder_left.is_none(), "{left:?}");
    for place in ["Start menu", "Desktop"] {
        assert!(names_in(&scratch.path.join(place)).is_empty(), "{place}: every entry went");
    }
}

#[test]
fn every_scratch_key_stays_under_the_test_root() {
    for key in [FRESH_KEY, UNTICKED_KEY, UPDATE_KEY, UNTICK_KEY, UNINSTALL_KEY, ADDED_KEY] {
        assert!(key.starts_with(SCRATCH_ROOT) && key.starts_with(r"Software\HexwayTest"), "{key}");
    }
}
