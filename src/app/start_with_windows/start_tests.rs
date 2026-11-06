//! The decisions of Start with Windows over entries held in memory: which
//! entry turning it on writes, for the installed copy and for any other,
//! what is left when the task or the `Run` value refuses, what turning it
//! off and an uninstall take, what counts as on, and which copy may write
//! the task, on scratch folders.

// -- Std Imports --
use std::path::{Path, PathBuf};

// -- Crate Imports --
use super::sign_in_harness::{FakeEntries, FakeSignIn, TASK_REFUSED, task_for};
use super::{
    PointedBy, Removal, SignInReadings, TaskEntry, names_program, point_at, remove_all, remove_for_install,
    run_command, task_may_name, turn_on,
};
use crate::app::install_folder::resolved_folder;
use crate::app::uninstall::scratch_harness::ScratchFolder;

const HERE: &str = r"C:\Users\Me\AppData\Local\Programs\Hexway\hexway.exe";
const BUILD: &str = r"F:\Dev\hexway\target\release\hexway.exe";

fn quoted(program: &str) -> Option<String> {
    Some(format!("\"{program}\""))
}

fn signed_in(program: &str) -> Option<String> {
    Some(run_command(Path::new(program)))
}

#[test]
fn a_run_value_carries_the_sign_in_argument_and_names_its_program_with_or_without_it() {
    assert_eq!(run_command(Path::new(HERE)), format!("\"{HERE}\" --sign-in"));
    let here = Path::new(HERE);
    for command in [format!("\"{HERE}\""), format!("\"{HERE}\" --sign-in"), format!("  \"{HERE}\"   --SIGN-IN "), HERE.to_owned()] {
        assert!(names_program(&command, here), "{command}");
    }
    for command in [format!("\"{HERE}\" --restore-shell"), format!("\"{HERE}\"--sign-in"), format!("\"{BUILD}\" --sign-in")] {
        assert!(!names_program(&command, here), "{command}");
    }
}

#[test]
fn the_installed_copy_writes_the_task_and_any_other_copy_only_the_run_value() {
    let installed = FakeSignIn::with(FakeEntries { run: quoted(HERE), run_turned_off: true, ..FakeEntries::default() });
    assert_eq!(turn_on(&mut installed.clone(), Path::new(HERE), true), Ok(PointedBy::Task));
    let entries = installed.entries();
    assert_eq!((entries.task, entries.run, entries.run_turned_off), (Some(task_for(HERE)), None, false));
    let build = FakeSignIn::with(FakeEntries { task: Some(task_for(HERE)), ..FakeEntries::default() });
    assert_eq!(turn_on(&mut build.clone(), Path::new(BUILD), false), Ok(PointedBy::Run));
    let entries = build.entries();
    assert!(!entries.calls.iter().any(|call| call.starts_with("write task")), "a build never writes the task");
    assert!(!entries.calls.iter().any(|call| call == "delete task"), "nor deletes the installed copy's");
    assert_eq!((entries.run, entries.task), (signed_in(BUILD), Some(task_for(HERE))));
}

#[test]
fn a_refused_task_falls_back_to_the_run_value_and_a_stale_task_of_this_program_goes() {
    let stale = TaskEntry { arguments: String::new(), ..task_for(HERE) };
    let entries = FakeEntries { task_refused: true, run_turned_off: true, task: Some(stale), ..FakeEntries::default() };
    let hands = FakeSignIn::with(entries);
    let pointed = point_at(&mut hands.clone(), Path::new(HERE), true, false);
    assert_eq!(pointed, Ok(PointedBy::RunInstead { refused: TASK_REFUSED.to_owned(), stale_kept: None }));
    let entries = hands.entries();
    assert_eq!((entries.run, entries.task, entries.run_turned_off), (signed_in(HERE), None, false), "one entry");
    let other = FakeSignIn::with(FakeEntries { task_refused: true, task: Some(task_for(BUILD)), ..FakeEntries::default() });
    point_at(&mut other.clone(), Path::new(HERE), true, false).expect("pointed");
    assert_eq!(other.entries().task, Some(task_for(BUILD)), "another program's task stays");
}

#[test]
fn a_run_value_that_will_not_go_stays_the_one_entry_when_it_starts_this_program() {
    let stuck = |run| FakeSignIn::with(FakeEntries { run, run_stuck: true, ..FakeEntries::default() });
    let same = stuck(quoted(HERE));
    let pointed = point_at(&mut same.clone(), Path::new(HERE), true, true).expect("pointed");
    assert!(matches!(pointed, PointedBy::RunKept(_)), "{pointed:?}");
    assert_eq!((same.entries().task, same.entries().run), (None, quoted(HERE)), "the task went again");
    let other = stuck(quoted(BUILD));
    let pointed = point_at(&mut other.clone(), Path::new(HERE), true, true).expect("pointed");
    assert!(matches!(pointed, PointedBy::TaskBesideRun(_)), "{pointed:?}");
    assert_eq!(other.entries().task, Some(task_for(HERE)), "this program's task stays beside another's value");
}

