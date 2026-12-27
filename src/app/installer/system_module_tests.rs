//! Hexpick, Hexsnap and Hexspan installed beside Hexway, end to end through
//! Setup's own hands on scratch places (`system_run_harness.rs`), as the
//! modules page leaves the run: any one alone or all, each placing its
//! program and its Start menu entry; an update keeps what is installed, never putting
//! back an entry the person deleted, and adds a module beside Hexway's entry
//! only, and takes away an older build's entry its record lists that still
//! opens its program; unticking one takes its program and entry away and
//! nothing else;
//! and the uninstaller removes every program and every entry. Each scratch
//! key goes with its test, even one that fails.

// -- Std Imports --
use std::path::{Path, PathBuf};

// -- Crate Imports --
use super::facts::{SetupFacts, SetupPlaces, gather};
use super::link_plan::link_plan;
use super::module_run::{ModuleRun, RunPrograms, module_wish};
use super::steps::RunEnd;
use super::scratch_key_harness::{SCRATCH_ROOT, ScratchKey};
use super::system_run_harness::{
    installed, job_for, made, names_in, outside, payload, places, program_named, report, run_programs, updated,
};
use crate::app::install_folder::{resolved_folder, trusted_record_against};
use crate::app::start_with_windows::SignInReadings;
use crate::app::uninstall::scratch_harness::ScratchFolder;
use crate::app::uninstall::scratch_uninstall::uninstall_on_scratch;
use crate::config::{INSTALL_RECORD_FILE_NAME, InstallRecord, MODULE_PROGRAMS, ProgramRecord, save_install_record};
use crate::platform::{ComApartment, shortcut_target, write_program_shortcut, write_shortcut};
use crate::ui::InstallerFlow;

/// Keys no one else uses, one per test, each under its own root.
const FRESH_KEY: &str = r"Software\HexwayTestScratchSetupRunModuleFresh\Hexway";
const ALONE_KEY: &str = r"Software\HexwayTestScratchSetupRunModuleAlone\Hexway";
const UNTICKED_KEY: &str = r"Software\HexwayTestScratchSetupRunModuleUnticked\Hexway";
const UPDATE_KEY: &str = r"Software\HexwayTestScratchSetupRunModuleUpdate\Hexway";
const UNTICK_KEY: &str = r"Software\HexwayTestScratchSetupRunModuleUntick\Hexway";
const UNINSTALL_KEY: &str = r"Software\HexwayTestScratchSetupRunModuleUninstall\Hexway";
const ADDED_KEY: &str = r"Software\HexwayTestScratchSetupRunModuleAdded\Hexway";
const STALE_KEY: &str = r"Software\HexwayTestScratchSetupRunModuleStale\Hexway";

/// The boxes of Hexpick, Hexsnap, Hexspan and Hexboard, in Setup's order.
const ALL: [bool; 4] = [true, true, true, true];
const PICK_ONLY: [bool; 4] = [true, false, false, false];
const SNAP_ONLY: [bool; 4] = [false, true, false, false];
const SPAN_ONLY: [bool; 4] = [false, false, true, false];
pub(super) const NEITHER: [bool; 4] = [false, false, false, false];

/// A folder picked under the scratch folder, and Setup's own default.
pub(super) fn setting_and_folder(scratch: &ScratchFolder) -> (SetupPlaces, PathBuf) {
    let setting = SetupPlaces::new(&scratch.path.join("Unused").join("Hexway"), places(scratch));
    (setting, resolved_folder(&made(scratch, "Apps")).expect("scratch").join("Hexway"))
}

