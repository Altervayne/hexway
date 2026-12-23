//! Every way a recording stops from outside it, at the run with a stand-in
//! recorder, each keeping the file: the lock or a user switch and a sleep
//! (the person did not ask, the chip says the video is saved, and waits for
//! the person to be back), the recorded screen unplugged or rescaled (its
//! own line), a quit and Setup's quit (the recorder stops, the loop waits
//! for the file), and the session's end (the stop raised and the file waited
//! for, bounded) on the real recording thread over the stand-in host. A
//! countdown under way is cancelled instead, recording nothing. The red dot
//! shows while the recorder runs, paused or not, and goes on every end.

// -- Std Imports --
use std::path::PathBuf;
use std::sync::atomic::Ordering;
use std::sync::mpsc::channel;
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::lifecycle::{LifeEvent, Lifecycle, dot_shows, life_event};
use super::record_run_harness::{FakeHost, request, stage};
use super::run::{ChromeHealth, RecordingRun, RunNews, START_DEADLINE};
use super::run_tests::{FakeRecorder, SCREEN, file, recording};
use super::worker::RecordingWorker;
use super::{RecordingCause, RecordingOutcome, StopReason};
use crate::config::scratch::ScratchDirectory;
use crate::platform::SystemEvent;
use crate::screen_tools::{DISCARD_ARM, FlowEvent, RecordFlow, RecordStage, Tracks};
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
        let saved = RecordEnd::Saved { length: Duration::from_secs(42), bytes: Some(5), after: SavedAfter::Asked, sound_lost: Tracks::default(), sound: Tracks::default() };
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

#[test]
fn the_hotkey_again_during_a_countdown_cancels_it_and_never_starts_the_recorder() {
    let now = Instant::now();
    let mut run = RecordingRun::new(RecordFlow::new(3, Tracks::default(), now), request(&PathBuf::from("unused")), FakeRecorder::default(), SCREEN);
    let news = run.on(FlowEvent::Hotkey, now);
    assert!(news.over && news.hide && news.say.is_none(), "{news:?}");
    assert!(!run.tick(now + Duration::from_secs(4)).start, "the countdown's end starts nothing");
    assert_eq!(run.recorder.starts, 0);
}

/// Whether the red dot shows for `run`, taken away once it is `over`.
fn dot_after(run: &RecordingRun<FakeRecorder>, over: bool) -> bool {
    dot_shows((!over).then(|| run.flow.stage()))
}

#[test]
fn the_red_dot_shows_while_the_recorder_runs_and_goes_on_every_end() {
    let now = Instant::now();
    let mut starting = RecordingRun::new(RecordFlow::new(0, Tracks::default(), now), request(&PathBuf::from("unused")), FakeRecorder::default(), SCREEN);
    let counting = RecordingRun::new(RecordFlow::new(3, Tracks::default(), now), request(&PathBuf::from("unused")), FakeRecorder::default(), SCREEN);
    assert!(!dot_after(&counting, false), "a countdown records nothing");
    starting.on(FlowEvent::Tick(now), now);
    starting.start(ChromeHealth::Shown, now);
    assert_eq!(starting.flow.stage(), RecordStage::Starting);
    assert!(dot_after(&starting, false), "the recorder runs before its first frame");
    assert!(!dot_shows(None), "no recording");
    type End = fn(&mut RecordingRun<FakeRecorder>, Instant) -> RunNews;
    let ends: [(&str, End); 8] = [
        ("the hotkey, the Snip item's dot or the bar's", |run, now| run.on(FlowEvent::Hotkey, now)),
        ("the control bar's Stop", |run, now| run.on(FlowEvent::Stop, now)),
        ("Discard", |run, now| {
            run.on(FlowEvent::DiscardAsked(now), now);
            run.on(FlowEvent::DiscardConfirmed { at: now + DISCARD_ARM, repeat: false }, now)
        }),
        ("a lock, a sleep or a quit", |run, now| run.stop_for(SavedAfter::Asked, now)),
        ("a change of screens", |run, now| run.stop_for(SavedAfter::ScreensChanged, now)),
        ("the chrome lost", |run, now| run.checked(ChromeHealth::Lost, now)),
        ("a failure", |run, now| {
            run.recorder.script.push_back(RecordingOutcome::Failed { cause: RecordingCause::NoFrames, kept: None });
            run.drain(now)
        }),
        ("the recorder's own stop", |run, now| {
            run.recorder.script.push_back(RecordingOutcome::Stopped { reason: StopReason::LowSpace, file: file() });
            run.drain(now)
        }),
    ];
    let late = starting.tick(now + START_DEADLINE);
    assert!(!dot_after(&starting, late.over), "no first frame in time");
    for paused in [false, true] {
        for (path, end) in ends {
            let mut run = recording(now);
            if paused {
                run.on(FlowEvent::PauseOrResume(now), now);
                assert_eq!(run.flow.stage(), RecordStage::Paused);
            }
            assert!(dot_after(&run, false), "{path}, paused {paused}: shown while it records");
            let news = end(&mut run, now);
            assert!(!dot_after(&run, news.over), "{path}, paused {paused}: gone at the end");
            let later = run.drain(now);
            assert!(!dot_after(&run, news.over || later.over), "{path}, paused {paused}: never back");
        }
    }
}

