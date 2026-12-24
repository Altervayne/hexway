//! The hang judge on a fake clock: what reads as hung, when the person is
//! asked, and what closes the question. Times are written from the judge's
//! own constants, so a retuned threshold keeps the same story.

// -- Std Imports --
use std::time::Duration;

// -- Crate Imports --
use super::hang_judge::{
    ASK_AGAIN_AFTER, Choice, GAP_LIMIT, HUNG_FOR, HangJudge, HangStep, HungThread, LOOK_EVERY, Spared, ThreadLooks,
};
use super::hang_lines::{asked_line, choice_line, responds_line, spared_line};
use crate::app::takeover::WayBack;

pub(super) const IDLE: ThreadLooks = ThreadLooks { ui: Some(false), tray: Some(false), explorer_age: None, work_age: None };
pub(super) const UI_HUNG: ThreadLooks = ThreadLooks { ui: Some(true), ..IDLE };
pub(super) const TRAY_HUNG: ThreadLooks = ThreadLooks { tray: Some(true), ..IDLE };

/// The threshold, the look interval and the gap limit, in seconds.
pub(super) const H: u64 = HUNG_FOR.as_secs();
const STEP: u64 = LOOK_EVERY.as_secs();
const GAP: u64 = GAP_LIMIT.as_secs();

pub(super) fn seconds(value: u64) -> Duration {
    Duration::from_secs(value)
}

/// Look every interval from `from` to `to`, both included, and return every
/// step that was not nothing, with its time.
pub(super) fn looks(judge: &mut HangJudge, from: u64, to: u64, looks: ThreadLooks) -> Vec<(u64, HangStep)> {
    (from..=to)
        .step_by(STEP as usize)
        .map(|at| (at, judge.look(seconds(at), looks)))
        .filter(|(_, step)| *step != HangStep::Nothing)
        .collect()
}

// The question comes soon enough to beat a reboot: the guardian adds at most
// 3 s to the 5 s Windows takes, and a gap is longer than one interval. Held
// at compile time, so a retune past either fails the build.
const _: () = assert!(H + STEP <= 3);
const _: () = assert!(GAP > STEP);

#[test]
fn threads_idle_in_their_message_wait_never_read_hung() {
    let mut judge = HangJudge::new(true);
    assert_eq!(looks(&mut judge, 0, 3_600, IDLE), [], "an idle hour");
    let unfound = ThreadLooks { tray: None, ..IDLE };
    assert_eq!(looks(&mut judge, 3_601, 3_700, unfound), [], "no tray window before the tray is taken");
    assert!(!judge.asking());
}

#[test]
fn hexway_is_hung_once_a_thread_read_hung_at_every_look_for_the_threshold() {
    let mut judge = HangJudge::new(true);
    assert_eq!(looks(&mut judge, 0, H - 1, UI_HUNG), [], "not yet");
    assert_eq!(judge.look(seconds(H), UI_HUNG), HangStep::Ask(HungThread::Ui), "at the threshold");
    assert!(judge.asking());
    assert_eq!(looks(&mut judge, H + 1, H + 40, UI_HUNG), [], "asked once");

    let mut tray = HangJudge::new(true);
    assert_eq!(looks(&mut tray, 0, H + 10, TRAY_HUNG), [(H, HangStep::Ask(HungThread::Tray))], "the tray thread alike");
}

#[test]
fn one_look_that_responds_starts_the_count_again() {
    let mut judge = HangJudge::new(true);
    assert_eq!(looks(&mut judge, 0, H - 1, UI_HUNG), []);
    assert_eq!(judge.look(seconds(H), IDLE), HangStep::Nothing);
    let again = H + 1;
    assert_eq!(looks(&mut judge, again, again + H - 1, UI_HUNG), [], "counted from the next hung look");
    assert_eq!(judge.look(seconds(again + H), UI_HUNG), HangStep::Ask(HungThread::Ui));
}

#[test]
fn a_gap_between_looks_over_the_limit_starts_the_count_again() {
    let mut judge = HangJudge::new(true);
    assert_eq!(looks(&mut judge, 0, H - 1, UI_HUNG), []);
    // The machine slept from H - 1 s to 300 s.
    assert_eq!(looks(&mut judge, 300, 300 + H - 1, UI_HUNG), [], "counted from the wake");
    assert_eq!(judge.look(seconds(300 + H), UI_HUNG), HangStep::Ask(HungThread::Ui));

    let mut close = HangJudge::new(true);
    assert_eq!(close.look(seconds(0), UI_HUNG), HangStep::Nothing);
    assert_eq!(close.look(seconds(GAP), UI_HUNG), HangStep::Ask(HungThread::Ui), "a gap of exactly the limit keeps the count");
}

