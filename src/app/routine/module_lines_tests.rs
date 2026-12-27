//! What a run and the chip say of a module that is not added: a step that
//! needs one fails as any step that cannot run, asked about, skipped or
//! stopping the run as it says, and the end line names the module; a line
//! about one waits for the run to leave the chip and then has its whole time;
//! and a line that follows another comes after it, never over it.

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::{Answer, DONE_SHOWN_FOR, ENDED_SHOWN_FOR, PlannedStep, RoutineRunner, RunPlan, StepWork};
use crate::config::{Module, OnFailure};
use crate::locale::Catalog;
use crate::ui::copy::{Phrase, not_added, not_added_reason};
use crate::ui::{LineOffer, RunChipMode};

const SHOWN_FOR: Duration = Duration::from_secs(5);

fn step(work: StepWork, on_failure: OnFailure) -> PlannedStep {
    PlannedStep { label: Phrase::verbatim("Pick colour"), work, on_failure, timeout: Duration::from_secs(15), window: None }
}

fn missing(on_failure: OnFailure) -> PlannedStep {
    step(StepWork::NotAdded(not_added_reason(Module::Hexpick)), on_failure)
}

fn wait() -> PlannedStep {
    step(StepWork::Wait(Duration::from_secs(2)), OnFailure::Ask)
}

fn started(steps: Vec<PlannedStep>, now: Instant) -> RoutineRunner {
    let mut runner = RoutineRunner::default();
    runner.start(RunPlan { routine: "work".to_owned(), name: Phrase::verbatim("Work"), steps, finish_on: None }, now);
    runner
}

fn mode(runner: &RoutineRunner, now: Instant) -> Option<RunChipMode> {
    runner.chip_view(now).map(|view| view.mode)
}

/// The line on the chip, when it shows one.
fn line(runner: &RoutineRunner, now: Instant) -> Option<String> {
    match mode(runner, now)? {
        RunChipMode::Ended { line, .. } => Some(line.render(Catalog::english())),
        _ => None,
    }
}

#[test]
fn a_step_without_its_module_asks_stops_or_is_skipped_as_it_says_and_the_module_is_named() {
    let now = Instant::now();
    let asked = started(vec![missing(OnFailure::Ask)], now);
    match mode(&asked, now) {
        Some(RunChipMode::Paused { notice, .. }) => assert!(notice.render(Catalog::english()).contains("Hexpick is not added")),
        other => panic!("{other:?}"),
    }
    let stopped = started(vec![missing(OnFailure::Stop), wait()], now);
    assert!(line(&stopped, now).expect("ended").contains("Hexpick is not added"), "{:?}", line(&stopped, now));
    let skipped = started(vec![missing(OnFailure::Skip), missing(OnFailure::Skip)], now);
    let said = line(&skipped, now).expect("ended");
    assert_eq!(said.matches("Hexpick is not added").count(), 1, "{said}");
}

#[test]
fn an_end_line_that_names_a_module_stays_long_enough_to_read() {
    let now = Instant::now();
    let mut runner = started(vec![missing(OnFailure::Skip)], now);
    runner.tick(now + DONE_SHOWN_FOR);
    assert!(line(&runner, now).is_some(), "longer than a plain end");
    runner.tick(now + ENDED_SHOWN_FOR);
    assert_eq!(line(&runner, now), None);
}

#[test]
fn a_step_asked_about_and_skipped_is_still_named_at_the_end() {
    let now = Instant::now();
    let mut runner = started(vec![missing(OnFailure::Ask)], now);
    runner.on_answer(Answer::Skip, now);
    assert!(line(&runner, now).is_some_and(|line| line.contains("Hexpick is not added")));
}

#[test]
fn a_line_said_while_a_run_holds_the_chip_shows_after_it_for_its_whole_time() {
    let now = Instant::now();
    let mut runner = started(vec![wait()], now);
    runner.note_seen_line(not_added(Module::Hexpick), None, SHOWN_FOR, now);
    let ended = now + Duration::from_secs(2);
    runner.tick(ended);
    assert_eq!(line(&runner, ended).as_deref(), Some("Done"), "the run's own end first");
    let free = ended + DONE_SHOWN_FOR;
    runner.tick(free);
    assert_eq!(line(&runner, free).as_deref(), Some("Hexpick is not added."));
    assert_eq!(runner.next_wake(free), Some(free + SHOWN_FOR));
    runner.tick(free + SHOWN_FOR);
    assert_eq!(line(&runner, free), None);
}

#[test]
fn a_run_s_end_closed_by_hand_leaves_the_line_that_waited_behind_it() {
    let now = Instant::now();
    let mut runner = started(vec![missing(OnFailure::Stop)], now);
    runner.note_seen_line(not_added(Module::Hexspan), None, SHOWN_FOR, now);
    runner.close();
    assert_eq!(line(&runner, now).as_deref(), Some("Hexspan is not added."));
    assert_eq!(runner.next_wake(now), Some(now), "its time starts at once");
    runner.tick(now);
    assert_eq!(runner.next_wake(now), Some(now + SHOWN_FOR));
    runner.close();
    assert_eq!(line(&runner, now), None);
}

#[test]
fn a_line_after_another_waits_for_it_to_go_and_then_has_its_whole_time() {
    let now = Instant::now();
    let later = Duration::from_secs(20);
    let mut runner = RoutineRunner::default();
    runner.note_line(Phrase::verbatim("first"), None, SHOWN_FOR, now);
    runner.note_line_after(Phrase::verbatim("second"), Some(LineOffer::Keyboard), later, now);
    assert_eq!(line(&runner, now).as_deref(), Some("first"));
    let gone = now + SHOWN_FOR;
    runner.tick(gone);
    assert_eq!(line(&runner, gone).as_deref(), Some("second"));
    assert_eq!((runner.line_offer(), runner.next_wake(gone)), (Some(Some(LineOffer::Keyboard)), Some(gone + later)));
    runner.close();
    assert_eq!(line(&runner, gone), None);

    // On a free chip it shows at once.
    runner.note_line_after(Phrase::verbatim("alone"), None, later, now);
    assert_eq!(line(&runner, now).as_deref(), Some("alone"));
}