/// Run Setup at `version` over `folder`, each module as `ticked` says and
/// the Start menu box ticked: what it found, and the record it left.
pub(super) fn install(
    scratch: &ScratchFolder,
    key: &str,
    places: (&SetupPlaces, &Path),
    version_and_ticks: (&'static str, [bool; 4]),
) -> (SetupFacts, InstallRecord) {
    install_with_start(scratch, key, places, version_and_ticks, true)
}

/// `install`, the Start menu box as `start_menu` says.
fn install_with_start(
    scratch: &ScratchFolder,
    key: &str,
    (setting, folder): (&SetupPlaces, &Path),
    (version, ticked): (&'static str, [bool; 4]),
    start_menu: bool,
) -> (SetupFacts, InstallRecord) {
    let hexway = payload(version, version.as_bytes());
    let facts = gather(hexway, folder.to_path_buf(), setting, &SignInReadings::default());
    let modules = MODULE_PROGRAMS.iter().zip(ticked).map(|(module, ticked)| {
        let installed = facts.record.as_ref().is_some_and(|record| record.lists(module));
        let program = module.file.map(|file| program_named(file, version, format!("{} {version}", module.token).as_bytes()));
        ModuleRun { module, program, installed, wish: module_wish(installed, ticked) }
    });
    let programs = RunPrograms { hexway, modules: modules.collect(), delete_history: false };
    let mut job = job_for(&facts);
    job.links = link_plan(facts.flow, start_menu, true);
    let (end, _) = run_programs(programs, facts.clone(), outside(scratch, key), &job);
    assert!(matches!(end, RunEnd::Finished(_)), "{end:?}\n{}", report(scratch));
    (facts, trusted_record_against(folder, None).expect("the record names its folder"))
}

/// The Start menu entries in the scratch Start menu.
pub(super) fn entries(scratch: &ScratchFolder) -> Vec<String> {
    names_in(&scratch.path.join("Start menu"))
}

pub(super) fn record_of<'a>(record: &'a InstallRecord, token: &str) -> Option<&'a ProgramRecord> {
    record.programs.iter().find(|program| program.token == token)
}

#[test]
fn a_fresh_install_with_all_places_each_program_and_its_own_entry() {
    let scratch = ScratchFolder::new("setup_module_fresh");
    let _key = ScratchKey::new(FRESH_KEY);
    let (setting, folder) = setting_and_folder(&scratch);
    let (facts, record) = install(&scratch, FRESH_KEY, (&setting, &folder), ("1.1.0", ALL));
    assert_eq!(facts.flow, InstallerFlow::Install);
    let placed = installed(&["hexpick.exe", "hexsnap.exe", "hexspan.exe", "hexway.exe", "install.ini"]);
    assert_eq!(names_in(&folder), placed, "no staging left");
    assert!(std::fs::read(folder.join("hexsnap.exe")).expect("placed").ends_with(b"hexsnap 1.1.0"));
    assert!(std::fs::read(folder.join("hexspan.exe")).expect("placed").ends_with(b"hexspan 1.1.0"));
    assert_eq!(entries(&scratch), ["Hexpick.lnk", "Hexsnap.lnk", "Hexspan.lnk", "Hexway.lnk"]);
    let programs = [("Hexpick.lnk", "hexpick.exe"), ("Hexsnap.lnk", "hexsnap.exe"), ("Hexspan.lnk", "hexspan.exe")];
    for (entry, program) in programs {
        let link = scratch.path.join("Start menu").join(entry);
        assert_eq!(shortcut_target(&link), Some(folder.join(program)), "{entry}");
    }
    assert_eq!(names_in(&scratch.path.join("Desktop")), ["Hexway.lnk"], "a module has no desktop shortcut");
    for (token, file, entry) in [
        ("hexpick", "hexpick.exe", "Hexpick.lnk"),
        ("hexsnap", "hexsnap.exe", "Hexsnap.lnk"),
        ("hexspan", "hexspan.exe", "Hexspan.lnk"),
    ] {
        let module = record_of(&record, token).expect("recorded");
        assert_eq!((module.files.clone(), module.shortcuts.clone()), (vec![file.to_owned()], vec![entry.to_owned()]));
    }
    assert!(!record.interrupted());
}

