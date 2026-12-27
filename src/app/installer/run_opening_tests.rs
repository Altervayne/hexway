//! The end of an update over hands that only record: the old programs stay
//! kept until the new Hexway has started, one that does not start is put back
//! only on the person's click, and what an update meets before the swap.

// -- Crate Imports --
use super::run_opening::run_way_back;
use super::steps::{Answer, LeftRunning, Opening, QuitAnswer, RunEnd, run_install};
use super::steps_harness::{Recorder, fresh, update, update_by_hexway};
use crate::ui::{Busy, FinishCase, FinishProblem, NotOpened, RunFailure};

fn updated() -> RunEnd {
    RunEnd::Finished(FinishCase { reopened: true, ..FinishCase::default() })
}

#[test]
fn the_old_program_is_kept_until_the_new_one_has_started() {
    let mut hands = Recorder::default();
    assert_eq!(run_install(&mut hands, &update_by_hexway()), updated());
    assert!(hands.before("start new", "wait for start") && hands.before("wait for start", "clean up"), "{:?}", hands.calls);
}

#[test]
fn a_version_still_starting_after_the_wait_is_left_and_the_old_one_stays_kept() {
    let mut hands = Recorder { openings: vec![Opening::StillStarting], ..Recorder::default() };
    assert_eq!(run_install(&mut hands, &update_by_hexway()), updated());
    assert!(hands.had("keep previous") && !hands.had("clean up") && !hands.had("ask DoesNotStart"), "{:?}", hands.calls);
}

#[test]
fn a_version_that_ends_at_its_start_is_put_back_only_on_the_click_and_then_skipped() {
    let ended = || vec![Opening::Ended];
    let mut kept = Recorder { openings: ended(), answers: vec![Answer::Stop], ..Recorder::default() };
    assert_eq!(run_install(&mut kept, &update_by_hexway()), RunEnd::Stopped);
    assert!(!kept.had("put old back") && !kept.had("skip") && !kept.had("clean up"), "{:?}", kept.calls);
    assert!(kept.had("keep previous"), "the way back stays");
    let mut back = Recorder { openings: ended(), answers: vec![Answer::PutBack], ..Recorder::default() };
    assert_eq!(run_install(&mut back, &update_by_hexway()), RunEnd::WentBack { opened: true });
    let at = |call: &str| back.calls.iter().rposition(|made| made == call).expect(call);
    assert!(at("quit") < at("settle") && at("settle") < at("put old back"), "{:?}", back.calls);
    assert!(at("put old back") < at("start new") && back.had("skip"), "{:?}", back.calls);
    let mut again = Recorder { openings: ended(), answers: vec![Answer::TryAgain], ..Recorder::default() };
    assert_eq!(run_install(&mut again, &update_by_hexway()), updated(), "it started the second time");
    assert!(again.had("clean up") && !again.had("skip"));
}

#[test]
fn a_new_program_windows_will_not_open_is_asked_about_as_one_that_does_not_start() {
    let start = Some(FinishProblem::NotOpened(NotOpened::Blocked));
    let mut hands = Recorder { start, answers: vec![Answer::Stop], ..Recorder::default() };
    assert_eq!(run_install(&mut hands, &update_by_hexway()), RunEnd::Stopped);
    assert!(hands.had("ask DoesNotStart") && !hands.had("clean up"), "{:?}", hands.calls);
    // Only Setup could not start it: the version itself may well be fine.
    let mut outside = Recorder { start: Some(FinishProblem::Breakaway), ..Recorder::default() };
    let case = FinishCase { problem: Some(FinishProblem::Breakaway), ..FinishCase::default() };
    assert_eq!(run_install(&mut outside, &update_by_hexway()), RunEnd::Finished(case));
    assert!(outside.had("keep previous") && !outside.had("clean up"), "not seen started: {:?}", outside.calls);
}

#[test]
fn an_undo_that_does_not_land_opens_nothing_and_skips_nothing() {
    let mut hands =
        Recorder { openings: vec![Opening::Ended], answers: vec![Answer::PutBack], put_back_fails: true, ..Recorder::default() };
    assert_eq!(run_install(&mut hands, &update_by_hexway()), RunEnd::Stopped);
    assert!(hands.had("ask NotPutBack"));
    assert_eq!(hands.calls.iter().filter(|call| *call == "start new").count(), 1);
    assert!(!hands.had("skip") && !hands.had("clean up"));
}

