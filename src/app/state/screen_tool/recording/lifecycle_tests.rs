//! Every way a recording stops from outside it, at the run with a stand-in
//! recorder, each keeping the file: the lock or a user switch and a sleep
//! (the person did not ask, the chip says the video is saved, and waits for
//! the person to be back), the recorded screen unplugged or rescaled (its
//! own line), a quit and Setup's quit (the recorder stops, the loop waits
//! for the file), and the session's end (the stop raised and the file waited
//! for, bounded) on the real recording thread over the stand-in host. A
//! countdown under way is cancelled instead, recording nothing.

// -- Std Imports --
use std::path::PathBuf;
use std::sync::atomic::Ordering;
use std::sync::mpsc::channel;
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::lifecycle::{LifeEvent, Lifecycle, life_event};
use super::record_run_harness::{FakeHost, request, stage};
use super::run::RecordingRun;
use super::run_tests::{FakeRecorder, SCREEN, file, recording};
use super::session_stop::SESSION_END_WAIT;
use super::worker::RecordingWorker;
use super::{RecordingOutcome, StopReason};
use crate::config::scratch::ScratchDirectory;
use crate::platform::SystemEvent;
use crate::screen_tools::{FlowEvent, RecordFlow, RecordStage, Tracks};
use crate::ui::{RecordEnd, SavedAfter};

/// What the chip says once the recorder of `run`, stopped from outside,
/// reports `outcome`.
fn said_after(run: &mut RecordingRun<FakeRecorder>, outcome: RecordingOutcome) -> Option<(RecordEnd, Option<PathBuf>)> {
    run.recorder.script.push_back(outcome);
    let ended = run.drain(Instant::now());
    assert!(ended.over && ended.hide, "{ended:?}");
    ended.say
}

#[test]
fn a_lock_a_switch_or_a_sleep_stops_the_recording_keeps_its_file_and_says_it_is_saved() {
    for paused in [false, true] {
        let now = Instant::now();
        let mut run = recording(now);
        if paused {
            run.on(FlowEvent::PauseOrResume(now), now);
        }
        let stopped = run.stop_for(SavedAfter::Asked, now);
        assert!(stopped.hide && !stopped.over, "the chrome goes, the file finishes");
        assert_eq!((run.recorder.stops, run.recorder.discards), (1, 0), "stopped, never discarded");
        assert_eq!(run.stop_for(SavedAfter::Asked, now), Default::default(), "a second stop asks nothing");
        let saved = RecordEnd::Saved { length: Duration::from_secs(42), bytes: Some(5), after: SavedAfter::Asked };
        assert_eq!(said_after(&mut run, RecordingOutcome::Finished(file())), Some((saved, Some(file().path))), "paused {paused}");
    }
}

#[test]
fn the_recorded_screen_unplugged_or_rescaled_stops_the_recording_with_its_own_line() {
    let now = Instant::now();
    let mut run = recording(now);
    assert!(run.stop_for(SavedAfter::ScreensChanged, now).hide);
    assert_eq!(run.recorder.stops, 1);
    let said = said_after(&mut run, RecordingOutcome::Finished(file()));
    assert!(matches!(said, Some((RecordEnd::Saved { after: SavedAfter::ScreensChanged, .. }, Some(_)))), "{said:?}");
    let mut gone = recording(now);
    gone.stop_for(SavedAfter::ScreensChanged, now);
    let stopped = RecordingOutcome::Stopped { reason: StopReason::ScreenGone, file: file() };
    let said = said_after(&mut gone, stopped);
    assert!(matches!(said, Some((RecordEnd::Saved { after: SavedAfter::ScreensChanged, .. }, _))), "the recorder's own stop says the same");
}

#[test]
fn a_countdown_is_cancelled_instead_and_only_a_change_of_screens_says_so() {
    let now = Instant::now();
    for (reason, said) in [(SavedAfter::Asked, None), (SavedAfter::ScreensChanged, Some((RecordEnd::CancelledScreens, None)))] {
        let mut run = RecordingRun::new(RecordFlow::new(3, Tracks::default(), now), request(&PathBuf::from("unused")), FakeRecorder::default(), SCREEN);
        let news = run.stop_for(reason, now);
        assert_eq!((news.over, news.say), (true, said), "{reason:?}");
        assert_eq!(run.recorder.stops, 0, "nothing was recording");
        assert_eq!(run.flow.stage(), RecordStage::Ending);
    }
}

/// A saved end, `seconds` long.
fn end(seconds: u64) -> (RecordEnd, Option<PathBuf>, crate::platform::ScreenRectangle) {
    (RecordEnd::Saved { length: Duration::from_secs(seconds), bytes: None, after: SavedAfter::Asked }, None, SCREEN)
}

