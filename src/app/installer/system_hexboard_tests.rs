//! Hexboard, which Setup adds and takes away with no program of its own, end
//! to end through Setup's own hands on scratch places: listed with Hexway's
//! own program and no entry, asking before it records again; kept by an
//! update; taken away alone, its history left unless asked; and a run that
//! fails, is stopped or dies leaving everything as it was.

// -- Std Imports --
use std::path::{Path, PathBuf};

// -- Crate Imports --
use super::facts::{SetupFacts, SetupPlaces, gather};
use super::module_run::{ModuleRun, RunPrograms, module_wish};
use super::module_settle::HexboardPlaces;
use super::steps::{RunEnd, SetupHands, SwapFailure, run_install};
use super::system_module_tests::{NEITHER, entries, install, record_of, setting_and_folder};
use super::system_run_harness::{
    ScratchHands, ScratchKey, SCRATCH_ROOT, hands_for, hexboard_places, job_for, names_in, outside, payload, report,
};
use crate::app::install_folder::trusted_record_against;
use crate::app::start_with_windows::SignInReadings;
use crate::app::uninstall::scratch_harness::ScratchFolder;
use crate::config::{HEXBOARD_PROGRAM, InstallRecord};
use crate::platform::ComApartment;
use crate::ui::ModulesUndone;

const ADD_KEY: &str = r"Software\HexwayTestScratchSetupRunBoardAdd\Hexway";
const CONSENT_KEY: &str = r"Software\HexwayTestScratchSetupRunBoardConsent\Hexway";
const REFUSED_KEY: &str = r"Software\HexwayTestScratchSetupRunBoardRefused\Hexway";
const DELETE_KEY: &str = r"Software\HexwayTestScratchSetupRunBoardDelete\Hexway";
const FAILED_KEY: &str = r"Software\HexwayTestScratchSetupRunBoardFailed\Hexway";
const DIED_KEY: &str = r"Software\HexwayTestScratchSetupRunBoardDied\Hexway";
const EXACT_KEY: &str = r"Software\HexwayTestScratchSetupRunBoardExact\Hexway";
const HELD_KEY: &str = r"Software\HexwayTestScratchSetupRunBoardHeld\Hexway";

const BOARD_ONLY: [bool; 4] = [false, false, false, true];

/// A `settings.ini` of someone who said yes, and a store with an item.
fn used_before(scratch: &ScratchFolder) -> (PathBuf, PathBuf) {
    let places = hexboard_places(scratch);
    let (settings, store) = (places.settings.expect("scratch"), places.store.expect("scratch"));
    std::fs::create_dir_all(settings.parent().expect("a folder")).expect("scratch");
    std::fs::create_dir_all(store.join("items")).expect("scratch");
    std::fs::write(&settings, "[hexboard]\r\nschema = 1\r\n\r\n[history]\r\ncapture = true\r\nmax_items = 40\r\n").expect("scratch");
    std::fs::write(store.join("key.hbk"), b"sealed").expect("scratch");
    std::fs::write(store.join("index.hbx"), b"sealed").expect("scratch");
    std::fs::write(store.join("items").join("00000000000000aa.hbi"), b"sealed").expect("scratch");
    (settings, store)
}