#[test]
fn a_run_the_person_started_ends_as_before_with_nothing_waited_for() {
    let mut hands = Recorder::default();
    assert_eq!(run_install(&mut hands, &update()), updated());
    assert!(!hands.had("wait for start") && hands.had("keep previous") && !hands.had("clean up"), "nobody saw it run");
}

#[test]
fn an_update_ends_with_nothing_changed_when_hexway_turned_busy() {
    let mut hands = Recorder { busy: Some(Busy::Routine), late_hexway: true, ..Recorder::default() };
    assert_eq!(run_install(&mut hands, &update_by_hexway()), RunEnd::Failed(RunFailure::Busy(Busy::Routine)));
    assert!(hands.had("unstage") && !hands.had("quit") && !hands.had("swap") && !hands.had("reopen old"), "{:?}", hands.calls);
    let mut chosen = Recorder { busy: Some(Busy::Routine), ..Recorder::default() };
    assert_eq!(run_install(&mut chosen, &update()), updated(), "the first page said so, and the person chose");
}

#[test]
fn work_not_saved_waits_on_the_person_and_giving_up_leaves_hexway_running() {
    let unsaved = QuitAnswer::Busy(Busy::UnsavedEdit);
    let mut saved = Recorder { quits: vec![unsaved, QuitAnswer::Ended], answers: vec![Answer::TryAgain], ..Recorder::default() };
    assert_eq!(run_install(&mut saved, &update()), updated());
    assert!(saved.before("ask Unsaved(UnsavedEdit)", "swap"));
    let mut left = Recorder { quits: vec![unsaved], answers: vec![Answer::Stop], late_hexway: true, ..Recorder::default() };
    assert_eq!(run_install(&mut left, &update()), RunEnd::Stopped);
    assert!(left.had("unstage") && !left.had("swap") && !left.had("reopen old"), "{:?}", left.calls);
    let mut gone = Recorder { quits: vec![unsaved], answers: vec![Answer::Stop], ..Recorder::default() };
    run_install(&mut gone, &update());
    assert!(gone.had("reopen old"), "a Hexway that quit since opens again");
}

#[test]
fn a_hexway_in_another_session_stops_every_run_before_anything_quits() {
    let elsewhere = || vec![LeftRunning::OtherSession];
    for job in [update(), update_by_hexway(), fresh()] {
        let mut hands = Recorder { left: elsewhere(), answers: vec![Answer::Stop], ..Recorder::default() };
        assert_eq!(run_install(&mut hands, &job), RunEnd::Stopped);
        assert!(hands.had("ask OtherSession") && hands.had("unstage"), "{:?}", hands.calls);
        assert!(!hands.had("quit") && !hands.had("mark") && !hands.had("swap"), "{:?}", hands.calls);
    }
    let mut closed = Recorder { left: elsewhere(), answers: vec![Answer::TryAgain], ..Recorder::default() };
    assert_eq!(run_install(&mut closed, &update()), updated());
}

#[test]
fn a_program_left_running_at_the_swap_stops_it_and_hexway_opens_again() {
    for (left, asks) in [(LeftRunning::OtherSession, "ask OtherSession"), (LeftRunning::Here, "ask InUse")] {
        let mut hands = Recorder { left: vec![LeftRunning::Nothing, left], answers: vec![Answer::Stop], ..Recorder::default() };
        assert_eq!(run_install(&mut hands, &update()), RunEnd::Stopped);
        assert!(hands.before("quit", asks) && hands.before("reopen old", asks), "{:?}", hands.calls);
        assert!(!hands.had("mark") && !hands.had("swap") && !hands.had("restore record"), "{:?}", hands.calls);
    }
}

#[test]
fn a_hexway_still_quitting_as_the_person_gives_up_opens_again_once_it_ended() {
    for quits in [vec![QuitAnswer::StillRunning], vec![QuitAnswer::StillRunning, QuitAnswer::Cancelled]] {
        let answers = vec![if quits.len() == 1 { Answer::Stop } else { Answer::TryAgain }];
        let mut hands = Recorder { quits, answers, late_hexway: true, ends_late: true, ..Recorder::default() };
        run_install(&mut hands, &update());
        assert!(hands.before("quit", "reopen old") && !hands.had("swap"), "{:?}", hands.calls);
    }
}

