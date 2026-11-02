//! The ask before a run, answered: Esc runs nothing and says which run was
//! cancelled, nothing answers it before it has been laid out and armed, a held
//! Enter never answers it, and an ask that offers no Trust only ever runs
//! once. The fixtures are `ask_tests`'s.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::{armed, ask, asking, measure, steps};
use crate::ui::start::commands::AskAnswer;
use crate::ui::start::start_tests::{opened, press};
use crate::ui::start::{Start, StartAction, StartKey, StartKeyEvent, Target};

fn asked(start: &mut Start, event: StartKeyEvent) -> StartAction {
    start.on_key_at(event, armed()).action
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
fn an_ask_that_offers_no_trust_only_runs_once() {
    let mut start = asking(ask(steps(3), false), false);
    let dialog = start.runs.ask.as_ref().unwrap();
    assert!(
        dialog
            .buttons
            .iter()
            .all(|(_, target, _)| *target != Target::AskTrust)
    );
    assert!(matches!(
        start.answer_ask(AskAnswer::Trust, armed()).action,
        StartAction::Asked {
            answer: AskAnswer::RunOnce,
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
