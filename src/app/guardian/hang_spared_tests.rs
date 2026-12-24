//! The silences the hang judge spares, on a fake clock: Explorer having just
//! started, and Hexway's own mark, each within its cap.

// -- Std Imports --
use std::time::Duration;

// -- Crate Imports --
use super::hang_judge::{
    ASK_AGAIN_AFTER, Choice, HangJudge, HangStep, HungThread, SILENT_BEFORE_HUNG, SPARED_FOR, Spared, ThreadLooks,
};
use super::hang_judge_tests::{H, IDLE, TRAY_HUNG, UI_HUNG, looks, seconds};
use crate::app::takeover::EXPLORER_STARTING;

const UI_HUNG_EXPLORER_YOUNG: ThreadLooks = ThreadLooks { explorer_age: Some(Duration::ZERO), ..UI_HUNG };
const EXPLORER_OLD: Option<Duration> = Some(Duration::from_secs(3_600));
/// The seconds of silence behind a thread at the first look that reads it
/// hung, and how many seconds after that look a spared one is asked about.
const BEFORE: u64 = SILENT_BEFORE_HUNG.as_secs();
const SPARED: u64 = SPARED_FOR.as_secs() - BEFORE;

/// Look every interval at a UI thread silent since Explorer was `began`
/// seconds old, until Explorer is `to` seconds old. Returns the steps with
/// Explorer's age at each.
fn silent_since_explorer_was(judge: &mut HangJudge, began: u64, to: u64) -> Vec<(u64, HangStep)> {
    (0..=to)
        .map(|age| {
            let looks = ThreadLooks { ui: Some(age >= began + BEFORE), explorer_age: Some(seconds(age)), ..IDLE };
            (age, judge.look(seconds(age), looks))
        })
        .filter(|(_, step)| *step != HangStep::Nothing)
        .collect()
}

const SPARED_FOR_EXPLORER: HangStep = HangStep::Spared(HungThread::Ui, Spared::ExplorerStarting);

#[test]
fn a_silence_that_began_as_explorer_started_is_spared_past_explorers_thirty_seconds() {
    // Silent from 25 s of Explorer's age, first read hung at 30 s.
    let spared = (25 + BEFORE + H, SPARED_FOR_EXPLORER);
    let mut judge = HangJudge::new(true);
    assert_eq!(silent_since_explorer_was(&mut judge, 25, 60), [spared], "Explorer grew older, nothing else changed");
    let mut stuck = HangJudge::new(true);
    let asked = (25 + SPARED_FOR.as_secs(), HangStep::Ask(HungThread::Ui));
    assert_eq!(silent_since_explorer_was(&mut stuck, 25, 120), [spared, asked], "one truly stuck is asked about");
    let bound = EXPLORER_STARTING.as_secs();
    let mut later = HangJudge::new(true);
    let asked = (bound + BEFORE + H, HangStep::Ask(HungThread::Ui));
    assert_eq!(silent_since_explorer_was(&mut later, bound, 120), [asked], "begun once Explorer was up: the usual time");
}

#[test]
fn a_read_age_is_judged_once_for_the_whole_silence() {
    let mut judge = HangJudge::new(true);
    assert_eq!(judge.look(seconds(0), ThreadLooks { explorer_age: EXPLORER_OLD, ..UI_HUNG }), HangStep::Nothing);
    let steps = looks(&mut judge, 1, H + 5, UI_HUNG_EXPLORER_YOUNG);
    assert_eq!(steps, [(H, HangStep::Ask(HungThread::Ui))], "an Explorer that restarts meanwhile spares nothing");
    assert_eq!(judge.look(seconds(H + 6), IDLE), HangStep::Responds { asked: true });
    let again = H + 7;
    let steps = looks(&mut judge, again, again + H, UI_HUNG_EXPLORER_YOUNG);
    assert_eq!(steps, [(again + H, SPARED_FOR_EXPLORER)], "a new silence is judged anew");
}

#[test]
fn an_age_unread_at_the_first_hung_look_is_read_at_the_next() {
    // Silent from 24 s of Explorer's age, whose window is missing at the
    // first hung look.
    let mut judge = HangJudge::new(true);
    assert_eq!(judge.look(seconds(0), UI_HUNG), HangStep::Nothing);
    let steps: Vec<_> = (1..=30)
        .map(|at| (at, judge.look(seconds(at), ThreadLooks { explorer_age: Some(seconds(24 + BEFORE + at)), ..UI_HUNG })))
        .filter(|(_, step)| *step != HangStep::Nothing)
        .collect();
    assert_eq!(steps, [(H, SPARED_FOR_EXPLORER)], "counted back to when the silence began, then judged once");
    let mut never = HangJudge::new(true);
    assert_eq!(looks(&mut never, 0, H, UI_HUNG), [(H, HangStep::Ask(HungThread::Ui))], "never read: not spared");
}

