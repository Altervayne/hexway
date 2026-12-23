//! A recording's run with stand-in hands: the chrome's health given as a
//! draw would report it, and a recorder that notes what it was asked and
//! plays a script of outcomes, or the real recording thread on the
//! stand-in recording host. The start waits for the chrome, a chrome lost
//! while recording stops and keeps the file, the deadlines let go, a last
//! outcome before the first frame ends the run, and Discard and Stop reach
//! the recorder's own controls.

// -- Std Imports --
use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::atomic::Ordering;
use std::sync::mpsc::channel;
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::flow::WorkerRecorder;
use super::record_run_harness::{FakeHost, request, stage};
use super::run::{ChromeHealth, END_DEADLINE, Finishing, Recorder, RecordingRun, RunNews, START_DEADLINE, ending_of};
use super::worker::RecordingWorker;
use super::{RecordedFile, RecordingCause, RecordingOutcome, RecordingRequest, StopReason};
use crate::app::request_worker::STOP_DEADLINE;
use crate::config::scratch::ScratchDirectory;
use crate::platform::ScreenRectangle;
use crate::screen_tools::{DISCARD_ARM, FlowEvent, RecordFlow, RecordStage, Track, Tracks};
use crate::ui::{RecordEnd, SavedAfter};

/// Long enough that only a hang reaches it.
const HANG: Duration = Duration::from_secs(60);

pub(super) const SCREEN: ScreenRectangle = ScreenRectangle { left: 0, top: 0, right: 1920, bottom: 1080 };

/// A recorder that notes what it was asked and answers from a script.
#[derive(Default)]
pub(super) struct FakeRecorder {
    refuses: bool,
    pub(super) starts: u32,
    pub(super) stops: u32,
    pub(super) discards: u32,
    /// Each source's mutes, in order.
    mutes: Vec<(Track, bool)>,
    pub(super) script: VecDeque<RecordingOutcome>,
    done: bool,
}

impl Recorder for FakeRecorder {
    fn start(&mut self, _request: RecordingRequest) -> bool {
        self.starts += 1;
        !self.refuses
    }

    fn stop(&mut self) {
        self.stops += 1;
    }

    fn discard(&mut self) {
        self.discards += 1;
    }

    fn pause(&mut self, _paused: bool) {}

    fn mute(&mut self, track: Track, muted: bool) {
        self.mutes.push((track, muted));
    }

    fn bytes(&self) -> u64 {
        0
    }

    fn answered(&mut self) -> Vec<RecordingOutcome> {
        self.script.drain(..).collect()
    }

    fn finished(&mut self) -> bool {
        self.done
    }
}

pub(super) fn file() -> RecordedFile {
    let path = PathBuf::from(r"C:\V\Screen Recording.mp4");
    RecordedFile { path, length: Duration::from_secs(42), bytes: Some(5), sound_lost: Tracks::default(), sound: Tracks::default() }
}

/// A run with no countdown on `recorder`, past its start at `now`, its
/// chrome `health` then.
fn started<Hands: Recorder>(recorder: Hands, health: ChromeHealth, now: Instant) -> (RecordingRun<Hands>, RunNews) {
    let mut run = RecordingRun::new(RecordFlow::new(0, Tracks::default(), now), request(&PathBuf::from("unused")), recorder, SCREEN);
    let asked = run.on(FlowEvent::Tick(now), now);
    assert!(asked.draw && asked.start, "the chrome is drawn, its face gone, before the start");
    let news = run.start(health, now);
    (run, news)
}

/// A run recording since `now`.
pub(super) fn recording(now: Instant) -> RecordingRun<FakeRecorder> {
    let (mut run, news) = started(FakeRecorder::default(), ChromeHealth::Shown, now);
    assert_eq!(news, RunNews::default());
    run.recorder.script.push_back(RecordingOutcome::Started { software: false, sound: false });
    assert!(run.drain(now).draw);
    assert_eq!(run.flow.stage(), RecordStage::Recording);
    run
}

#[test]
fn a_chrome_not_on_screen_refuses_the_start_and_the_recorder_never_starts() {
    let now = Instant::now();
    let (run, news) = started(FakeRecorder::default(), ChromeHealth::Lost, now);
    assert!(news.over && news.hide);
    assert_eq!(news.say, Some((RecordEnd::NoChrome, None)));
    assert_eq!(run.recorder.starts, 0);
    let mut counting = RecordingRun::new(RecordFlow::new(3, Tracks::default(), now), request(&PathBuf::from("unused")), FakeRecorder::default(), SCREEN);
    let lost = counting.checked(ChromeHealth::Lost, now);
    assert_eq!((lost.over, lost.say), (true, Some((RecordEnd::NoChrome, None))), "lost during the countdown: no start");
    assert_eq!(counting.recorder.starts, 0);
}

#[test]
fn a_recorder_that_cannot_start_ends_the_run_and_says_so() {
    let refusing = FakeRecorder { refuses: true, ..FakeRecorder::default() };
    let (_, news) = started(refusing, ChromeHealth::Shown, Instant::now());
    assert_eq!((news.over, news.say), (true, Some((RecordEnd::NotStarted, None))));
}

