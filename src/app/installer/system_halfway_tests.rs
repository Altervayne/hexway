//! A run that dies halfway with Hexboard in it, end to end through Setup's
//! own hands on scratch places: a run that was adding it never leaves it
//! listed, its history stays whatever the run was asked, and the next run asks
//! again rather than bringing back one that may have been on its way out.

// -- Crate Imports --
use super::steps::{RunEnd, SetupHands, run_install};
use super::system_hexboard_tests::{BOARD_ONLY, hands, record_bytes, recorded, unanswered, used_before};
use super::system_module_tests::{NEITHER, install, setting_and_folder};
use super::scratch_key_harness::{SCRATCH_ROOT, ScratchKey};
use super::system_run_harness::{hexboard_places, job_for, names_in};
use crate::app::uninstall::scratch_harness::ScratchFolder;
use crate::config::{HEXBOARD_PROGRAM, save_install_record};
use crate::platform::ComApartment;
use crate::ui::{InstallerFlow, ModulesUndone};

const DIED_KEY: &str = r"Software\HexwayTestScratchSetupRunBoardDied\Hexway";
const EXACT_KEY: &str = r"Software\HexwayTestScratchSetupRunBoardExact\Hexway";
const CUT_KEY: &str = r"Software\HexwayTestScratchSetupRunBoardCut\Hexway";
const OLDER_KEY: &str = r"Software\HexwayTestScratchSetupRunBoardOlder\Hexway";

#[test]
fn a_run_that_dies_never_lists_one_it_was_adding_and_the_next_run_asks_again() {
    let _apartment = ComApartment::enter_multithreaded();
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
        // Left unticked, the next run leaves it out whatever the old one was
        // doing; ticked, it is added afresh, its settings saying no first.
        let settings = hexboard_places(&scratch).settings.expect("scratch");
        for (tick, off) in [(true, true), (false, false)] {
            let copy = record_bytes(&folder);
            std::fs::write(&settings, "[history]\r\ncapture = true\r\n").expect("the old yes");
            let (facts, mut next) = hands(&scratch, DIED_KEY, (&setting, &folder), ("1.4.1", tick, false));
            assert!(matches!(run_install(&mut next, &job_for(&facts)), RunEnd::Finished(_)), "{name}");
            assert_eq!(recorded(&folder).lists(&HEXBOARD_PROGRAM), tick, "{name}");
            let said = std::fs::read_to_string(&settings).expect("kept");
            assert_eq!(said.contains("capture = false"), off, "{name}: {said}");
            std::fs::write(folder.join("install.ini"), copy).expect("stopped halfway again");
        }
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
        let said_yes = std::fs::read_to_string(&settings).expect("scratch");
        let (_, mut dies) = hands(&scratch, EXACT_KEY, (&setting, &folder), ("1.4.1", ticked, true));
        dies.0.stage().expect("staged");
        dies.0.mark_installing().expect("under way");
        dies.0.swap().expect("swapped");
        dies.0.finish_record().expect("written");
        drop(dies);
        let record = recorded(&folder);
        assert!(!record.interrupted() && record.version == "1.4.1", "{name}");
        assert!(!record.lists(&HEXBOARD_PROGRAM), "{name}: a yes in its settings serves no one");
        let kept = std::fs::read_to_string(&settings).expect("kept");
        let taken_away = unanswered(&said_yes);
        assert_eq!(kept, if ticked { said_yes } else { taken_away }, "{name}: off from before the one it takes away goes");
        assert_eq!(names_in(&store), ["index.hbx", "items", "key.hbk"], "{name}");
        // The next run that adds it still turns the old yes off first.
        install(&scratch, EXACT_KEY, (&setting, &folder), ("1.4.1", BOARD_ONLY));
        assert!(recorded(&folder).lists(&HEXBOARD_PROGRAM), "{name}");
        assert!(std::fs::read_to_string(&settings).expect("kept").contains("capture = false"), "{name}");
    }
}

