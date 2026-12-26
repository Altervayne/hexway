//! Pastes from the pick to their end, over `paste_harness`.

use super::copy_writer::{NotReady, Unsealed};
use super::paste::{NotWritten, PasteEnd, PasteReport};
use super::paste_harness::{FakeDesk, Host, OTHER, PICKED, TARGET, WRITTEN, Writing, copied};
use super::test_captures::{LIMITS, NOW, at, wide};
use crate::app::quit_bound::StopBudget;
use crate::hexboard::NotPasted;
use crate::platform::{ClipboardFormat, Foreground, PasteRefused, WatchRefused, WriteFailure};
use std::rc::Rc;
use std::time::Instant;

#[test]
fn an_item_is_written_then_pasted_once_its_window_is_back_and_moves_to_the_front() {
    let mut host = Host::new("paste_whole");
    host.pick_to_order(false);
    assert_eq!(*host.desk.handed_back.borrow(), [TARGET], "the focus goes back at once");
    {
        let orders = host.thread.orders.borrow();
        assert_eq!((orders[0].item, orders[0].formats.len()), (host.ids[1], 1));
        assert_eq!(orders[0].formats[0].bytes, wide("one"));
        assert_eq!(orders[0].since, PICKED);
    }
    host.desk.front.set(Foreground::Window(TARGET));
    assert!(host.step(10).is_none() && host.pressed() == 0, "never before the write");
    host.write_ends(Ok(WRITTEN));
    host.desk.front.set(Foreground::Hexway);
    assert!(host.step(20).is_none() && host.pressed() == 0, "never before the window is back");
    host.desk.front.set(Foreground::Window(TARGET));
    assert!(matches!(host.step(30), Some(PasteReport { end: PasteEnd::Pasted, skipped: 0, .. })));
    assert_eq!(*host.desk.pressed.borrow(), [TARGET]);
    assert!(host.step(40).is_none() && host.pressed() == 1, "once");
    host.answered();
    assert_eq!(host.listed(), [host.ids[1], host.ids[0]]);
}

#[test]
fn every_doubt_presses_nothing_and_says_why() {
    type Doubt = fn(&FakeDesk);
    let doubts: [(Doubt, u64, NotPasted); 7] = [
        (|desk| desk.front.set(Foreground::Window(OTHER)), 10, NotPasted::AnotherWindow),
        (|desk| desk.alive.set(false), 10, NotPasted::TargetGone),
        (|desk| desk.sequence.set(WRITTEN + 1), 10, NotPasted::ClipboardChanged),
        (|_| {}, 400, NotPasted::TooLate),
        (|desk| desk.win_held.set(true), 400, NotPasted::WinKeyHeld),
        (|desk| desk.front.set(Foreground::Hexway), 400, NotPasted::TooLate),
        (|desk| desk.front.set(Foreground::Nothing), 400, NotPasted::TooLate),
    ];
    let mut host = Host::new("paste_doubts");
    for (doubt, after, reason) in doubts {
        host.desk.alive.set(true);
        host.desk.win_held.set(false);
        host.desk.front.set(Foreground::Window(TARGET));
        host.pick_to_order(false);
        host.write_ends(Ok(WRITTEN));
        host.answered();
        doubt(&host.desk);
        assert_eq!(copied(host.step(after)), reason);
        assert_eq!(host.pressed(), 0, "{reason:?}");
    }
    host.desk.front.set(Foreground::Window(TARGET));
    host.pick_to_order(true);
    host.write_ends(Ok(WRITTEN));
    assert_eq!((copied(host.step(10)), host.pressed()), (NotPasted::Elevated, 0));
}

#[test]
fn a_window_that_came_in_front_meanwhile_ends_the_paste_though_the_target_is_back() {
    let mut host = Host::new("paste_strayed");
    host.pick_to_order(false);
    host.desk.front.set(Foreground::Window(OTHER));
    assert!(host.step(10).is_none(), "still written");
    host.desk.front.set(Foreground::Window(TARGET));
    host.write_ends(Ok(WRITTEN));
    assert_eq!((copied(host.step(20)), host.pressed()), (NotPasted::AnotherWindow, 0));
}

#[test]
fn keys_windows_refuses_end_the_paste_and_a_win_key_just_pressed_is_waited_for() {
    let mut host = Host::new("paste_refused");
    host.desk.front.set(Foreground::Window(TARGET));
    for (refused, reason) in [
        (PasteRefused::NotInFront, NotPasted::AnotherWindow),
        (PasteRefused::NotResponding, NotPasted::NotResponding),
        (PasteRefused::KeysRefused(5), NotPasted::KeysRefused),
    ] {
        host.pick_to_order(false);
        host.write_ends(Ok(WRITTEN));
        host.answered();
        host.desk.answer.set(Err(PasteRefused::WinKeyHeld));
        assert!(host.step(10).is_none());
        host.desk.answer.set(Err(refused));
        assert_eq!(copied(host.step(20)), reason);
    }
}

#[test]
fn with_no_window_remembered_the_item_is_only_copied() {
    let mut host = Host::new("paste_no_target");
    host.desk.front.set(Foreground::Window(TARGET));
    host.pick(host.ids[0], false);
    host.order();
    host.write_ends(Ok(WRITTEN));
    assert_eq!((copied(host.step(10)), host.pressed()), (NotPasted::NoTarget, 0));
    assert!(host.desk.handed_back.borrow().is_empty());
}