/// The body of `function` in `source`, up to its closing brace.
fn body_of<'a>(source: &'a str, function: &str) -> &'a str {
    let start = source.find(function).expect("the function is there");
    let end = source[start..].find("\n    }\n").map_or(source.len(), |end| start + end);
    &source[start..end]
}

#[test]
fn every_bar_takes_the_red_dot_as_it_changes_as_bars_change_and_before_a_new_bar_s_first_frame() {
    let marks = body_of(include_str!("lifecycle.rs"), "fn sync_recording_marks(");
    assert!(marks.contains("self.follow_recording_on_bars();"), "every change of the recording");
    let changed = body_of(include_str!("../../status/panel_window.rs"), "fn after_bars_changed(");
    assert!(changed.contains("self.follow_recording_on_bars();"), "bars built or rebuilt");
    let added = body_of(include_str!("../../bar_build.rs"), "fn add_bar(");
    let set = added.find("bar_instance.show_recording(self.screen_tool.shows_dot());").expect("a new bar takes the dot");
    let drawn = added.find("self.draw_bar_now(").expect("its first frame");
    assert!(set < drawn, "before its first frame");
}

/// A saved end, `seconds` long.
fn end(seconds: u64) -> (RecordEnd, Option<PathBuf>, crate::platform::ScreenRectangle) {
    (RecordEnd::Saved { length: Duration::from_secs(seconds), bytes: None, after: SavedAfter::Asked, sound_lost: Tracks::default(), sound: Tracks::default() }, None, SCREEN)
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
fn the_session_s_end_raises_the_stop_and_waits_for_the_file() {
    // Long enough never to pass in a test: only a hang would reach it. The
    // shared bound itself is tested on `wait_all` with its own clock.
    const HANG_GUARD: Duration = Duration::from_secs(60);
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
    signals.recv_timeout(HANG_GUARD).expect("the first frame");
    let session = worker.session_stop();
    assert!(!session.wait(Duration::ZERO), "it records until asked");
    session.raise();
    assert!(session.stop.is_raised(), "the stop's event wakes the thread");
    assert!(worker.controls().stop.load(Ordering::SeqCst) && !worker.controls().discard.load(Ordering::SeqCst));
    assert!(session.wait(HANG_GUARD), "the file finished");
    worker.finish_by(Instant::now() + HANG_GUARD);
    let outcomes = worker.answered();
    assert!(matches!(outcomes.last(), Some(RecordingOutcome::Finished(_))), "kept: {outcomes:?}");
}