#[test]
fn either_module_installs_alone_and_neither_leaves_hexway_alone() {
    for (name, ticks, file, entry) in [
        ("setup_module_pick_alone", PICK_ONLY, "hexpick.exe", "Hexpick.lnk"),
        ("setup_module_snap_alone", SNAP_ONLY, "hexsnap.exe", "Hexsnap.lnk"),
        ("setup_module_span_alone", SPAN_ONLY, "hexspan.exe", "Hexspan.lnk"),
    ] {
        let scratch = ScratchFolder::new(name);
        let _key = ScratchKey::new(ALONE_KEY);
        let (setting, folder) = setting_and_folder(&scratch);
        let (_, record) = install(&scratch, ALONE_KEY, (&setting, &folder), ("1.1.0", ticks));
        assert_eq!(names_in(&folder), installed(&[file, "hexway.exe", "install.ini"]), "{name}");
        assert_eq!(entries(&scratch), [entry, "Hexway.lnk"], "{name}");
        assert_eq!(record.programs.len(), 2, "{name}: Hexway and the one module");
    }
    let scratch = ScratchFolder::new("setup_module_unticked");
    let _key = ScratchKey::new(UNTICKED_KEY);
    let (setting, folder) = setting_and_folder(&scratch);
    let (_, record) = install(&scratch, UNTICKED_KEY, (&setting, &folder), ("1.1.0", NEITHER));
    assert_eq!(names_in(&folder), installed(&["hexway.exe", "install.ini"]));
    assert_eq!(entries(&scratch), ["Hexway.lnk"]);
    for token in ["hexpick", "hexsnap", "hexspan"] {
        assert!(record_of(&record, token).is_none(), "{token}");
    }
}

#[test]
fn an_update_keeps_all_and_never_puts_back_an_entry_the_person_deleted() {
    let scratch = ScratchFolder::new("setup_module_update");
    let _key = ScratchKey::new(UPDATE_KEY);
    let (setting, folder) = setting_and_folder(&scratch);
    install(&scratch, UPDATE_KEY, (&setting, &folder), ("1.1.0", ALL));
    for entry in ["Hexspan.lnk", "Hexsnap.lnk"] {
        std::fs::remove_file(scratch.path.join("Start menu").join(entry)).expect("the person deletes it");
    }
    let (facts, record) = install(&scratch, UPDATE_KEY, (&setting, &folder), ("1.2.0", ALL));
    assert_eq!(facts.flow, InstallerFlow::Update);
    for program in ["hexpick", "hexsnap", "hexspan"] {
        let placed = std::fs::read(folder.join(format!("{program}.exe"))).expect("updated");
        assert!(placed.ends_with(format!("{program} 1.2.0").as_bytes()), "{program}");
    }
    assert_eq!(entries(&scratch), ["Hexpick.lnk", "Hexway.lnk"], "Hexsnap's and Hexspan's entries stay deleted");
    for token in ["hexsnap", "hexspan"] {
        let kept = record_of(&record, token).expect("still recorded");
        assert_eq!((kept.version.as_str(), kept.shortcuts.len()), ("1.2.0", 0), "{token}");
    }
    let names = names_in(&folder);
    let placed = updated(&["hexpick.exe", "hexsnap.exe", "hexspan.exe", "hexway.exe", "install.ini"]);
    assert_eq!(names, placed, "no staging left, the version before kept");
}