#[test]
fn a_chrome_lost_while_recording_stops_the_recording_and_keeps_its_file() {
    let now = Instant::now();
    let mut run = recording(now);
    assert_eq!(run.checked(ChromeHealth::Shown, now), RunNews::default());
    let lost = run.checked(ChromeHealth::Lost, now);
    assert!(lost.hide && !lost.over, "the chrome goes, the file finishes");
    assert_eq!((run.recorder.stops, run.recorder.discards), (1, 0), "stopped, never discarded");
    run.recorder.script.push_back(RecordingOutcome::Finished(file()));
    let ended = run.drain(now);
    let saved = RecordEnd::Saved { length: Duration::from_secs(42), bytes: Some(5), after: SavedAfter::ChromeLost, sound_lost: Tracks::default(), sound: Tracks::default() };
    assert_eq!((ended.over, ended.say), (true, Some((saved, Some(file().path)))));
}

#[test]
fn a_last_outcome_before_the_first_frame_ends_the_run_and_its_chrome_goes() {
    let (mut run, _) = started(FakeRecorder::default(), ChromeHealth::Shown, Instant::now());
    run.recorder.script.push_back(RecordingOutcome::Failed { cause: RecordingCause::NoFolder, kept: None });
    let news = run.drain(Instant::now());
    assert!(news.over && news.hide, "{news:?}");
    assert_eq!(news.say, Some((RecordEnd::NoFolder, None)));
}

#[test]
fn a_recorder_with_no_first_frame_in_time_is_stopped_and_let_go_quietly() {
    let now = Instant::now();
    let (mut run, _) = started(FakeRecorder::default(), ChromeHealth::Shown, now);
    assert_eq!(run.next_wake(now), Some(START_DEADLINE), "it wakes at the deadline");
    assert!(!run.tick(now + START_DEADLINE - Duration::from_millis(1)).over);
    let late = run.tick(now + START_DEADLINE);
    assert_eq!((late.over, late.hide, late.let_go), (true, true, Some(true)));
    assert_eq!(late.say, Some((RecordEnd::NotStarted, None)));
    assert_eq!(run.recorder.stops, 1);
}

#[test]
fn a_file_that_does_not_finish_in_time_is_said_to_be_saving_and_let_go() {
    let now = Instant::now();
    let mut run = recording(now);
    assert!(run.on(FlowEvent::Hotkey, now).hide, "the hotkey stops it");
    assert!(run.ending());
    assert_eq!(run.next_wake(now), Some(END_DEADLINE));
    assert!(!run.tick(now + END_DEADLINE - Duration::from_millis(1)).over);
    let late = run.tick(now + END_DEADLINE);
    assert_eq!((late.over, late.let_go, late.say), (true, Some(false), Some((RecordEnd::StillSaving, None))));
}

#[test]
fn a_recorder_let_go_says_its_last_outcome_when_it_comes_quiet_ones_only_with_a_file() {
    let mut quiet = Finishing { recorder: FakeRecorder::default(), screen: SCREEN, quiet: true, said: false };
    quiet.recorder.script.push_back(RecordingOutcome::Failed { cause: RecordingCause::NoFrames, kept: None });
    assert_eq!(quiet.drain(), None, "the start was already said to have failed");
    assert!(quiet.said);
    let mut loud = Finishing { recorder: FakeRecorder::default(), screen: SCREEN, quiet: false, said: false };
    assert_eq!(loud.drain(), None);
    loud.recorder.script.push_back(RecordingOutcome::Discarded);
    assert_eq!(loud.drain(), Some((RecordEnd::Discarded, None)));
}

#[test]
fn each_last_outcome_says_what_became_of_the_recording_and_keeps_its_file() {
    let (end, path) = ending_of(RecordingOutcome::Finished(file()));
    assert_eq!(end, RecordEnd::Saved { length: Duration::from_secs(42), bytes: Some(5), after: SavedAfter::Asked, sound_lost: Tracks::default(), sound: Tracks::default() });
    assert_eq!(path, Some(file().path));
    let gone = RecordingOutcome::Stopped { reason: StopReason::ScreenGone, file: file() };
    assert!(matches!(ending_of(gone).0, RecordEnd::Saved { after: SavedAfter::ScreensChanged, .. }));
    assert_eq!(ending_of(RecordingOutcome::Discarded), (RecordEnd::Discarded, None));
    let partial = PathBuf::from(r"C:\V\Screen Recording.hexsnap-recording");
    let named = Some("Screen Recording.hexsnap-recording".to_owned());
    let kept = RecordingOutcome::Failed { cause: RecordingCause::Rename(5), kept: Some(partial.clone()) };
    assert_eq!(ending_of(kept), (RecordEnd::NotSaved { kept: named.clone() }, Some(partial.clone())));
    let held = RecordingOutcome::Failed { cause: RecordingCause::NotRemoved(5), kept: Some(partial.clone()) };
    assert_eq!(ending_of(held), (RecordEnd::NotDiscarded { kept: named }, Some(partial)), "never said discarded");
    let nothing = RecordingOutcome::Failed { cause: RecordingCause::NoFrames, kept: None };
    assert_eq!(ending_of(nothing), (RecordEnd::Nothing, None));
}