#[test]
fn a_stop_that_lands_during_the_look_before_the_swap_stops_the_run() {
    let mut hands = Recorder { stop_at_the_look: true, ..Recorder::default() };
    assert_eq!(run_install(&mut hands, &update()), RunEnd::Cancelled);
    assert!(hands.had("reopen old") && !hands.had("mark") && !hands.had("swap"), "{:?}", hands.calls);
}

#[test]
fn a_stop_too_late_for_the_update_does_not_stand_in_the_way_of_putting_back() {
    let (openings, answers) = (vec![Opening::Ended], vec![Answer::PutBack]);
    let mut hands = Recorder { stop_at_the_commit: true, openings, answers, ..Recorder::default() };
    assert_eq!(run_install(&mut hands, &update_by_hexway()), RunEnd::WentBack { opened: true });
    assert!(hands.had("swap") && !hands.cancelled, "{:?}", hands.calls);
}

#[test]
fn a_version_put_back_opens_only_once_the_new_one_is_noted_as_skipped() {
    let mut hands = Recorder { openings: vec![Opening::Ended], answers: vec![Answer::PutBack], ..Recorder::default() };
    run_install(&mut hands, &update_by_hexway());
    let at = |call: &str| hands.calls.iter().rposition(|made| made == call).expect(call);
    assert!(at("skip") < at("start new"), "{:?}", hands.calls);
}

#[test]
fn putting_back_that_failed_can_be_tried_again() {
    let answers = vec![Answer::PutBack, Answer::TryAgain, Answer::Stop];
    let mut hands = Recorder { openings: vec![Opening::Ended], answers, put_back_fails: true, ..Recorder::default() };
    assert_eq!(run_install(&mut hands, &update_by_hexway()), RunEnd::Stopped);
    assert_eq!(hands.calls.iter().filter(|call| *call == "put old back").count(), 2, "{:?}", hands.calls);
    assert!(hands.had("keep previous") && !hands.had("clean up"), "{:?}", hands.calls);
}

#[test]
fn a_program_that_hangs_with_work_not_saved_is_said_as_that_from_the_second_try_and_never_ended() {
    let hung = QuitAnswer::Hung(Busy::UnsavedEdit);
    let answers = vec![Answer::TryAgain, Answer::TryAgain, Answer::Stop];
    let mut hands = Recorder { quits: vec![hung, hung, hung], answers, late_hexway: true, ..Recorder::default() };
    assert_eq!(run_install(&mut hands, &update()), RunEnd::Stopped);
    let asked: Vec<&str> = hands.calls.iter().filter_map(|call| call.strip_prefix("ask ")).collect();
    assert_eq!(asked, ["Unsaved(UnsavedEdit)", "NotAnswering(UnsavedEdit)", "NotAnswering(UnsavedEdit)"]);
    assert!(!hands.had("end") && !hands.had("swap"), "{:?}", hands.calls);
}

#[test]
fn a_program_that_may_be_running_stops_the_run_before_anything_changes() {
    let left = || vec![LeftRunning::Unknown];
    let mut hands = Recorder { left: left(), answers: vec![Answer::Stop], ..Recorder::default() };
    assert_eq!(run_install(&mut hands, &update()), RunEnd::Stopped);
    assert!(hands.had("ask MaybeRunning") && !hands.had("quit") && !hands.had("swap"), "{:?}", hands.calls);
    let mut later = Recorder { left: vec![LeftRunning::Nothing, LeftRunning::Unknown], ..Recorder::default() };
    assert_eq!(run_install(&mut later, &update()), RunEnd::Stopped);
    assert!(later.had("ask MaybeRunning") && later.had("reopen old") && !later.had("mark"), "{:?}", later.calls);
}

#[test]
fn a_later_setup_puts_a_kept_version_back_as_the_same_run_does() {
    let mut hands = Recorder::default();
    assert_eq!(run_way_back(&mut hands), RunEnd::WentBack { opened: true });
    let order = ["quit", "settle", "look before the swap", "put old back", "put settings back", "clean up", "skip", "start new"];
    let at: Vec<usize> = order.iter().map(|call| hands.calls.iter().position(|made| made == call).expect(call)).collect();
    assert!(at.is_sorted(), "{:?}", hands.calls);
    let mut fails = Recorder { put_back_fails: true, answers: vec![Answer::TryAgain, Answer::Stop], ..Recorder::default() };
    assert_eq!(run_way_back(&mut fails), RunEnd::Stopped);
    assert!(!fails.had("clean up") && !fails.had("start new") && !fails.had("skip"), "{:?}", fails.calls);
}
