//! Setup over an installed folder, end to end through its own hands on
//! scratch places: an update to a newer version, a repair of the same build
//! and an update from another build of it, each with the save point its
//! flow asks for; an install into a folder whose name holds spaces and an
//! accent; a failed swap's leftovers taken away, and an undo that does not
//! land keeping the old program; and an uninstall through the uninstaller's
//! own hands, then an install again in the same folder; and the licence files,
//! brought, refreshed and put back. Each scratch key goes with its test, even
//! one that fails.

// -- Std Imports --
use std::path::{Path, PathBuf};

// -- Crate Imports --
use super::facts::{SetupFacts, SetupPlaces, gather};
use super::module_run::RunPrograms;
use super::payload::{PayloadProgram, licence_files};
use super::steps::{RunEnd, SetupHands};
use super::scratch_key_harness::{SCRATCH_ROOT, ScratchKey};
use super::system_run_harness::{hands_for, installed, job_for, made, names_in, outside, payload, places, report, run};
use super::test_program::test_program;
use crate::app::install_folder::{resolved_folder, trusted_record_against};
use crate::app::start_with_windows::SignInReadings;
use crate::app::uninstall::scratch_harness::ScratchFolder;
use crate::app::uninstall::scratch_uninstall::uninstall_on_scratch;
use crate::config::{HEXWAY_SHORTCUT, LICENCE_FILES, VersionChange, load_state, save_install_record};
use crate::platform::{RunValue, apps_entry_location, read_run_value, snapshot_apps_entry};
use crate::ui::InstallerFlow;

/// Keys no one else uses, one per test, each under its own root.
const UPDATE_KEY: &str = r"Software\HexwayTestScratchSetupRunUpdate\Hexway";
const BUILD_KEY: &str = r"Software\HexwayTestScratchSetupRunBuild\Hexway";
const ACCENTS_KEY: &str = r"Software\HexwayTestScratchSetupRunAccents\Hexway";
const HELD_KEY: &str = r"Software\HexwayTestScratchSetupRunHeldRecord\Hexway";
const ROUND_TRIP_KEY: &str = r"Software\HexwayTestScratchSetupRunRoundTrip\Hexway";
const STUCK_KEY: &str = r"Software\HexwayTestScratchSetupRunStuck\Hexway";
const LICENCES_KEY: &str = r"Software\HexwayTestScratchSetupRunLicences\Hexway";

/// Where a test installs: Setup's own default folder, never used, and the
/// folder picked, `picked` under the scratch folder, made, with `Hexway`
/// inside it.
fn setting_and_folder(scratch: &ScratchFolder, picked: &str) -> (SetupPlaces, PathBuf) {
    let setting = SetupPlaces::new(&scratch.path.join("Unused").join("Hexway"), places(scratch));
    let folder = resolved_folder(&made(scratch, picked)).expect("scratch").join("Hexway");
    (setting, folder)
}

/// Gather what Setup finds for `payload` in `folder`, then run its flow.
fn gather_and_run(
    scratch: &ScratchFolder,
    key: &str,
    payload: &'static PayloadProgram,
    (setting, folder): (&SetupPlaces, &Path),
) -> (SetupFacts, RunEnd, Vec<VersionChange>) {
    let facts = gather(payload, folder.to_path_buf(), setting, &SignInReadings::default());
    let (end, pinned) = run(payload, facts.clone(), outside(scratch, key), &job_for(&facts));
    assert!(matches!(end, RunEnd::Finished(_)), "{end:?}\n{}", report(scratch));
    (facts, end, pinned)
}

#[test]
fn an_update_over_an_installed_folder_replaces_the_program_after_its_save_point() {
    let scratch = ScratchFolder::new("setup_run_update");
    let _key = ScratchKey::new(UPDATE_KEY);
    let (setting, folder) = setting_and_folder(&scratch, "Apps");
    let (fresh, _, pinned) = gather_and_run(&scratch, UPDATE_KEY, payload("1.0.0", b""), (&setting, &folder));
    assert_eq!((fresh.flow, pinned), (InstallerFlow::Install, Vec::new()));
    let (update, _, pinned) = gather_and_run(&scratch, UPDATE_KEY, payload("1.1.0", b""), (&setting, &folder));
    assert_eq!((update.flow, update.version_change), (InstallerFlow::Update, Some(VersionChange::Upgrade)));
    assert!(!update.shown.other_build && update.shown.start_menu_recorded, "{:?}", update.shown);
    assert_eq!(pinned, [VersionChange::Upgrade], "the save point before the version change");
    assert_eq!(names_in(&folder), installed(&["hexway.exe", "install.ini"]), "no staging left, and the same program is no way back");
    let record = trusted_record_against(&folder, None).expect("still the install");
    assert!(record.version == "1.1.0" && !record.interrupted(), "{record:?}");
    assert!(scratch.path.join("Start menu").join(HEXWAY_SHORTCUT).exists(), "the recorded shortcut kept");
    let version = read_run_value(RunValue { key_path: UPDATE_KEY, value_name: "DisplayVersion" }).expect("read");
    assert_eq!(version.as_deref(), Some("1.1.0"));
}

