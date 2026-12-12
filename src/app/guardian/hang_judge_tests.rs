//! The hang judge on a fake clock: what reads as hung, when the person is
//! asked, and what closes the question.

// -- Std Imports --
use std::time::Duration;

// -- Crate Imports --
use super::hang_judge::{
    ASK_AGAIN_AFTER, Choice, HangJudge, HangStep, HungThread, LOOK_EVERY, ThreadLooks, asked_line, choice_line,
    responds_line,
};
use crate::app::takeover::WayBack;

const IDLE: ThreadLooks = ThreadLooks { ui: Some(false), tray: Some(false) };
const UI_HUNG: ThreadLooks = ThreadLooks { ui: Some(true), tray: Some(false) };
const TRAY_HUNG: ThreadLooks = ThreadLooks { ui: Some(false), tray: Some(true) };

fn seconds(value: u64) -> Duration {
    Duration::from_secs(value)
}

/// Look every two seconds from `from` to `to`, both included, and return
/// every step that was not nothing, with its time.
fn looks(judge: &mut HangJudge, from: u64, to: u64, looks: ThreadLooks) -> Vec<(u64, HangStep)> {
    (from..=to)
        .step_by(LOOK_EVERY.as_secs() as usize)
        .map(|at| (at, judge.look(seconds(at), looks)))
        .filter(|(_, step)| *step != HangStep::Nothing)
        .collect()
}

#[test]
fn threads_idle_in_their_message_wait_never_read_hung() {
    let mut judge = HangJudge::new(true);
    assert_eq!(looks(&mut judge, 0, 3_600, IDLE), [], "an idle hour");
    let unfound = ThreadLooks { ui: Some(false), tray: None };
    assert_eq!(looks(&mut judge, 3_602, 3_700, unfound), [], "no tray window before the tray is taken");
    assert!(!judge.asking());
}

#[test]
fn hexway_is_hung_once_a_thread_read_hung_at_every_look_for_twenty_seconds() {
    let mut judge = HangJudge::new(true);
    for at in (0..=18).step_by(2) {
        assert_eq!(judge.look(seconds(at), UI_HUNG), HangStep::Nothing, "{at} s");
    }
    assert_eq!(judge.look(seconds(19), UI_HUNG), HangStep::Nothing, "19 s: not yet");
    assert_eq!(judge.look(seconds(20), UI_HUNG), HangStep::Ask(HungThread::Ui), "20 s");
    assert!(judge.asking());
    assert_eq!(looks(&mut judge, 22, 60, UI_HUNG), [], "asked once");

    let mut tray = HangJudge::new(true);
    assert_eq!(looks(&mut tray, 0, 30, TRAY_HUNG), [(20, HangStep::Ask(HungThread::Tray))], "the tray thread alike");
}

#[test]
fn one_look_that_responds_starts_the_count_again() {
    let mut judge = HangJudge::new(true);
    assert_eq!(looks(&mut judge, 0, 16, UI_HUNG), []);
    assert_eq!(judge.look(seconds(18), IDLE), HangStep::Nothing);
    assert_eq!(looks(&mut judge, 20, 38, UI_HUNG), [], "counted from 20 s again");
    assert_eq!(judge.look(seconds(40), UI_HUNG), HangStep::Ask(HungThread::Ui));
}

#[test]
fn a_gap_between_looks_over_six_seconds_starts_the_count_again() {
    let mut judge = HangJudge::new(true);
    assert_eq!(looks(&mut judge, 0, 14, UI_HUNG), []);
    // The machine slept from 14 s to 300 s.
    assert_eq!(looks(&mut judge, 300, 318, UI_HUNG), [], "counted from the wake");
    assert_eq!(judge.look(seconds(320), UI_HUNG), HangStep::Ask(HungThread::Ui));

    let mut close = HangJudge::new(true);
    assert_eq!(looks(&mut close, 0, 12, UI_HUNG), []);
    assert_eq!(close.look(seconds(18), UI_HUNG), HangStep::Nothing, "a gap of exactly six seconds keeps the count");
    assert_eq!(close.look(seconds(20), UI_HUNG), HangStep::Ask(HungThread::Ui));
}