#[test]
fn a_young_explorer_spares_only_the_ui_thread() {
    let mut tray = HangJudge::new(true);
    let both = ThreadLooks { tray: Some(true), ..UI_HUNG_EXPLORER_YOUNG };
    assert_eq!(tray.look(seconds(0), both), HangStep::Nothing);
    assert_eq!(tray.look(seconds(H), both), HangStep::Ask(HungThread::Tray), "the tray thread is asked about");
}

/// Look every interval from 0 to `to` at threads that read as `hung`, the
/// mark put `age` seconds before the first look and taken off at `off`.
fn marked_looks(judge: &mut HangJudge, hung: ThreadLooks, age: u64, off: u64, to: u64) -> Vec<(u64, HangStep)> {
    (0..=to)
        .map(|at| {
            let work_age = (at < off).then(|| seconds(age + at));
            (at, judge.look(seconds(at), ThreadLooks { work_age, ..hung }))
        })
        .filter(|(_, step)| *step != HangStep::Nothing)
        .collect()
}

#[test]
fn a_hexway_marked_as_its_silence_began_is_asked_about_after_sixty_seconds_of_it() {
    for (hung, thread) in [(UI_HUNG, HungThread::Ui), (TRAY_HUNG, HungThread::Tray)] {
        let mut judge = HangJudge::new(true);
        let steps = marked_looks(&mut judge, hung, BEFORE, u64::MAX, 120);
        assert_eq!(steps, [(H, HangStep::Spared(thread, Spared::AtWork)), (SPARED, HangStep::Ask(thread))]);
    }
}

#[test]
fn a_mark_taken_off_still_spares_the_silence_it_covered_and_no_later_one() {
    // A take silent for 20 s drops its mark, its thread not back yet.
    let spared = (H, HangStep::Spared(HungThread::Ui, Spared::AtWork));
    let mut judge = HangJudge::new(true);
    assert_eq!(marked_looks(&mut judge, UI_HUNG, BEFORE, 15, 40), [spared], "not asked about at once");
    assert_eq!(judge.look(seconds(41), IDLE), HangStep::Nothing, "it responds: nothing was asked");
    assert_eq!(looks(&mut judge, 42, 42 + H, UI_HUNG), [(42 + H, HangStep::Ask(HungThread::Ui))], "a new silence");
    let mut stuck = HangJudge::new(true);
    let asked = (SPARED, HangStep::Ask(HungThread::Ui));
    assert_eq!(marked_looks(&mut stuck, UI_HUNG, BEFORE, 15, 120), [spared, asked], "within the same cap");
}

#[test]
fn a_mark_as_old_as_its_cap_spares_nothing_standing_or_taken_off() {
    let cap = SPARED_FOR.as_secs();
    let mut stale = HangJudge::new(true);
    assert_eq!(marked_looks(&mut stale, UI_HUNG, cap, u64::MAX, H), [(H, HangStep::Ask(HungThread::Ui))]);
    // 50 s old at the first hung look: it goes stale 10 s on.
    for off in [5, u64::MAX] {
        let mut judge = HangJudge::new(true);
        let steps = marked_looks(&mut judge, UI_HUNG, cap - 10, off, 30);
        assert_eq!(steps, [(H, HangStep::Spared(HungThread::Ui, Spared::AtWork)), (10, HangStep::Ask(HungThread::Ui))]);
    }
}

#[test]
fn a_mark_holds_no_question_back_once_the_silence_is_past_the_cap() {
    let mut judge = HangJudge::new(true);
    looks(&mut judge, 0, H, TRAY_HUNG);
    judge.answer(seconds(H), Choice::Wait);
    let again = H + ASK_AGAIN_AFTER.as_secs();
    let marked = ThreadLooks { work_age: Some(Duration::ZERO), ..TRAY_HUNG };
    assert_eq!(looks(&mut judge, H + 1, again, marked), [(again, HangStep::Ask(HungThread::Tray))], "silent past the cap");
}