#[test]
fn a_file_that_finishes_while_the_person_is_away_is_said_once_they_are_back() {
    let mut life = Lifecycle::default();
    assert_eq!(life.said_now(end(1)), Some(end(1)), "said at once while the person is here");
    life.follow(LifeEvent::Locked, None);
    assert_eq!(life.said_now(end(2)), None, "never on the lock screen");
    assert_eq!(life.said_now(end(3)), None);
    assert_eq!(life.back(), None, "still locked");
    life.follow(LifeEvent::Unlocked, Some(false));
    assert_eq!(life.back(), Some(end(3)), "the last end, once");
    assert_eq!(life.back(), None);
    life.follow(LifeEvent::Asleep, None);
    life.follow(LifeEvent::Locked, None);
    assert_eq!(life.said_now(end(4)), None);
    life.follow(LifeEvent::Awake, Some(true));
    assert_eq!(life.back(), None, "awake, the session still locked");
    life.follow(LifeEvent::Unlocked, None);
    assert_eq!(life.back(), Some(end(4)), "an unlock Windows cannot confirm still counts");
}

#[test]
fn a_sleep_alone_holds_the_chip_and_a_wake_that_finds_the_session_unlocked_releases_it() {
    let mut life = Lifecycle::default();
    life.follow(LifeEvent::Asleep, None);
    assert_eq!(life.said_now(end(5)), None, "a sleep alone holds it");
    life.follow(LifeEvent::Awake, Some(false));
    assert_eq!(life.back(), Some(end(5)));
    life.follow(LifeEvent::Locked, None);
    life.said_now(end(6));
    life.follow(LifeEvent::Awake, Some(false));
    assert_eq!(life.back(), Some(end(6)), "a lock heard before the wake never holds it forever");
    life.follow(LifeEvent::Asleep, None);
    life.said_now(end(7));
    life.follow(LifeEvent::Unlocked, Some(false));
    assert_eq!(life.back(), Some(end(7)), "an unlock is a wake too: a wake heard out of order never sticks");
}

#[test]
fn the_lock_the_unlock_the_sleep_and_the_wake_each_reach_their_handling() {
    assert_eq!(life_event(SystemEvent::SessionLocked), Some(LifeEvent::Locked));
    assert_eq!(life_event(SystemEvent::SessionUnlocked), Some(LifeEvent::Unlocked));
    assert_eq!(life_event(SystemEvent::Suspending), Some(LifeEvent::Asleep));
    assert_eq!(life_event(SystemEvent::Resumed), Some(LifeEvent::Awake));
    assert_eq!(life_event(SystemEvent::DisplayChanged), None);
    let routing = include_str!("../../tick_work.rs");
    assert!(routing.contains("SystemEvent::SessionLocked | SystemEvent::SessionUnlocked | SystemEvent::Suspending => {"));
    assert!(routing.contains("self.on_life_event(event)"), "the lock, the unlock and the sleep go to the recording");
    let wake = routing.find("SystemEvent::Resumed => {").expect("the wake's arm");
    assert!(routing[wake..].lines().take(4).any(|line| line.contains("self.on_life_event(event);")), "the wake goes to it too");
}

#[test]
fn the_session_s_end_raises_the_stop_and_waits_for_the_file_within_its_bound() {
    let scratch = ScratchDirectory::new("recording_session_end");
    let (signal, signals) = channel::<()>();
    let folder = scratch.path.clone();
    let notify = move || {
        let _ = signal.send(());
    };
    let mut worker = RecordingWorker::spawn_with(request(&scratch.path), notify, move |stop| {
        let mut set = stage(&folder, &[]);
        (set.endless, set.stop) = (true, Some(stop));
        Ok(FakeHost::new(set))
    })
    .expect("the worker starts");
    signals.recv_timeout(Duration::from_secs(5)).expect("the first frame");
    let session = worker.session_stop();
    assert!(!session.wait(Duration::from_millis(50)), "it records until asked");
    let asked = Instant::now();
    session.raise();
    assert!(session.wait(SESSION_END_WAIT), "the file finished within the bound");
    assert!(asked.elapsed() < SESSION_END_WAIT);
    assert!(worker.controls().stop.load(Ordering::SeqCst) && !worker.controls().discard.load(Ordering::SeqCst));
    let outcomes = worker.answered();
    assert!(matches!(outcomes.last(), Some(RecordingOutcome::Finished(_))), "kept: {outcomes:?}");
    assert!(worker.try_finish(), "its thread is done");
}