#[test]
fn the_question_closes_once_every_thread_responds_again() {
    let mut judge = HangJudge::new(true);
    assert_eq!(looks(&mut judge, 0, H, UI_HUNG), [(H, HangStep::Ask(HungThread::Ui))]);
    assert_eq!(judge.look(seconds(H + 1), TRAY_HUNG), HangStep::Nothing, "the tray still hangs");
    assert_eq!(judge.look(seconds(H + 2), IDLE), HangStep::Responds { asked: true });
    assert!(!judge.asking());
    assert_eq!(judge.answer(seconds(H + 3), Choice::End), None, "an End after the question closed ends nothing");
    assert_eq!(judge.way_back(), WayBack::Guardian);
    let later = H + 4;
    assert_eq!(looks(&mut judge, later, later + H - 1, UI_HUNG), [], "a new hang is counted from its start");
    assert_eq!(judge.look(seconds(later + H), UI_HUNG), HangStep::Ask(HungThread::Ui));
}

#[test]
fn a_sleep_while_asked_keeps_the_question() {
    let mut judge = HangJudge::new(true);
    assert_eq!(looks(&mut judge, 0, H, UI_HUNG), [(H, HangStep::Ask(HungThread::Ui))]);
    assert_eq!(judge.look(seconds(500), UI_HUNG), HangStep::Nothing);
    assert!(judge.asking(), "still hung after the wake");
}

#[test]
fn wait_asks_again_after_sixty_seconds_of_the_same_hang() {
    let mut judge = HangJudge::new(true);
    assert_eq!(looks(&mut judge, 0, H, UI_HUNG), [(H, HangStep::Ask(HungThread::Ui))]);
    let waited = H + 1;
    assert_eq!(judge.answer(seconds(waited), Choice::Wait), Some(Choice::Wait));
    assert!(!judge.asking() && judge.looks());
    let again = waited + ASK_AGAIN_AFTER.as_secs();
    assert_eq!(looks(&mut judge, waited, again - 1, UI_HUNG), [], "not before sixty seconds");
    assert_eq!(judge.look(seconds(again), UI_HUNG), HangStep::Ask(HungThread::Ui));

    let mut recovered = HangJudge::new(true);
    looks(&mut recovered, 0, H, UI_HUNG);
    recovered.answer(seconds(waited), Choice::Wait);
    assert_eq!(recovered.look(seconds(waited + 1), IDLE), HangStep::Responds { asked: false }, "no question to close");
    assert_eq!(looks(&mut recovered, waited + 2, 90, IDLE), []);
}

#[test]
fn end_awaits_hexway_s_end_and_records_a_hang() {
    let mut judge = HangJudge::new(true);
    looks(&mut judge, 0, H, UI_HUNG);
    assert_eq!(judge.answer(seconds(H + 1), Choice::End), Some(Choice::End));
    assert!(!judge.looks(), "no more looks while its end is awaited");
    assert_eq!(judge.look(seconds(H + 2), IDLE), HangStep::Nothing);
    assert_eq!(judge.way_back(), WayBack::Hang);
    assert_eq!(judge.way_back().last_end(), crate::config::LastEnd::Hang);

    let mut refused = HangJudge::new(true);
    looks(&mut refused, 0, H, UI_HUNG);
    refused.answer(seconds(H + 1), Choice::End);
    refused.end_failed(seconds(H + 1));
    assert!(refused.looks());
    assert_eq!(refused.way_back(), WayBack::Guardian, "it was not ended");
}

#[test]
fn an_exit_while_asked_closes_the_question_and_settles_as_a_crash() {
    let mut judge = HangJudge::new(true);
    looks(&mut judge, 0, H, UI_HUNG);
    assert!(judge.asking(), "the guardian closes the question it shows");
    assert_eq!(judge.way_back(), WayBack::Guardian, "the normal exit path, ended by no one here");
}

#[test]
fn a_guardian_that_never_asks_says_the_hang_once_and_its_end() {
    let mut judge = HangJudge::new(false);
    assert_eq!(looks(&mut judge, 0, 300, UI_HUNG), [(H, HangStep::Hung(HungThread::Ui))], "never asked");
    assert!(!judge.asking());
    assert_eq!(judge.look(seconds(301), IDLE), HangStep::Responds { asked: false });
}

#[test]
fn its_lines_name_the_thread_and_say_when() {
    assert_eq!(
        asked_line(HungThread::Tray, Some(seconds(41)), None, 5),
        "hexway: guardian: Hexway is not responding (thread=tray explorer_age=41s work_age=none), \
         so the person is asked whether to end it (unix time 5)"
    );
    assert_eq!(
        spared_line(HungThread::Ui, Spared::ExplorerStarting, 9),
        "hexway: guardian: Hexway is not responding (thread=ui) while Explorer has just started, \
         so the person is not asked yet (unix time 9)"
    );
    assert!(spared_line(HungThread::Tray, Spared::AtWork, 9).contains("(thread=tray) while it starts, takes the taskbar"));
    assert!(choice_line(Choice::End, 6).contains("chose End, so Hexway is ended (unix time 6)"));
    assert!(choice_line(Choice::Wait, 7).contains("asked again in 60 s"));
    assert!(responds_line(8).ends_with("the question is closed (unix time 8)"));
}