#[test]
fn an_update_that_adds_hexsnap_writes_its_entry_beside_hexway_s_and_none_when_hexway_has_none() {
    let scratch = ScratchFolder::new("setup_module_added");
    let _key = ScratchKey::new(ADDED_KEY);
    let (setting, folder) = setting_and_folder(&scratch);
    install(&scratch, ADDED_KEY, (&setting, &folder), ("1.1.0", PICK_ONLY));
    let (facts, record) = install(&scratch, ADDED_KEY, (&setting, &folder), ("1.2.0", ALL));
    assert_eq!(facts.flow, InstallerFlow::Update);
    assert_eq!(entries(&scratch), ["Hexpick.lnk", "Hexsnap.lnk", "Hexspan.lnk", "Hexway.lnk"]);
    assert_eq!(record_of(&record, "hexsnap").expect("added").shortcuts, ["Hexsnap.lnk"]);
    assert_eq!(record_of(&record, "hexspan").expect("added").shortcuts, ["Hexspan.lnk"]);
    let bare = ScratchFolder::new("setup_module_added_bare");
    let (setting, folder) = setting_and_folder(&bare);
    install_with_start(&bare, ADDED_KEY, (&setting, &folder), ("1.1.0", NEITHER), false);
    let (_, record) = install(&bare, ADDED_KEY, (&setting, &folder), ("1.2.0", SPAN_ONLY));
    assert!(entries(&bare).is_empty(), "Hexway has no entry, so Hexspan gets none");
    assert!(record_of(&record, "hexspan").expect("added").shortcuts.is_empty());
    assert_eq!(names_in(&folder), updated(&["hexspan.exe", "hexway.exe", "install.ini"]));
}

#[test]
fn an_update_takes_away_an_old_entry_hexpick_s_record_lists_that_still_opens_hexpick() {
    let _apartment = ComApartment::enter_multithreaded();
    for (name, ticks) in [("setup_module_stale_pick", PICK_ONLY), ("setup_module_stale_all", ALL)] {
        let scratch = ScratchFolder::new(name);
        let _key = ScratchKey::new(STALE_KEY);
        let (setting, folder) = setting_and_folder(&scratch);
        install(&scratch, STALE_KEY, (&setting, &folder), ("1.1.0", PICK_ONLY));
        // An older build's measure entry, and a link of the person's own,
        // both listed in Hexpick's record.
        let start_menu = scratch.path.join("Start menu");
        let (measure, mine) = (start_menu.join("Hexspan.lnk"), scratch.path.join("mine.exe"));
        let older = write_program_shortcut(&measure, &folder.join("hexpick.exe"), &folder, "Hexspan", ("--measure", 0));
        older.expect("an older build's entry");
        write_shortcut(&start_menu.join("Mine.lnk"), &mine, &scratch.path, "Mine").expect("the person's own");
        let mut record = trusted_record_against(&folder, None).expect("recorded");
        let hexpick = record.programs.iter_mut().find(|program| program.token == "hexpick").expect("Hexpick");
        hexpick.shortcuts.extend(["Hexspan.lnk".to_owned(), "Mine.lnk".to_owned()]);
        save_install_record(&folder.join(INSTALL_RECORD_FILE_NAME), &record).expect("saved");
        let (facts, record) = install(&scratch, STALE_KEY, (&setting, &folder), ("1.2.0", ticks));
        assert_eq!(facts.flow, InstallerFlow::Update);
        assert_eq!(record_of(&record, "hexpick").expect("kept").shortcuts, ["Hexpick.lnk"], "{name}");
        assert_eq!(shortcut_target(&start_menu.join("Mine.lnk")), Some(mine), "{name}: not Hexpick's, never taken");
        if ticks == PICK_ONLY {
            assert_eq!(entries(&scratch), ["Hexpick.lnk", "Hexway.lnk", "Mine.lnk"], "the old entry went");
        } else {
            assert_eq!(entries(&scratch), ["Hexpick.lnk", "Hexsnap.lnk", "Hexspan.lnk", "Hexway.lnk", "Mine.lnk"]);
            assert_eq!(shortcut_target(&measure), Some(folder.join("hexspan.exe")), "Hexspan's own now");
            assert_eq!(record_of(&record, "hexspan").expect("added").shortcuts, ["Hexspan.lnk"]);
        }
        assert_eq!(shortcut_target(&start_menu.join("Hexpick.lnk")), Some(folder.join("hexpick.exe")), "{name}");
    }
}