#[test]
fn the_same_build_repairs_and_another_build_of_the_same_version_updates() {
    let scratch = ScratchFolder::new("setup_run_build");
    let _key = ScratchKey::new(BUILD_KEY);
    let (setting, folder) = setting_and_folder(&scratch, "Apps");
    let same = payload("1.0.0", b"");
    gather_and_run(&scratch, BUILD_KEY, same, (&setting, &folder));
    let (repair, _, pinned) = gather_and_run(&scratch, BUILD_KEY, same, (&setting, &folder));
    assert_eq!((repair.flow, repair.shown.other_build, pinned), (InstallerFlow::Repair, false, Vec::new()));
    let other = payload("1.0.0", b"another build");
    let (update, _, pinned) = gather_and_run(&scratch, BUILD_KEY, other, (&setting, &folder));
    assert_eq!((update.flow, update.version_change), (InstallerFlow::Update, Some(VersionChange::Upgrade)));
    assert!(update.shown.other_build, "the page names the build");
    assert_eq!(pinned, [VersionChange::Upgrade], "another build takes the save point too");
    let placed = std::fs::read(folder.join("hexway.exe")).expect("placed");
    assert!(placed.len() == test_program().len() + 13 && placed.ends_with(b"another build"));
    let record = trusted_record_against(&folder, None).expect("still the install");
    assert_eq!(record.programs[0].sha256, other.sha256, "the record names the build in place");
    let (again, _, _) = gather_and_run(&scratch, BUILD_KEY, other, (&setting, &folder));
    assert_eq!(again.flow, InstallerFlow::Repair, "the same Setup again repairs");
}

#[test]
fn an_install_into_a_folder_with_spaces_and_an_accent_finishes_and_is_named_whole() {
    let scratch = ScratchFolder::new("setup_run_accents");
    let _key = ScratchKey::new(ACCENTS_KEY);
    let (setting, folder) = setting_and_folder(&scratch, "Jeux et Apps \u{e9}");
    let (fresh, _, _) = gather_and_run(&scratch, ACCENTS_KEY, payload("1.0.0", b""), (&setting, &folder));
    assert_eq!(fresh.flow, InstallerFlow::Install);
    assert_eq!(names_in(&folder), installed(&["hexway.exe", "install.ini"]));
    let record = trusted_record_against(&folder, None).expect("the record names its folder");
    assert_eq!(record.folder.as_deref(), Some(folder.to_string_lossy().as_ref()));
    let location = apps_entry_location(ACCENTS_KEY);
    assert_eq!(location.as_deref(), Some(folder.to_string_lossy().as_ref()), "the entry names it whole");
    let link = scratch.path.join("Desktop").join(HEXWAY_SHORTCUT);
    assert_eq!(crate::platform::shortcut_target(&link), Some(folder.join("hexway.exe")));
    let (repair, _, _) = gather_and_run(&scratch, ACCENTS_KEY, payload("1.0.0", b""), (&setting, &folder));
    assert_eq!(repair.flow, InstallerFlow::Repair, "found again by its record");
}

#[test]
fn a_failed_swap_s_undo_takes_away_the_old_program_s_second_name() {
    let scratch = ScratchFolder::new("setup_run_unstage");
    let (setting, folder) = setting_and_folder(&scratch, "Apps");
    std::fs::create_dir_all(folder.join(".previous")).expect("scratch");
    std::fs::create_dir_all(folder.join(".incoming")).expect("scratch");
    std::fs::write(folder.join("hexway.exe"), b"old").expect("old program");
    std::fs::hard_link(folder.join("hexway.exe"), folder.join(".previous").join("hexway.exe")).expect("kept");
    std::fs::write(folder.join(".incoming").join("hexway.exe"), b"new").expect("staged");
    let payload = payload("1.1.0", b"");
    let facts = gather(payload, folder.clone(), &setting, &SignInReadings::default());
    // The hands never reach the Installed apps entry here.
    let alone = RunPrograms::hexway_alone(payload);
    let mut hands = hands_for(alone, facts.clone(), outside(&scratch, UPDATE_KEY), &job_for(&facts));
    hands.0.unstage();
    assert_eq!(names_in(&folder), ["hexway.exe"], "nothing staged and no second name left");
    assert_eq!(std::fs::read(folder.join("hexway.exe")).expect("in place"), b"old");
}