/// The real recorder on an endless stand-in host in `scratch`, with each
/// wake of the UI thread sent on the channel returned.
fn worker_recorder(scratch: &ScratchDirectory) -> (WorkerRecorder, std::sync::mpsc::Receiver<()>) {
    let (signal, signals) = channel::<()>();
    let folder = scratch.path.clone();
    let spawn = move |request| {
        let (signal, folder) = (signal.clone(), folder.clone());
        let notify = move || {
            let _ = signal.send(());
        };
        RecordingWorker::spawn_with(request, notify, move |stop| {
            let mut set = stage(&folder, &[]);
            (set.endless, set.stop) = (true, Some(stop));
            Ok(FakeHost::new(set))
        })
    };
    (WorkerRecorder::with(Box::new(spawn)), signals)
}

#[test]
fn discard_reaches_the_recorder_s_discard_and_stop_never_does() {
    for discard in [true, false] {
        let scratch = ScratchDirectory::new(if discard { "run_discard_controls" } else { "run_stop_controls" });
        let (recorder, signals) = worker_recorder(&scratch);
        let now = Instant::now();
        let (mut run, news) = started(recorder, ChromeHealth::Shown, now);
        assert_eq!(news, RunNews::default());
        signals.recv_timeout(HANG).expect("the first frame");
        assert!(run.drain(now).draw);
        let worker = run.recorder.worker.as_ref().expect("a thread");
        assert!(!worker.controls().stop.load(Ordering::SeqCst));
        if discard {
            run.on(FlowEvent::DiscardAsked(now), now);
            assert!(run.on(FlowEvent::DiscardConfirmed { at: now + DISCARD_ARM, repeat: false }, now).hide);
        } else {
            assert!(run.on(FlowEvent::Stop, now).hide);
        }
        let controls = run.recorder.worker.as_ref().expect("a thread").controls();
        assert_eq!(controls.discard.load(Ordering::SeqCst), discard, "discard {discard}");
        assert!(controls.stop.load(Ordering::SeqCst));
        signals.recv_timeout(HANG).expect("the last outcome");
        let ended = run.drain(now);
        assert!(ended.over);
        assert_eq!(matches!(ended.say, Some((RecordEnd::Discarded, None))), discard, "{:?}", ended.say);
        assert!(run.recorder.finished(), "its thread is done when its last outcome is taken");
        assert!(run.recorder.worker.as_ref().is_some_and(RecordingWorker::let_go), "nothing is left for a drop to wait for");
    }
}

#[test]
fn a_busy_thread_is_never_waited_for() {
    let scratch = ScratchDirectory::new("run_busy_thread");
    let (mut recorder, signals) = worker_recorder(&scratch);
    assert!(recorder.start(request(&scratch.path)));
    signals.recv_timeout(HANG).expect("the first frame");
    let asked = Instant::now();
    assert!(!recorder.finished(), "still recording");
    // A look that waited for the thread would take the stop deadline at least.
    assert!(asked.elapsed() < STOP_DEADLINE, "the look does not wait");
    recorder.stop();
    signals.recv_timeout(HANG).expect("the last outcome");
    assert!(recorder.finished());
}

#[test]
fn each_source_s_mute_reaches_the_recorder_and_a_track_not_recorded_has_none() {
    let now = Instant::now();
    let both = Tracks { microphone: true, system_sound: true };
    let (system, microphone) = (Track::SystemSound, Track::Microphone);
    for (tracks, sound) in [(both, true), (Tracks { microphone: false, ..both }, true), (both, false)] {
        let flow = RecordFlow::new(0, tracks, now);
        let mut run = RecordingRun::new(flow, request(&PathBuf::from("unused")), FakeRecorder::default(), SCREEN);
        run.on(FlowEvent::Tick(now), now);
        run.start(ChromeHealth::Shown, now);
        run.recorder.script.push_back(RecordingOutcome::Started { software: false, sound });
        run.drain(now);
        let kept = if sound { tracks } else { Tracks::default() };
        assert_eq!(run.flow.tracks(), kept, "a refused sound stream takes both mutes away");
        for track in [system, microphone, system, microphone] {
            run.on(FlowEvent::Mute(track), now);
        }
        let heard: Vec<(Track, bool)> = [(system, true), (microphone, true), (system, false), (microphone, false)]
            .into_iter()
            .filter(|(track, _)| kept.has(*track))
            .collect();
        assert_eq!(run.recorder.mutes, heard, "{tracks:?}, stream {sound}: each source muted on its own");
    }
}

#[test]
fn a_file_saved_without_a_source_says_which_on_the_chip() {
    for lost in [Tracks { microphone: false, system_sound: true }, Tracks { microphone: true, system_sound: false }] {
        let silent = RecordedFile { sound_lost: lost, ..file() };
        let (end, _) = ending_of(RecordingOutcome::Finished(silent));
        assert!(matches!(end, RecordEnd::Saved { sound_lost, .. } if sound_lost == lost), "{end:?}");
    }
}