#[test]
fn unticking_an_installed_module_removes_its_program_and_entry_and_leaves_the_others() {
    let scratch = ScratchFolder::new("setup_module_untick");
    let _key = ScratchKey::new(UNTICK_KEY);
    let (setting, folder) = setting_and_folder(&scratch);
    install(&scratch, UNTICK_KEY, (&setting, &folder), ("1.1.0", ALL));
    // A file of the person's beside the programs, standing for what Setup
    // never touches; the modules' settings live outside the install folder.
    std::fs::write(folder.join("notes.txt"), b"mine").expect("the person's file");
    let (_, record) = install(&scratch, UNTICK_KEY, (&setting, &folder), ("1.2.0", [true, false, true, false]));
    let names = names_in(&folder);
    assert_eq!(names, updated(&["hexpick.exe", "hexspan.exe", "hexway.exe", "install.ini", "notes.txt"]), "hexsnap.exe went");
    assert_eq!(entries(&scratch), ["Hexpick.lnk", "Hexspan.lnk", "Hexway.lnk"], "Hexsnap's entry went alone");
    assert!(record_of(&record, "hexsnap").is_none(), "no longer recorded: {record:?}");
    assert!(record_of(&record, "hexpick").is_some() && record_of(&record, "hexspan").is_some());
    assert!(report(&scratch).contains("hexway: Hexsnap: Remove"), "{}", report(&scratch));
    let (_, record) = install(&scratch, UNTICK_KEY, (&setting, &folder), ("1.2.0", SPAN_ONLY));
    let names = names_in(&folder);
    assert_eq!(names, updated(&["hexspan.exe", "hexway.exe", "install.ini", "notes.txt"]), "hexpick.exe and its kept copy went");
    assert_eq!(entries(&scratch), ["Hexspan.lnk", "Hexway.lnk"], "Hexpick's entry went, Hexspan's stays");
    assert!(record_of(&record, "hexpick").is_none(), "no longer recorded: {record:?}");
    assert!(record_of(&record, "hexspan").is_some());
    let said = report(&scratch);
    assert!(said.contains("hexway: Hexpick: Remove") && said.contains("hexway: Hexspan: Place"), "{said}");
    let (_, record) = install(&scratch, UNTICK_KEY, (&setting, &folder), ("1.2.0", NEITHER));
    assert_eq!(names_in(&folder), updated(&["hexway.exe", "install.ini", "notes.txt"]));
    assert_eq!(entries(&scratch), ["Hexway.lnk"]);
    assert!(record_of(&record, "hexspan").is_none());
}

#[test]
fn the_uninstaller_removes_every_program_and_every_entry() {
    for (name, ticks) in [
        ("setup_module_uninstall_all", ALL),
        ("setup_module_uninstall_snap", SNAP_ONLY),
        ("setup_module_uninstall_span", SPAN_ONLY),
    ] {
        let scratch = ScratchFolder::new(name);
        let _key = ScratchKey::new(UNINSTALL_KEY);
        let (setting, folder) = setting_and_folder(&scratch);
        install(&scratch, UNINSTALL_KEY, (&setting, &folder), ("1.1.0", ticks));
        let state = scratch.path.join("state.ini");
        let links = ["Start menu", "Desktop"].map(|name| Some(scratch.path.join(name)));
        let uninstaller = scratch.path.join("Temp").join("hexway-uninstall-test.exe");
        let left = uninstall_on_scratch(&folder, &uninstaller, UNINSTALL_KEY, &state, links);
        assert_eq!(left.stopped, None, "{name}: {left:?}");
        assert!(!folder.exists() && left.folder_left.is_none(), "{name}: {left:?}");
        for place in ["Start menu", "Desktop"] {
            assert!(names_in(&scratch.path.join(place)).is_empty(), "{name} {place}: every entry went");
        }
    }
}

#[test]
fn every_scratch_key_stays_under_the_test_root() {
    for key in [FRESH_KEY, ALONE_KEY, UNTICKED_KEY, UPDATE_KEY, UNTICK_KEY, UNINSTALL_KEY, ADDED_KEY, STALE_KEY] {
        assert!(key.starts_with(SCRATCH_ROOT) && key.starts_with(r"Software\HexwayTest"), "{key}");
    }
}