#[test]
fn an_undo_past_the_commit_point_that_does_not_land_keeps_the_old_program_and_says_so() {
    use std::os::windows::fs::OpenOptionsExt;
    let scratch = ScratchFolder::new("setup_run_stuck");
    let key = ScratchKey::new(STUCK_KEY);
    let (setting, folder) = setting_and_folder(&scratch, "Apps");
    gather_and_run(&scratch, &key.0, payload("1.0.0", b""), (&setting, &folder));
    let old = std::fs::read(folder.join("hexway.exe")).expect("installed");
    let newer = payload("1.1.0", b"newer");
    let facts = gather(newer, folder.clone(), &setting, &SignInReadings::default());
    let alone = RunPrograms::hexway_alone(newer);
    let mut hands = hands_for(alone, facts.clone(), outside(&scratch, &key.0), &job_for(&facts));
    hands.0.mark_installing().expect("under way");
    hands.0.stage().expect("staged");
    hands.0.swap().expect("swapped");
    // Past the commit point a later step failed, and the new program is held
    // past every retry, so the undo cannot put the old one back.
    let held = std::fs::OpenOptions::new().read(true).share_mode(0).open(folder.join("hexway.exe")).expect("held");
    hands.0.unswap();
    hands.0.restore_record();
    hands.0.unstage();
    drop(held);
    assert_eq!(std::fs::read(folder.join(".previous").join("hexway.exe")).expect("the old copy kept"), old);
    let record = trusted_record_against(&folder, None).expect("the record");
    assert!(record.interrupted(), "the record stays under way: {record:?}");
    let again = gather(newer, folder.clone(), &setting, &SignInReadings::default());
    assert!(again.shown.unfinished, "the next Setup finishes it");
    let said = report(&scratch);
    assert!(said.contains("hexway: the old program was not put back: "), "{said}");
    assert!(said.contains("hexway: install.ini stays under way"), "{said}");
}

#[test]
fn an_uninstall_on_scratch_then_an_install_again_round_trips() {
    let scratch = ScratchFolder::new("setup_run_round_trip");
    let _key = ScratchKey::new(ROUND_TRIP_KEY);
    let (setting, folder) = setting_and_folder(&scratch, "Apps");
    let first = payload("1.0.0", b"");
    gather_and_run(&scratch, ROUND_TRIP_KEY, first, (&setting, &folder));
    let state = scratch.path.join("state.ini");
    std::fs::write(&state, "[shell]\r\nreplace = kept\r\n").expect("a kept takeover");
    let links = ["Start menu", "Desktop"].map(|name| Some(scratch.path.join(name)));
    let uninstaller = scratch.path.join("Temp").join("hexway-uninstall-test.exe");
    let left = uninstall_on_scratch(&folder, &uninstaller, ROUND_TRIP_KEY, &state, links);
    assert_eq!(left.stopped, None, "{left:?}");
    assert!(!folder.exists() && left.folder_left.is_none(), "{left:?}");
    for place in ["Start menu", "Desktop"] {
        assert!(names_in(&scratch.path.join(place)).is_empty(), "{place}: the shortcuts went");
    }
    assert_eq!(apps_entry_location(ROUND_TRIP_KEY), None, "the entry went");
    assert!(!load_state(Some(&state)).shell.kept, "the kept takeover is cleared");
    let (again, _, pinned) = gather_and_run(&scratch, ROUND_TRIP_KEY, first, (&setting, &folder));
    assert_eq!((again.flow, pinned), (InstallerFlow::Install, Vec::new()), "a fresh install again");
    assert_eq!(names_in(&folder), installed(&["hexway.exe", "install.ini"]));
    assert_eq!(apps_entry_location(ROUND_TRIP_KEY).as_deref(), Some(folder.to_string_lossy().as_ref()));
}