#[test]
fn a_removal_cut_short_and_finished_by_an_older_setup_never_brings_the_old_yes_back() {
    let damaged = "[history]\r\ncapture = true\r\nnonsense\r\n";
    for (name, unwritable) in [("setup_board_cut_short", false), ("setup_board_cut_short_refused", true)] {
        let scratch = ScratchFolder::new(name);
        let _key = ScratchKey::new(CUT_KEY);
        let (setting, folder) = setting_and_folder(&scratch);
        install(&scratch, CUT_KEY, (&setting, &folder), ("1.4.0", BOARD_ONLY));
        let (settings, _) = used_before(&scratch);
        let said_yes = std::fs::read_to_string(&settings).expect("scratch");
        if unwritable {
            std::fs::write(&settings, damaged).expect("a file no writer makes sure of");
        }
        let (_, mut dies) = hands(&scratch, CUT_KEY, (&setting, &folder), ("1.4.0", false, false));
        dies.0.stage().expect("staged");
        dies.0.mark_installing().expect("under way");
        drop(dies);
        let left = if unwritable { damaged.to_owned() } else { unanswered(&said_yes) };
        assert_eq!(std::fs::read_to_string(&settings).expect("kept"), left, "{name}: no yes and no answer stays");
        let mut record = recorded(&folder);
        assert!(record.interrupted());
        assert_eq!(record.lists(&HEXBOARD_PROGRAM), !unwritable, "{name}: never listed while it may record");
        // An older Setup keeps the sections and keys it does not know, and
        // finishes the record.
        record.installing = None;
        record.version = "1.3.2".to_owned();
        record.modules_offered = ["hexpick", "hexsnap", "hexspan", "hexboard"].map(str::to_owned).to_vec();
        save_install_record(&folder.join("install.ini"), &record).expect("finished");
        // The next Setup shows no modules page: what is listed stays.
        let listed = record.lists(&HEXBOARD_PROGRAM);
        let (facts, mut next) = hands(&scratch, CUT_KEY, (&setting, &folder), ("1.4.0", listed, false));
        assert!(matches!(run_install(&mut next, &job_for(&facts)), RunEnd::Finished(_)), "{name}");
        let said = std::fs::read_to_string(&settings).expect("kept");
        let may_record = recorded(&folder).lists(&HEXBOARD_PROGRAM) && !said.contains("capture = false");
        assert!(!may_record, "{name}: {said}");
        assert_eq!(said == damaged, unwritable, "{name}: {said}");
    }
}

#[test]
fn an_older_version_over_a_run_that_died_says_it_left_it_out() {
    let _apartment = ComApartment::enter_multithreaded();
    let scratch = ScratchFolder::new("setup_board_older");
    let _key = ScratchKey::new(OLDER_KEY);
    let (setting, folder) = setting_and_folder(&scratch);
    install(&scratch, OLDER_KEY, (&setting, &folder), ("1.5.0", BOARD_ONLY));
    let (_, mut dies) = hands(&scratch, OLDER_KEY, (&setting, &folder), ("1.5.0", true, false));
    dies.0.stage().expect("staged");
    dies.0.mark_installing().expect("under way");
    drop(dies);
    for left_out in [true, false] {
        let (facts, mut older) = hands(&scratch, OLDER_KEY, (&setting, &folder), ("1.4.0", false, false));
        assert_eq!(facts.flow == InstallerFlow::Older, left_out, "{:?}", facts.flow);
        let RunEnd::Finished(case) = run_install(&mut older, &job_for(&facts)) else { panic!("it stands") };
        assert_eq!(case.modules, ModulesUndone { left_out, ..ModulesUndone::default() });
        assert!(!recorded(&folder).lists(&HEXBOARD_PROGRAM));
    }
}

#[test]
fn every_scratch_key_stays_under_the_test_root() {
    for key in [DIED_KEY, EXACT_KEY, CUT_KEY, OLDER_KEY] {
        assert!(key.starts_with(SCRATCH_ROOT) && key.starts_with(r"Software\HexwayTest"), "{key}");
    }
}