/// The hands of a run of `version` over `folder` with Hexboard as `ticked`,
/// the history asked to go as `delete_history`.
fn hands(
    scratch: &ScratchFolder,
    key: &str,
    (setting, folder): (&SetupPlaces, &Path),
    (version, ticked, delete_history): (&'static str, bool, bool),
) -> (SetupFacts, ScratchHands) {
    let hexway = payload(version, version.as_bytes());
    let facts = gather(hexway, folder.to_path_buf(), setting, &SignInReadings::default());
    let installed = facts.record.as_ref().is_some_and(|record| record.lists(&HEXBOARD_PROGRAM));
    let board = ModuleRun { module: &HEXBOARD_PROGRAM, program: None, installed, wish: module_wish(installed, ticked) };
    let programs = RunPrograms { hexway, modules: vec![board], delete_history };
    let hands = hands_for(programs, facts.clone(), outside(scratch, key), &job_for(&facts));
    (facts, hands)
}

fn recorded(folder: &Path) -> InstallRecord {
    trusted_record_against(folder, None).expect("the record names its folder")
}

fn record_bytes(folder: &Path) -> Vec<u8> {
    std::fs::read(folder.join("install.ini")).expect("the record")
}

#[test]
fn it_is_added_kept_and_taken_away_with_no_file_and_no_entry() {
    let scratch = ScratchFolder::new("setup_board_add");
    let _key = ScratchKey::new(ADD_KEY);
    let (setting, folder) = setting_and_folder(&scratch);
    for (version, ticks, listed) in [("1.4.0", BOARD_ONLY, true), ("1.4.1", BOARD_ONLY, true), ("1.4.1", BOARD_ONLY, true), ("1.4.1", NEITHER, false)] {
        let (_, record) = install(&scratch, ADD_KEY, (&setting, &folder), (version, ticks));
        assert_eq!(names_in(&folder), ["hexway.exe", "install.ini"], "{version}: no file placed or missed");
        assert_eq!(entries(&scratch), ["Hexway.lnk"]);
        assert!(!record.interrupted());
        let board = record_of(&record, "hexboard");
        assert_eq!(board.is_some(), listed, "{version}");
        if let Some(board) = board {
            assert_eq!(board.version, version, "Setup's own version");
            assert!(board.shortcuts.is_empty(), "{board:?}");
            let hexway = record_of(&record, "hexway").expect("listed");
            assert_eq!((&board.files, &board.sha256), (&hexway.files, &hexway.sha256), "the program it is part of");
        }
    }
    assert!(!scratch.path.join("Roaming").exists() && !scratch.path.join("Local").exists(), "nothing of it made");
}

#[test]
fn adding_it_again_asks_before_it_records_and_keeping_it_changes_nothing() {
    let scratch = ScratchFolder::new("setup_board_consent");
    let _key = ScratchKey::new(CONSENT_KEY);
    let (setting, folder) = setting_and_folder(&scratch);
    let (settings, store) = used_before(&scratch);
    let said_yes = std::fs::read_to_string(&settings).expect("scratch");
    // An install before left its settings: the yes in them is not this one.
    install(&scratch, CONSENT_KEY, (&setting, &folder), ("1.4.0", BOARD_ONLY));
    let asked_again = std::fs::read_to_string(&settings).expect("kept");
    assert_eq!(asked_again, said_yes.replace("capture = true", "capture = false"), "that line alone");
    std::fs::write(&settings, &said_yes).expect("the person says yes");
    install(&scratch, CONSENT_KEY, (&setting, &folder), ("1.4.1", BOARD_ONLY));
    assert_eq!(std::fs::read_to_string(&settings).expect("kept"), said_yes, "an update keeps the yes");
    install(&scratch, CONSENT_KEY, (&setting, &folder), ("1.4.1", NEITHER));
    assert_eq!(std::fs::read_to_string(&settings).expect("kept"), said_yes, "taking it away touches no data");
    assert_eq!(names_in(&store), ["index.hbx", "items", "key.hbk"], "the history stays");
    install(&scratch, CONSENT_KEY, (&setting, &folder), ("1.4.1", BOARD_ONLY));
    assert_eq!(std::fs::read_to_string(&settings).expect("kept"), asked_again, "added again, it asks");
    assert_eq!(names_in(&store), ["index.hbx", "items", "key.hbk"], "with what it kept");
}

#[test]
fn it_is_not_listed_when_its_recording_cannot_be_turned_off() {
    let scratch = ScratchFolder::new("setup_board_refused");
    let _key = ScratchKey::new(REFUSED_KEY);
    let (setting, folder) = setting_and_folder(&scratch);
    let (settings, _) = used_before(&scratch);
    let damaged: &[u8] = b"[history]\r\ncapture = true\r\n; \xff\xfe\x81\r\n";
    std::fs::write(&settings, damaged).expect("scratch");
    let (_, record) = install(&scratch, REFUSED_KEY, (&setting, &folder), ("1.4.0", BOARD_ONLY));
    assert!(record_of(&record, "hexboard").is_none() && record.version == "1.4.0", "the install stands without it");
    assert_eq!(std::fs::read(&settings).expect("kept"), damaged);
    let said = report(&scratch);
    assert!(said.contains("hexway: turning Hexboard's recording off until the person says yes: failed: "), "{said}");
    // Nor when Windows names no folder to look in.
    let (facts, mut nowhere) = hands(&scratch, REFUSED_KEY, (&setting, &folder), ("1.4.1", true, false));
    nowhere.0.outside.hexboard = HexboardPlaces::default();
    let RunEnd::Finished(case) = run_install(&mut nowhere, &job_for(&facts)) else { panic!("it stands") };
    assert_eq!(case.modules, ModulesUndone { not_added: true, history_left: false });
    assert!(!recorded(&folder).lists(&HEXBOARD_PROGRAM));
}

#[test]
fn the_history_goes_only_when_asked_and_only_with_it() {
    let _apartment = ComApartment::enter_multithreaded();
    let scratch = ScratchFolder::new("setup_board_delete");
    let _key = ScratchKey::new(DELETE_KEY);
    let (setting, folder) = setting_and_folder(&scratch);
    install(&scratch, DELETE_KEY, (&setting, &folder), ("1.4.0", BOARD_ONLY));
    let (settings, store) = used_before(&scratch);
    let local = store.parent().expect("a folder").to_path_buf();
    std::fs::write(local.join("state.ini"), b"[state]\r\n").expect("scratch");
    // Asked, but Hexboard stays.
    let (facts, mut kept) = hands(&scratch, DELETE_KEY, (&setting, &folder), ("1.4.1", true, true));
    assert!(matches!(run_install(&mut kept, &job_for(&facts)), RunEnd::Finished(_)));
    assert!(store.join("key.hbk").exists(), "it stays, and so does its history");
    // Asked and taken away, a Hexway running again.
    let (_, mut late) = hands(&scratch, DELETE_KEY, (&setting, &folder), ("1.4.1", false, true));
    assert_eq!(late.0.settle_modules(true), ModulesUndone { not_added: false, history_left: true });
    assert!(store.join("key.hbk").exists());
    assert!(report(&scratch).contains("hexway: the clipboard history stays: Hexway runs again"));
    // Asked and taken away, one file held by another program.
    use std::os::windows::fs::OpenOptionsExt;
    let held = std::fs::OpenOptions::new().read(true).share_mode(1).open(store.join("key.hbk")).expect("held");
    let (facts, mut gone) = hands(&scratch, DELETE_KEY, (&setting, &folder), ("1.4.1", false, true));
    let RunEnd::Finished(case) = run_install(&mut gone, &job_for(&facts)) else { panic!("a failure undoes nothing") };
    assert_eq!(case.modules, ModulesUndone { not_added: false, history_left: true }, "and is said");
    assert!(!recorded(&folder).lists(&HEXBOARD_PROGRAM));
    let said = report(&scratch);
    assert!(said.contains("hexway: the clipboard history is deleted but for 1 files that would not go"), "{said}");
    drop(held);
    // Added again and taken away: the rest goes.
    install(&scratch, DELETE_KEY, (&setting, &folder), ("1.4.1", BOARD_ONLY));
    let (facts, mut gone) = hands(&scratch, DELETE_KEY, (&setting, &folder), ("1.4.1", false, true));
    let RunEnd::Finished(case) = run_install(&mut gone, &job_for(&facts)) else { panic!("it stands") };
    assert_eq!(case.modules, ModulesUndone::default());
    assert!(!store.exists() && local.join("state.ini").exists() && settings.exists(), "the store alone went");
}

#[test]
fn a_stopped_a_failed_and_an_undone_run_leave_the_record_the_files_and_the_history() {
    use std::os::windows::fs::OpenOptionsExt;
    let _apartment = ComApartment::enter_multithreaded();
    for (name, before, ticked) in [("setup_board_failed_remove", BOARD_ONLY, false), ("setup_board_failed_add", NEITHER, true)] {
        let scratch = ScratchFolder::new(name);
        let _key = ScratchKey::new(FAILED_KEY);
        let (setting, folder) = setting_and_folder(&scratch);
        install(&scratch, FAILED_KEY, (&setting, &folder), ("1.4.0", before));
        let (settings, store) = used_before(&scratch);
        let (record, program) = (record_bytes(&folder), std::fs::read(folder.join("hexway.exe")).expect("installed"));
        let said_yes = std::fs::read(&settings).expect("scratch");
        let unchanged = |what: &str| {
            assert_eq!(names_in(&folder), ["hexway.exe", "install.ini"], "{name}, {what}");
            assert!(record_bytes(&folder) == record, "{name}, {what}: the record byte for byte");
            assert!(std::fs::read(folder.join("hexway.exe")).expect("there") == program, "{name}, {what}");
            assert!(std::fs::read(&settings).expect("there") == said_yes, "{name}, {what}: its settings");
            assert_eq!(names_in(&store), ["index.hbx", "items", "key.hbk"], "{name}, {what}: its history");
        };
        let run = ("1.4.1", ticked, true);
        let (facts, mut stopped) = hands(&scratch, FAILED_KEY, (&setting, &folder), run);
        stopped.0.link.stop.store(true, std::sync::atomic::Ordering::SeqCst);
        assert_eq!(run_install(&mut stopped, &job_for(&facts)), RunEnd::Cancelled);
        unchanged("cancelled");
        // Held past every retry, so the swap cannot land.
        let held = std::fs::OpenOptions::new().read(true).share_mode(3).open(folder.join("hexway.exe")).expect("held");
        let (_, mut failed) = hands(&scratch, FAILED_KEY, (&setting, &folder), run);
        failed.0.stage().expect("staged");
        failed.0.mark_installing().expect("under way");
        assert_eq!(failed.0.swap(), Err(SwapFailure::InUse));
        failed.0.restore_record();
        failed.0.unstage();
        drop(held);
        unchanged("a swap that failed");
        // Past the swap, a step before the commit's end failed.
        let (_, mut undone) = hands(&scratch, FAILED_KEY, (&setting, &folder), run);
        undone.0.stage().expect("staged");
        undone.0.mark_installing().expect("under way");
        undone.0.swap().expect("swapped");
        undone.0.finish_record().expect("written");
        undone.0.unswap();
        undone.0.restore_record();
        undone.0.unstage();
        unchanged("undone past the swap");
    }
}

#[test]
fn a_run_that_dies_keeps_an_installed_one_listed_and_never_lists_one_it_was_adding() {
    for (name, before, ticked, listed) in [
        ("setup_board_died_remove", BOARD_ONLY, false, true),
        ("setup_board_died_keep", BOARD_ONLY, true, true),
        ("setup_board_died_add", NEITHER, true, false),
    ] {
        let scratch = ScratchFolder::new(name);
        let _key = ScratchKey::new(DIED_KEY);
        let (setting, folder) = setting_and_folder(&scratch);
        install(&scratch, DIED_KEY, (&setting, &folder), ("1.4.0", before));
        let (_, store) = used_before(&scratch);
        let (_, mut dies) = hands(&scratch, DIED_KEY, (&setting, &folder), ("1.4.1", ticked, true));
        dies.0.stage().expect("staged");
        dies.0.mark_installing().expect("under way");
        assert_eq!(recorded(&folder).lists(&HEXBOARD_PROGRAM), listed, "{name}: before the swap");
        dies.0.swap().expect("swapped");
        drop(dies);
        let record = recorded(&folder);
        assert!(record.interrupted());
        assert_eq!(record.lists(&HEXBOARD_PROGRAM), listed, "{name}: after it");
        assert!(store.join("key.hbk").exists(), "{name}: its history stays");
    }
}

#[test]
fn a_run_that_dies_with_the_record_exact_and_the_modules_not_settled_records_and_deletes_nothing() {
    for (name, before, ticked) in [("setup_board_exact_add", NEITHER, true), ("setup_board_exact_remove", BOARD_ONLY, false)] {
        let scratch = ScratchFolder::new(name);
        let _key = ScratchKey::new(EXACT_KEY);
        let (setting, folder) = setting_and_folder(&scratch);
        install(&scratch, EXACT_KEY, (&setting, &folder), ("1.4.0", before));
        let (settings, store) = used_before(&scratch);
        let said_yes = std::fs::read(&settings).expect("scratch");
        let (_, mut dies) = hands(&scratch, EXACT_KEY, (&setting, &folder), ("1.4.1", ticked, true));
        dies.0.stage().expect("staged");
        dies.0.mark_installing().expect("under way");
        dies.0.swap().expect("swapped");
        dies.0.finish_record().expect("written");
        drop(dies);
        let record = recorded(&folder);
        assert!(!record.interrupted() && record.version == "1.4.1", "{name}");
        assert!(!record.lists(&HEXBOARD_PROGRAM), "{name}: the old yes in its settings serves no one");
        assert!(std::fs::read(&settings).expect("kept") == said_yes, "{name}");
        assert_eq!(names_in(&store), ["index.hbx", "items", "key.hbk"], "{name}");
        // The next run that adds it still turns the old yes off first.
        install(&scratch, EXACT_KEY, (&setting, &folder), ("1.4.1", BOARD_ONLY));
        assert!(recorded(&folder).lists(&HEXBOARD_PROGRAM), "{name}");
        assert!(std::fs::read_to_string(&settings).expect("kept").contains("capture = false"), "{name}");
    }
}

#[test]
fn a_record_that_cannot_be_saved_again_leaves_it_out_with_recording_off_and_says_so() {
    use std::os::windows::fs::OpenOptionsExt;
    let scratch = ScratchFolder::new("setup_board_held");
    let _key = ScratchKey::new(HELD_KEY);
    let (setting, folder) = setting_and_folder(&scratch);
    install(&scratch, HELD_KEY, (&setting, &folder), ("1.4.0", NEITHER));
    let (settings, _) = used_before(&scratch);
    let before = record_bytes(&folder);
    let (_, mut adds) = hands(&scratch, HELD_KEY, (&setting, &folder), ("1.4.0", true, false));
    // Readable, and not to be replaced.
    let held = std::fs::OpenOptions::new().read(true).share_mode(1).open(folder.join("install.ini")).expect("held");
    assert_eq!(adds.0.settle_modules(false), ModulesUndone { not_added: true, history_left: false });
    drop(held);
    assert!(record_bytes(&folder) == before && !recorded(&folder).lists(&HEXBOARD_PROGRAM));
    assert!(std::fs::read_to_string(&settings).expect("kept").contains("capture = false"), "off before it is listed");
    assert!(report(&scratch).contains("hexway: listing the added modules in install.ini: failed: "));
}

#[test]
fn every_scratch_key_stays_under_the_test_root() {
    for key in [ADD_KEY, CONSENT_KEY, REFUSED_KEY, DELETE_KEY, FAILED_KEY, DIED_KEY, EXACT_KEY, HELD_KEY] {
        assert!(key.starts_with(SCRATCH_ROOT) && key.starts_with(r"Software\HexwayTest"), "{key}");
    }
}