#[test]
fn an_uninstall_stopped_at_the_record_keeps_the_entry_and_the_next_try_finishes_it() {
    use std::os::windows::fs::OpenOptionsExt;
    let scratch = ScratchFolder::new("setup_run_held_record");
    let _key = ScratchKey::new(HELD_KEY);
    let (setting, folder) = setting_and_folder(&scratch, "Apps");
    gather_and_run(&scratch, HELD_KEY, payload("1.0.0", b""), (&setting, &folder));
    let entry = snapshot_apps_entry(HELD_KEY).expect("written");
    let state = scratch.path.join("state.ini");
    let links = || ["Start menu", "Desktop"].map(|name| Some(scratch.path.join(name)));
    let uninstaller = scratch.path.join("Temp").join("hexway-uninstall-test.exe");
    let held = std::fs::OpenOptions::new().read(true).share_mode(1).open(folder.join("install.ini")).expect("held");
    let stopped = uninstall_on_scratch(&folder, &uninstaller, HELD_KEY, &state, links());
    assert!(stopped.stopped.is_some(), "{stopped:?}");
    assert!(trusted_record_against(&folder, None).is_some(), "the next try acts on it");
    assert_eq!(snapshot_apps_entry(HELD_KEY).expect("read"), entry, "and is started from it");
    drop(held);
    let left = uninstall_on_scratch(&folder, &uninstaller, HELD_KEY, &state, links());
    assert_eq!(left.stopped, None, "{left:?}");
    assert!(!folder.exists() && apps_entry_location(HELD_KEY).is_none());
}

/// Whether each licence file in `folder` is the one this Setup carries.
fn licences_whole(folder: &Path) -> bool {
    licence_files().iter().all(|file| std::fs::read(folder.join(file.name)).is_ok_and(|bytes| bytes == file.bytes))
}

#[test]
fn an_update_brings_the_licence_files_an_older_hexway_had_not_and_refreshes_them() {
    let scratch = ScratchFolder::new("setup_run_licences");
    let _key = ScratchKey::new(LICENCES_KEY);
    let (setting, folder) = setting_and_folder(&scratch, "Apps");
    gather_and_run(&scratch, LICENCES_KEY, payload("1.0.0", b""), (&setting, &folder));
    assert!(licences_whole(&folder), "a fresh install places them");
    // As a Hexway from before them left its folder and its record.
    let mut record = trusted_record_against(&folder, None).expect("installed");
    record.programs[0].files.retain(|file| file == "hexway.exe");
    save_install_record(&folder.join("install.ini"), &record).expect("scratch");
    for file in LICENCE_FILES {
        std::fs::remove_file(folder.join(file)).expect("placed");
    }
    gather_and_run(&scratch, LICENCES_KEY, payload("1.1.0", b""), (&setting, &folder));
    assert!(licences_whole(&folder), "the update brings them");
    let record = trusted_record_against(&folder, None).expect("updated");
    assert!(LICENCE_FILES.iter().all(|file| record.programs[0].files.iter().any(|name| name == file)), "{record:?}");
    std::fs::write(folder.join(LICENCE_FILES[1]), b"an older text").expect("scratch");
    gather_and_run(&scratch, LICENCES_KEY, payload("1.2.0", b""), (&setting, &folder));
    assert!(licences_whole(&folder), "an older text is replaced");
}

#[test]
fn a_run_that_fails_leaves_the_licence_files_as_they_were() {
    let scratch = ScratchFolder::new("setup_run_licences_undone");
    let (setting, folder) = setting_and_folder(&scratch, "Apps");
    std::fs::create_dir_all(&folder).expect("scratch");
    std::fs::write(folder.join("hexway.exe"), b"old").expect("old program");
    std::fs::write(folder.join(LICENCE_FILES[0]), b"an older text").expect("one of them");
    let newer = payload("1.1.0", b"");
    let facts = gather(newer, folder.clone(), &setting, &SignInReadings::default());
    let alone = RunPrograms::hexway_alone(newer);
    let mut hands = hands_for(alone, facts.clone(), outside(&scratch, LICENCES_KEY), &job_for(&facts));
    hands.0.stage().expect("staged");
    hands.0.swap().expect("swapped");
    assert!(licences_whole(&folder));
    hands.0.unswap();
    hands.0.unstage();
    assert_eq!(names_in(&folder), [LICENCE_FILES[0], "hexway.exe"], "the ones the run added went");
    assert_eq!(std::fs::read(folder.join(LICENCE_FILES[0])).expect("put back"), b"an older text");
}

#[test]
fn every_scratch_key_stays_under_the_test_root() {
    for key in [UPDATE_KEY, BUILD_KEY, ACCENTS_KEY, ROUND_TRIP_KEY, STUCK_KEY, HELD_KEY, LICENCES_KEY] {
        assert!(key.starts_with(SCRATCH_ROOT) && key.starts_with(r"Software\HexwayTest"), "{key}");
    }
}