#[test]
fn the_question_closes_once_every_thread_responds_again() {
    let mut judge = HangJudge::new(true);
    assert_eq!(looks(&mut judge, 0, 20, UI_HUNG), [(20, HangStep::Ask(HungThread::Ui))]);
    assert_eq!(judge.look(seconds(22), ThreadLooks { ui: Some(false), tray: Some(true) }), HangStep::Nothing, "the tray still hangs");
    assert_eq!(judge.look(seconds(24), IDLE), HangStep::Responds { asked: true });
    assert!(!judge.asking());
    assert_eq!(judge.answer(seconds(25), Choice::End), None, "an End after the question closed ends nothing");
    assert_eq!(judge.way_back(), WayBack::Guardian);
    assert_eq!(looks(&mut judge, 26, 44, UI_HUNG), [], "a new hang is counted from its start");
    assert_eq!(judge.look(seconds(46), UI_HUNG), HangStep::Ask(HungThread::Ui));
}

#[test]
fn a_sleep_while_asked_keeps_the_question() {
    let mut judge = HangJudge::new(true);
    assert_eq!(looks(&mut judge, 0, 20, UI_HUNG), [(20, HangStep::Ask(HungThread::Ui))]);
    assert_eq!(judge.look(seconds(500), UI_HUNG), HangStep::Nothing);
    assert!(judge.asking(), "still hung after the wake");
}

#[test]
fn wait_asks_again_after_sixty_seconds_of_the_same_hang() {
    let mut judge = HangJudge::new(true);
    assert_eq!(looks(&mut judge, 0, 20, UI_HUNG), [(20, HangStep::Ask(HungThread::Ui))]);
    assert_eq!(judge.answer(seconds(21), Choice::Wait), Some(Choice::Wait));
    assert!(!judge.asking() && judge.looks());
    let again = 21 + ASK_AGAIN_AFTER.as_secs();
    assert_eq!(looks(&mut judge, 22, again - 1, UI_HUNG), [], "not before sixty seconds");
    assert_eq!(judge.look(seconds(again + 1), UI_HUNG), HangStep::Ask(HungThread::Ui));

    let mut recovered = HangJudge::new(true);
    looks(&mut recovered, 0, 20, UI_HUNG);
    recovered.answer(seconds(21), Choice::Wait);
    assert_eq!(recovered.look(seconds(22), IDLE), HangStep::Responds { asked: false }, "no question to close");
    assert_eq!(looks(&mut recovered, 24, 90, IDLE), []);
}

#[test]
fn end_awaits_hexway_s_end_and_records_a_hang() {
    let mut judge = HangJudge::new(true);
    looks(&mut judge, 0, 20, UI_HUNG);
    assert_eq!(judge.answer(seconds(21), Choice::End), Some(Choice::End));
    assert!(!judge.looks(), "no more looks while its end is awaited");
    assert_eq!(judge.look(seconds(22), IDLE), HangStep::Nothing);
    assert_eq!(judge.way_back(), WayBack::Hang);
    assert_eq!(judge.way_back().last_end(), crate::config::LastEnd::Hang);

    let mut refused = HangJudge::new(true);
    looks(&mut refused, 0, 20, UI_HUNG);
    refused.answer(seconds(21), Choice::End);
    refused.end_failed(seconds(21));
    assert!(refused.looks());
    assert_eq!(refused.way_back(), WayBack::Guardian, "it was not ended");
}

#[test]
fn an_exit_while_asked_closes_the_question_and_settles_as_a_crash() {
    let mut judge = HangJudge::new(true);
    looks(&mut judge, 0, 20, UI_HUNG);
    assert!(judge.asking(), "the guardian closes the question it shows");
    assert_eq!(judge.way_back(), WayBack::Guardian, "the normal exit path, ended by no one here");
}

#[test]
fn a_guardian_that_never_asks_says_the_hang_once_and_its_end() {
    let mut judge = HangJudge::new(false);
    assert_eq!(looks(&mut judge, 0, 300, UI_HUNG), [(20, HangStep::Hung(HungThread::Ui))], "never asked");
    assert!(!judge.asking());
    assert_eq!(judge.look(seconds(302), IDLE), HangStep::Responds { asked: false });
}

#[test]
fn its_lines_name_the_thread_and_say_when() {
    assert_eq!(
        asked_line(HungThread::Tray, 5),
        "hexway: guardian: Hexway is not responding (thread=tray), so the person is asked whether to end it (unix time 5)"
    );
    assert!(choice_line(Choice::End, 6).contains("chose End, so Hexway is ended (unix time 6)"));
    assert!(choice_line(Choice::Wait, 7).contains("asked again in 60 s"));
    assert!(responds_line(8).ends_with("the question is closed (unix time 8)"));
}
