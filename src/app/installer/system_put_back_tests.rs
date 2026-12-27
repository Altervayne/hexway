//! The end of an update on scratch places, through Setup's own hands: a new
//! version that ends as it opens leaves the install byte for byte as it was,
//! one still starting leaves the old programs kept, and the Hexway that has
//! started since takes them away.

// -- Crate Imports --
use super::facts::{PREVIOUS, SetupPlaces, gather};
use super::job::InstallJob;
use super::module_run::RunPrograms;
use super::run_opening::run_way_back;
use super::steps::{Opening, RunEnd, run_install};
use super::scratch_key_harness::{SCRATCH_ROOT, ScratchKey};
use super::system_run_harness::{hands_for, job_for, made, names_in, outside, payload, places, report, run};
use crate::app::install_folder::resolved_folder;
use crate::app::start_with_windows::SignInReadings;
use crate::app::uninstall::scratch_harness::ScratchFolder;
use crate::platform::snapshot_apps_entry;
use crate::ui::InstallerPage;
use std::path::PathBuf;

/// Install 1.0.0 in a scratch folder, then update it to 1.1.0 as Hexway asks
/// for it, the new Hexway coming as far as `opening`.
fn update_after(name: &str, opening: Opening, check: impl FnOnce(&ScratchFolder, PathBuf, &str, RunEnd, &SetupPlaces)) {
    let scratch = ScratchFolder::new(name);
    let key = ScratchKey::new(&format!(r"{SCRATCH_ROOT}_{name}\Hexway"));
    let setting = SetupPlaces::new(&scratch.path.join("Unused").join("Hexway"), places(&scratch));
    let folder = resolved_folder(&made(&scratch, "Apps")).expect("scratch").join("Hexway");
    let first = payload("1.0.0", b"");
    let facts = gather(first, folder.clone(), &setting, &SignInReadings::default());
    run(first, facts.clone(), outside(&scratch, &key.0), &job_for(&facts));
    let state = || {
        let read = |name: &str| std::fs::read(folder.join(name)).expect(name);
        (read("hexway.exe"), read("install.ini"), names_in(&folder), format!("{:?}", snapshot_apps_entry(&key.0).expect("the entry")))
    };
    let before = state();
    let newer = payload("1.1.0", b"newer");
    let facts = gather(newer, folder.clone(), &setting, &SignInReadings::default());
    let job = InstallJob { update: true, running: true, ..job_for(&facts) };
    let mut hands = hands_for(RunPrograms::hexway_alone(newer), facts, outside(&scratch, &key.0), &job);
    hands.2 = opening;
    let end = run_install(&mut hands, &job);
    let after = state();
    match opening {
        Opening::Ended => assert_eq!(after, before, "the install is as it was: {}", report(&scratch)),
        _ => assert_ne!((after.0, after.1), (before.0, before.1), "the new version stands"),
    }
    check(&scratch, folder, &key.0, end, &setting);
}

#[test]
fn a_version_that_does_not_start_is_put_back_whole() {
    update_after("setup_put_back", Opening::Ended, |_, folder, _, end, setting| {
        assert_eq!(end, RunEnd::WentBack { opened: true });
        let again = gather(payload("1.1.0", b"newer"), folder, setting, &SignInReadings::default());
        assert!(!again.shown.unfinished, "nothing half done is left");
        assert_eq!(again.shown.installed.as_deref(), Some("1.0.0"));
    });
}

#[test]
fn a_version_still_starting_keeps_the_old_program_and_leaves_no_staging() {
    update_after("setup_still_starting", Opening::StillStarting, |_, folder, _, end, _| {
        assert!(matches!(end, RunEnd::Finished(case) if case.reopened));
        assert!(folder.join(PREVIOUS).join("hexway.exe").exists(), "the way back is kept");
        assert!(!folder.join(".incoming").exists());
    });
}

#[test]
fn a_version_never_seen_to_start_leaves_the_old_one_for_the_next_setup() {
    update_after("setup_never_started", Opening::StillStarting, |scratch, folder, key, _, setting| {
        let kept = std::fs::read(folder.join(PREVIOUS).join("hexway.exe")).expect("kept");
        let same = payload("1.1.0", b"newer");
        let again = gather(same, folder.clone(), setting, &SignInReadings::default());
        assert!(!again.shown.unfinished, "the install is whole: its version never started");
        run(same, again.clone(), outside(scratch, key), &job_for(&again));
        assert_eq!(std::fs::read(folder.join(PREVIOUS).join("hexway.exe")).ok(), Some(kept), "still there to go back to");
    });
}

#[test]
fn a_later_setup_puts_the_kept_version_back_byte_for_byte() {
    update_after("setup_way_back_later", Opening::StillStarting, |scratch, folder, key, _, setting| {
        let old = std::fs::read(folder.join(PREVIOUS).join("hexway.exe")).expect("kept");
        let record = std::fs::read(folder.join(PREVIOUS).join("install.kept.ini")).expect("kept");
        // An older download, a newer one or the same: each carries another
        // program than the one it puts back.
        let any = payload("1.2.0", b"newest");
        let facts = gather(any, folder.clone(), setting, &SignInReadings::default());
        assert_eq!(facts.first_page(), InstallerPage::WayBack);
        assert_eq!(facts.shown.way_back.as_deref(), Some("1.0.0"));
        let mut hands = hands_for(RunPrograms::hexway_alone(any), facts.clone(), outside(scratch, key), &job_for(&facts));
        assert_eq!(run_way_back(&mut hands), RunEnd::WentBack { opened: true }, "{}", report(scratch));
        assert_eq!(hands.0.gone_back, Some(("1.1.0".to_owned(), 1)), "the version taken away, not the one Setup carries");
        assert_eq!(std::fs::read(folder.join("hexway.exe")).expect("back"), old);
        assert_eq!(std::fs::read(folder.join("install.ini")).expect("back"), record);
        assert!(!folder.join(PREVIOUS).exists() && !folder.join(".incoming").exists());
        let version: Vec<u8> = "1.0.0\0".encode_utf16().flat_map(u16::to_le_bytes).collect();
        let entry = format!("{:?}", snapshot_apps_entry(key).expect("the entry"));
        assert!(entry.contains(&format!("{version:?}")), "Installed apps names 1.0.0 again: {entry}");
        let again = gather(any, folder, setting, &SignInReadings::default());
        assert!(again.first_page() == InstallerPage::First && !again.shown.unfinished);
    });
}

#[test]
fn a_second_update_that_does_not_start_goes_back_to_the_last_version_that_did() {
    update_after("setup_way_back_twice", Opening::StillStarting, |scratch, folder, key, _, setting| {
        let old = std::fs::read(folder.join(PREVIOUS).join("hexway.exe")).expect("kept");
        let next = payload("1.2.0", b"newest");
        let facts = gather(next, folder.clone(), setting, &SignInReadings::default());
        let job = InstallJob { update: true, running: true, ..job_for(&facts) };
        let mut hands = hands_for(RunPrograms::hexway_alone(next), facts, outside(scratch, key), &job);
        hands.2 = Opening::Ended;
        assert_eq!(run_install(&mut hands, &job), RunEnd::WentBack { opened: true }, "{}", report(scratch));
        assert_eq!(std::fs::read(folder.join("hexway.exe")).expect("back"), old, "1.0.0, not the 1.1.0 that never started");
        assert!(!folder.join(PREVIOUS).exists() && !folder.join(".replaced").exists());
    });
}
