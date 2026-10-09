//! The ask before a run: every step of a long routine can be brought into
//! view, by keys or by the wheel down to a touchpad's smallest steps, and
//! none is cut off; Esc runs nothing, nothing answers it before it has been
//! laid out and armed, a held Enter never answers it, Trust is taken only
//! once every step has been in view, and an ask that offers no Trust only
//! ever runs once.

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::ask_layout::{DIALOG_PADDING, DIALOG_WIDTH};
use super::commands::{AskAnswer, AskLine, RunAsk};
use super::start_tests::{opened, press};
use super::{Start, StartAction, StartKey, StartKeyEvent, StartPointerEvent, StartRun};
use crate::config::TileTarget;

/// A caption's width: 7 DIP a character.
fn measure(text: &str) -> f32 {
    text.chars().count() as f32 * 7.0
}

fn ask(lines: Vec<AskLine>, offers_trust: bool) -> RunAsk {
    RunAsk {
        title: "Run Work?".to_owned(),
        name: "Work".to_owned(),
        intro: "It will do all of this, in order:".to_owned(),
        lines,
        offers_trust,
        trust: Vec::new(),
        run: StartRun::Command {
            target: TileTarget::Routine("work".to_owned()),
            label: "Work".to_owned(),
        },
    }
}

/// `count` steps, the fifth too long for one line.
fn steps(count: usize) -> Vec<AskLine> {
    (1..=count)
        .map(|step| AskLine {
            text: if step == 5 {
                format!("Runs robocopy {} /MIR", "C:\\Data\\".repeat(20))
            } else {
                format!("Opens step {step}")
            },
            critical: step == count,
        })
        .collect()
}

/// Start showing `ask`, opened while Enter was `enter_down`.
fn asking(ask: RunAsk, enter_down: bool) -> Start {
    let mut start = opened(Vec::new());
    start.enter_down = enter_down;
    start.show_ask(ask);
    start.lay_out_ask_with(&|text, _| measure(text));
    start
}

/// A moment after the ask has armed.
fn armed() -> Instant {
    Instant::now() + Duration::from_millis(400)
}

fn asked(start: &mut Start, event: StartKeyEvent) -> StartAction {
    start.on_key_at(event, armed()).action
}

#[test]
fn every_step_of_a_long_routine_can_be_scrolled_into_view() {
    let mut start = asking(ask(steps(25), true), false);
    let size = start.size;
    let dialog = start.runs.ask.as_ref().expect("the ask is open");
    let text_width = DIALOG_WIDTH - DIALOG_PADDING * 2.0 - 32.0;
    assert!(dialog.rows.len() > 25, "the long step wraps");
    assert!(
        dialog
            .rows
            .iter()
            .all(|row| measure(&row.text) <= text_width)
    );
    let numbered: Vec<usize> = dialog
        .rows
        .iter()
        .filter(|row| row.first)
        .map(|row| row.step)
        .collect();
    assert_eq!(numbered, (1..=25).collect::<Vec<_>>());
    assert!(dialog.shown_rows < dialog.rows.len());
    assert!(dialog.bounds.top >= 0.0 && dialog.bounds.bottom <= size.height);
    for (bounds, ..) in &dialog.buttons {
        assert!(bounds.top >= dialog.bounds.top && bounds.bottom <= dialog.bounds.bottom);
        assert!(bounds.left >= dialog.bounds.left);
    }
    assert!(!dialog.seen_end);
    let total = dialog.rows.len();
    let mut seen = vec![false; total];
    loop {
        let dialog = start.runs.ask.as_ref().expect("the ask is open");
        let end = (dialog.scroll + dialog.shown_rows).min(total);
        seen[dialog.scroll..end].fill(true);
        if dialog.scroll == dialog.last_scroll() {
            break;
        }
        assert!(
            start
                .on_key_at(press(StartKey::Down, false), armed())
                .redraw
        );
    }
    assert!(seen.iter().all(|&shown| shown), "every row came into view");
    assert!(start.runs.ask.as_ref().unwrap().seen_end);
    assert!(
        !start
            .on_key_at(press(StartKey::Down, false), armed())
            .redraw
    );
    start.on_key_at(press(StartKey::Home, false), armed());
    assert_eq!(start.runs.ask.as_ref().unwrap().scroll, 0);
    start.on_key_at(press(StartKey::PageDown, false), armed());
    let dialog = start.runs.ask.as_ref().unwrap();
    let paged = dialog.scroll;
    assert_eq!(paged, (dialog.shown_rows - 1).min(dialog.last_scroll()));
    assert!(start.scroll_ask(-3).redraw, "the wheel scrolls it too");
    assert_eq!(start.runs.ask.as_ref().unwrap().scroll, paged - 3);
}

#[test]
fn a_short_ask_fits_whole_and_has_been_read() {
    let start = asking(ask(steps(3), true), false);
    let dialog = start.runs.ask.as_ref().unwrap();
    assert_eq!(dialog.shown_rows, dialog.rows.len());
    assert!(dialog.seen_end);
}

