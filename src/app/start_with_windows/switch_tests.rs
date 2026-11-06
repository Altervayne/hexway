//! Settings' Start with Windows switch over entries held in memory: what a
//! job does and the reading it ends with, a build that never touches the
//! installed copy's task, another copy's entry said beside the switch, and
//! the cache rule that decides when a reading is asked for and what the
//! switch shows meanwhile.

// -- Std Imports --
use std::path::Path;

// -- Crate Imports --
use super::sign_in_harness::{FakeEntries, FakeSignIn, task_for};
use super::{SignInCache, SwitchJob, SwitchOutcome, run_command, serve_switch};

const HERE: &str = r"C:\Users\Me\AppData\Local\Programs\Hexway\hexway.exe";
const BUILD: &str = r"F:\Dev\hexway\target\release\hexway.exe";

fn serve(entries: FakeEntries, program: &str, installed: bool, job: SwitchJob) -> (SwitchOutcome, FakeEntries) {
    let hands = FakeSignIn::with(entries);
    let outcome = serve_switch(&mut hands.clone(), Path::new(program), installed, job);
    (outcome, hands.entries())
}

#[test]
fn turning_it_on_ends_with_a_reading_that_shows_it_on() {
    let (outcome, entries) = serve(FakeEntries::default(), HERE, true, SwitchJob::Turn(true));
    assert_eq!(outcome, SwitchOutcome { starts: Some(true), ..SwitchOutcome::default() });
    assert_eq!(entries.task, Some(task_for(HERE)));
    let (outcome, _) = serve(FakeEntries { task_refused: true, ..FakeEntries::default() }, HERE, true, SwitchJob::Turn(true));
    assert_eq!(outcome.starts, Some(true), "the Run value starts it");
    assert!(outcome.said.as_deref().is_some_and(|line| line.starts_with("hexway: the sign-in task was refused")));
}

#[test]
fn a_build_turned_on_and_off_never_touches_the_installed_copy_s_task_and_says_it_is_there() {
    let installed = || FakeEntries { task: Some(task_for(HERE)), ..FakeEntries::default() };
    let (on, entries) = serve(installed(), BUILD, false, SwitchJob::Turn(true));
    assert_eq!((on.starts, on.other_starts), (Some(true), true), "on, beside another copy's entry");
    assert_eq!((entries.run, entries.task), (Some(run_command(Path::new(BUILD))), Some(task_for(HERE))));
    let entries = FakeEntries { run: Some(run_command(Path::new(BUILD))), ..installed() };
    let (off, entries) = serve(entries, BUILD, false, SwitchJob::Turn(false));
    assert_eq!((off.starts, off.other_starts, off.failed), (Some(false), true, None));
    assert_eq!((entries.run, entries.task), (None, Some(task_for(HERE))), "only its own entry goes");
    assert!(!entries.calls.iter().any(|call| call == "delete task"));
}

#[test]
fn turning_it_off_with_a_task_that_cannot_be_read_says_so() {
    let entries = FakeEntries { run: Some(run_command(Path::new(HERE))), task_unreadable: true, ..FakeEntries::default() };
    let (outcome, entries) = serve(entries, HERE, true, SwitchJob::Turn(false));
    assert_eq!(outcome.failed.as_deref(), Some("the Task Scheduler refused"));
    assert_eq!(entries.run, None, "the value still goes");
    let (unread, _) = serve(FakeEntries { reads_fail: true, ..FakeEntries::default() }, HERE, true, SwitchJob::Read);
    assert_eq!((unread.starts, unread.failed), (None, None), "a read that fails shows as unknown, never as a failed change");
}

#[test]
fn a_reading_is_asked_only_when_no_job_is_on_its_way_and_the_last_to_land_is_shown() {
    let mut cache = SignInCache::default();
    assert_eq!(cache.starts(), None, "nothing read yet");
    assert!(cache.wants_read());
    cache.asked();
    assert!(!cache.wants_read(), "the job on its way answers");
    cache.asked();
    let off = SwitchOutcome { starts: Some(false), ..SwitchOutcome::default() };
    assert!(cache.landed(&off), "one more on its way");
    assert_eq!(cache.starts(), Some(false));
    let on = SwitchOutcome { starts: Some(true), other_starts: true, ..SwitchOutcome::default() };
    assert!(!cache.landed(&on), "none left: the worker may go");
    assert_eq!((cache.starts(), cache.other_starts()), (Some(true), true));
    assert!(cache.wants_read());
}

#[test]
fn the_switch_s_page_asks_a_reading_only_as_it_comes_into_view() {
    let mut cache = SignInCache::default();
    assert!(!cache.page_came_into_view(false));
    assert!(cache.page_came_into_view(true), "About comes into view");
    assert!(!cache.page_came_into_view(true), "still in view: no new reading at each click");
    assert!(!cache.page_came_into_view(false));
    assert!(cache.page_came_into_view(true), "back again");
}