#[test]
fn a_write_that_failed_or_never_answered_pastes_nothing_and_notes_no_use() {
    let mut host = Host::new("paste_write_failed");
    host.desk.front.set(Foreground::Window(TARGET));
    host.pick_to_order(false);
    host.write_ends(Err(WriteFailure::Emptied(8)));
    let report = host.step(10).expect("ended");
    assert!(matches!(report.end, PasteEnd::NotWritten(NotWritten::Failed(WriteFailure::Emptied(8)))));
    host.pick_to_order(false);
    assert!(host.step(4999).is_none());
    assert!(matches!(host.step(5000).expect("ended").end, PasteEnd::NotWritten(NotWritten::Unanswered)));
    assert_eq!((host.pressed(), host.listed()), (0, host.ids.clone()));
}

#[test]
fn an_item_no_longer_listed_is_refused_and_nothing_is_ordered() {
    let mut host = Host::new("paste_unlisted");
    host.target(false);
    host.pick(99, false);
    host.order();
    assert!(host.thread.orders.borrow().is_empty());
    let report = host.step(10).expect("ended");
    assert!(matches!(report.end, PasteEnd::NotWritten(NotWritten::NotReady(NotReady::NotListed))));
}

#[test]
fn a_newer_pick_takes_over_and_the_older_one_s_answers_press_nothing() {
    let mut host = Host::new("paste_newer");
    host.desk.front.set(Foreground::Window(TARGET));
    host.pick_to_order(false);
    host.target(false);
    host.pick(host.ids[0], false);
    // The older write ended meanwhile, and its content came again.
    host.write_ends(Ok(WRITTEN));
    host.side.take_unsealed(1, Ok(Unsealed { formats: Vec::new(), skipped: 3, files: 1 }));
    host.side.order_write(|| panic!("nothing is ready"));
    assert!(host.step(10).is_none() && host.pressed() == 0);
    host.order();
    host.write_ends(Ok(WRITTEN));
    assert!(matches!(host.step(20), Some(PasteReport { end: PasteEnd::Pasted, skipped: 0, .. })));
    assert_eq!(host.thread.orders.borrow().last().map(|order| order.item), Some(host.ids[0]));
}

#[test]
fn with_recording_paused_a_writer_runs_for_the_paste_alone() {
    let mut host = Host::new("paste_paused");
    host.side.release();
    host.thread.let_go.set(false);
    host.desk.front.set(Foreground::Window(TARGET));
    host.target(false);
    host.pick(host.ids[1], true);
    host.answered();
    let thread = Rc::clone(&host.thread);
    host.side.order_write(|| Ok(Box::new(Writing(thread))));
    assert_eq!(host.thread.orders.borrow()[0].formats[0].format, ClipboardFormat::Text);
    host.write_ends(Ok(WRITTEN));
    assert!(!host.thread.let_go.get());
    assert!(matches!(host.step(10), Some(PasteReport { end: PasteEnd::Pasted, .. })));
    assert!(host.thread.let_go.get() && host.side.writer.is_none());

    host.pick(host.ids[1], false);
    host.answered();
    while host.side.paste.is_some() {
        host.side.order_write(|| Err(WatchRefused::ThreadFailed));
        match host.step(10) {
            Some(report) => assert!(matches!(report.end, PasteEnd::NotWritten(NotWritten::NoWriter(_)))),
            // The answer to the use noted came first.
            None => host.answered(),
        }
    }
}

#[test]
fn an_item_another_copy_or_a_late_write_replaced_is_never_pasted() {
    let mut host = Host::new("paste_replaced");
    host.desk.front.set(Foreground::Window(TARGET));
    // Something else was copied before the answer.
    host.pick_to_order(false);
    host.write_ends(Ok(0));
    host.answered();
    assert_eq!((copied(host.step(10)), host.pressed()), (NotPasted::ClipboardChanged, 0));
    // Another item of the history was written since, by another thread.
    host.pick_to_order(false);
    host.write_ends(Ok(WRITTEN));
    host.desk.sequence.set(WRITTEN + 5);
    assert_eq!((copied(host.step(10)), host.pressed()), (NotPasted::ClipboardChanged, 0));
}

#[test]
fn a_pause_while_an_item_is_written_lets_its_answer_arrive() {
    let mut host = Host::new("paste_pause_midway");
    host.desk.front.set(Foreground::Window(TARGET));
    host.pick_to_order(false);
    host.side.release();
    assert!(host.side.watch.is_none() && !host.thread.let_go.get());
    assert!(host.thread.paused.get(), "it records nothing more");
    host.write_ends(Ok(WRITTEN));
    assert!(matches!(host.step(10), Some(PasteReport { end: PasteEnd::Pasted, .. })));
    assert!(host.thread.let_go.get() && host.side.writer.is_none());
    host.answered();
    assert_eq!(host.listed(), [host.ids[1], host.ids[0]]);
}

#[test]
fn a_quit_in_the_middle_drops_the_paste_at_every_stage_and_begins_no_other() {
    for stage in 0..3 {
        let mut host = Host::new(&format!("paste_quit_{stage}"));
        host.desk.front.set(Foreground::Window(TARGET));
        host.target(false);
        host.pick(host.ids[1], false);
        if stage > 0 {
            host.order();
        }
        if stage > 1 {
            host.write_ends(Ok(WRITTEN));
        }
        host.side.end_for_quit(LIMITS, at(NOW));
        if stage == 1 {
            host.write_ends(Ok(WRITTEN));
        }
        host.side.order_write(|| panic!("nothing is written"));
        assert!(host.step(10).is_none() && host.pressed() == 0, "stage {stage}");
        assert!(host.side.begin_paste(host.ids[1], false, &host.desk, Instant::now()).is_err());
        host.side.finish_store(&mut StopBudget::starting(Instant::now(), None));
    }
}