#[test]
fn esc_runs_nothing_and_says_which_run_was_cancelled() {
    let shown = ask(steps(25), true);
    let mut start = asking(shown.clone(), false);
    assert_eq!(start.asked_run(), Some(&shown.run));
    assert_eq!(
        asked(&mut start, press(StartKey::Escape, false)),
        StartAction::AskCancelled(shown.run)
    );
    assert!(start.runs.ask.is_none());
    assert_eq!(start.asked_run(), None);
    assert_eq!(
        asked(&mut start, press(StartKey::Escape, false)),
        StartAction::Close,
        "with no ask up, Esc closes Start as before"
    );
}

#[test]
fn a_held_enter_never_answers_the_ask() {
    let mut start = asking(ask(steps(3), true), true);
    assert_eq!(
        asked(&mut start, press(StartKey::Enter, true)),
        StartAction::None
    );
    assert_eq!(
        asked(&mut start, press(StartKey::Enter, false)),
        StartAction::None,
        "an Enter that was down when it opened has to come up first"
    );
    asked(&mut start, StartKeyEvent::Released(StartKey::Enter));
    assert!(matches!(
        asked(&mut start, press(StartKey::Enter, false)),
        StartAction::Asked {
            answer: AskAnswer::RunOnce,
            ..
        }
    ));
}

#[test]
fn an_input_before_it_arms_is_refused() {
    let mut start = asking(ask(steps(3), true), false);
    let early = start.on_key_at(press(StartKey::Enter, false), Instant::now());
    assert_eq!(early.action, StartAction::None);
    assert!(start.runs.ask.is_some());
}

#[test]
fn trust_is_taken_only_once_every_step_has_been_in_view() {
    let mut start = asking(ask(steps(25), true), false);
    assert_eq!(
        start.answer_ask(AskAnswer::Trust, armed()).action,
        StartAction::None
    );
    assert!(start.runs.ask.is_some());
    assert!(matches!(
        start.answer_ask(AskAnswer::RunOnce, armed()).action,
        StartAction::Asked {
            answer: AskAnswer::RunOnce,
            ..
        }
    ));
    let mut start = asking(ask(steps(25), true), false);
    start.on_key_at(press(StartKey::End, false), armed());
    assert!(matches!(
        start.answer_ask(AskAnswer::Trust, armed()).action,
        StartAction::Asked {
            answer: AskAnswer::Trust,
            ..
        }
    ));
}

#[test]
fn an_ask_that_offers_no_trust_only_runs_once() {
    let mut start = asking(ask(steps(3), false), false);
    let dialog = start.runs.ask.as_ref().unwrap();
    assert!(
        dialog
            .buttons
            .iter()
            .all(|(_, target, _)| *target != super::Target::AskTrust)
    );
    assert!(matches!(
        start.answer_ask(AskAnswer::Trust, armed()).action,
        StartAction::Asked {
            answer: AskAnswer::RunOnce,
            ..
        }
    ));
}

fn wheel(start: &mut Start, delta: i32) -> bool {
    start
        .on_pointer_at(
            StartPointerEvent::Wheel {
                delta,
                control: false,
            },
            armed(),
        )
        .redraw
}

#[test]
fn the_wheel_scrolls_the_ask_and_small_touchpad_steps_add_up() {
    let mut start = asking(ask(steps(25), true), false);
    let scroll = |start: &Start| start.runs.ask.as_ref().unwrap().scroll;
    wheel(&mut start, -120);
    assert_eq!(scroll(&start), 3, "a notch is three rows");
    for _ in 0..3 {
        wheel(&mut start, -13);
    }
    assert_eq!(scroll(&start), 3, "39 units are not yet a row");
    wheel(&mut start, -1);
    assert_eq!(scroll(&start), 4);
    for _ in 0..8 {
        wheel(&mut start, 10);
    }
    assert_eq!(scroll(&start), 2, "they add up going back too");
}

#[test]
fn trust_stays_locked_while_one_row_is_unseen() {
    let mut start = asking(ask(steps(25), true), false);
    let last = start.runs.ask.as_ref().unwrap().last_scroll();
    start.scroll_ask(last as isize - 1);
    assert!(!start.runs.ask.as_ref().unwrap().seen_end);
    assert_eq!(
        start.answer_ask(AskAnswer::Trust, armed()).action,
        StartAction::None
    );
    start.scroll_ask(1);
    assert!(start.runs.ask.as_ref().unwrap().seen_end);
    assert!(matches!(
        start.answer_ask(AskAnswer::Trust, armed()).action,
        StartAction::Asked {
            answer: AskAnswer::Trust,
            ..
        }
    ));
}

#[test]
fn nothing_answers_the_ask_before_it_is_first_laid_out() {
    let mut start = opened(Vec::new());
    start.show_ask(ask(steps(3), true));
    assert_eq!(
        asked(&mut start, press(StartKey::Enter, false)),
        StartAction::None
    );
    assert_eq!(
        start.answer_ask(AskAnswer::RunOnce, armed()).action,
        StartAction::None
    );
    assert!(start.runs.ask.is_some());
    asked(&mut start, StartKeyEvent::Released(StartKey::Enter));
    start.lay_out_ask_with(&|text, _| measure(text));
    assert!(matches!(
        start.answer_ask(AskAnswer::RunOnce, armed()).action,
        StartAction::Asked { .. }
    ));
}