#[test]
fn registered_again_a_task_the_person_turned_off_stays_off_unless_the_switch_turns_it_on() {
    let off = || FakeSignIn::with(FakeEntries { task: Some(TaskEntry { enabled: false, ..task_for(HERE) }), ..FakeEntries::default() });
    let repaired = off();
    point_at(&mut repaired.clone(), Path::new(HERE), true, false).expect("pointed");
    assert_eq!(repaired.entries().task.map(|task| task.enabled), Some(false), "a repair keeps the person's off");
    let switched = off();
    turn_on(&mut switched.clone(), Path::new(HERE), true).expect("pointed");
    assert_eq!(switched.entries().task.map(|task| task.enabled), Some(true), "the switch turns it on");
}

#[test]
fn turning_it_off_takes_every_entry() {
    let hands = FakeSignIn::with(FakeEntries { run: quoted(BUILD), task: Some(task_for(HERE)), ..FakeEntries::default() });
    assert_eq!(remove_all(&mut hands.clone()), Ok(()));
    let entries = hands.entries();
    assert_eq!((entries.run, entries.task), (None, None));
    assert_eq!(entries.calls, ["remove twin", "write run None", "delete task"]);
}

#[test]
fn an_entry_turned_off_is_off_and_one_turned_on_names_its_program() {
    let readings = |run: Option<String>, run_turned_off: bool, task: Option<&str>, enabled: bool| SignInReadings {
        run,
        run_turned_off,
        task: task.map(|program| TaskEntry { enabled, ..task_for(program) }),
        unread: None,
    };
    let here = Path::new(HERE);
    let on = readings(None, false, Some(HERE), true);
    assert!(on.starts(here) && !on.starts_other(here) && on.any_on() && !on.task_turned_off());
    let off = readings(quoted(HERE), true, Some(HERE), false);
    assert!(!off.starts(here) && !off.any_on() && off.any() && off.task_turned_off(), "both turned off");
    assert!(off.names_any(&[PathBuf::from(HERE)]), "still this install's to remove");
    let other = readings(quoted(BUILD), false, None, false);
    assert!(other.starts_other(here) && !other.starts(here));
    assert!(readings(signed_in(HERE), false, None, false).starts(here), "a value with the sign-in argument");
    assert!(!SignInReadings::default().any());
}

#[test]
fn the_task_is_read_only_when_asked_and_a_failed_read_is_said() {
    let hands = FakeSignIn::with(FakeEntries { run: quoted(HERE), run_turned_off: true, ..FakeEntries::default() });
    let readings = SignInReadings::read(&mut hands.clone(), false);
    assert_eq!((readings.run.clone(), readings.run_turned_off, readings.task.clone()), (quoted(HERE), true, None));
    assert!(!hands.entries().calls.iter().any(|call| call == "read task"));
    let failing = FakeSignIn::with(FakeEntries { reads_fail: true, ..FakeEntries::default() });
    let readings = SignInReadings::read(&mut failing.clone(), true);
    assert_eq!(readings.unread.as_deref(), Some("the registry refused"), "the first failure");
    assert!(!readings.any());
}

#[test]
fn removing_an_install_s_entries_leaves_another_program_s_and_survives_an_unreadable_task() {
    let hands = FakeSignIn::with(FakeEntries { run: quoted(BUILD), task: Some(task_for(HERE)), ..FakeEntries::default() });
    let removal = remove_for_install(&mut hands.clone(), &[PathBuf::from(HERE)]);
    assert_eq!(removal, Ok(Removal { removed: true, other: quoted(BUILD), task_unchecked: None }));
    let entries = hands.entries();
    assert_eq!((entries.run, entries.task), (quoted(BUILD), None));
    let unreadable = FakeSignIn::with(FakeEntries { run: signed_in(HERE), task_unreadable: true, ..FakeEntries::default() });
    let removal = remove_for_install(&mut unreadable.clone(), &[PathBuf::from(HERE)]).expect("goes on");
    assert!(removal.removed && removal.task_unchecked.is_some(), "{removal:?}");
    assert_eq!(unreadable.entries().run, None, "the Run value naming the install still goes");
}

#[test]
fn only_a_program_in_a_folder_whose_record_names_it_may_write_the_task() {
    let scratch = ScratchFolder::new("task_may_name");
    let folder = scratch.path.join("Hexway");
    std::fs::create_dir_all(&folder).expect("scratch");
    assert!(!task_may_name(&folder.join("hexway.exe")), "no record: a build");
    let resolved = resolved_folder(&folder).expect("resolved");
    let record = format!("[install]\r\nfolder = {}\r\nversion = 1.0.0\r\n", resolved.display());
    std::fs::write(folder.join("install.ini"), &record).expect("record");
    assert!(task_may_name(&folder.join("hexway.exe")), "the installed copy");
    let copied = scratch.path.join("Copy");
    std::fs::create_dir_all(&copied).expect("scratch");
    std::fs::write(copied.join("install.ini"), &record).expect("a copy of the record");
    assert!(!task_may_name(&copied.join("hexway.exe")), "a copied folder names another place");
    assert!(!task_may_name(Path::new("hexway.exe")), "no folder at all");
}
