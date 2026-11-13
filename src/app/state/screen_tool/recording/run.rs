//! A recording's run, apart from its windows: what each event, each draw of
//! its chrome and each report of its recorder asks for, with the recorder
//! behind a trait so a stand-in drives it in tests (`run_tests`). The
//! recorder starts only once the border and the bar are on screen; a chrome
//! that is not refuses the start, and one lost while it records stops it,
//! the file finished and kept. A recorder that brings no first frame within
//! its deadline is stopped and the start said to have failed; one asked to
//! stop that has not finished within its deadline is let go, the chip saying
//! its file is still being saved: it finishes alone and its outcome still
//! lands. The run never waits for the recorder's thread.

// -- Std Imports --
use std::path::PathBuf;
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::{RecordedFile, RecordingCause, RecordingOutcome, RecordingRequest, StopReason};
use crate::platform::ScreenRectangle;
use crate::screen_tools::{FlowEvent, FlowStep, RecordFlow, RecordStage, Track};
use crate::ui::{RecordEnd, SavedAfter};

/// How long a started recorder has to bring its first frame.
pub(super) const START_DEADLINE: Duration = Duration::from_secs(10);
/// How long a recorder asked to stop has to finish before it is let go.
pub(super) const END_DEADLINE: Duration = Duration::from_secs(15);

/// What a run drives: the recording thread, or a stand-in.
pub(in crate::app::state::screen_tool) trait Recorder {
    /// Start recording `request`; false when it cannot.
    fn start(&mut self, request: RecordingRequest) -> bool;
    /// Stop and finish the file.
    fn stop(&mut self);
    /// Stop and remove the file.
    fn discard(&mut self);
    fn pause(&mut self, paused: bool);
    /// Write `track`'s source as silence, or as it plays again.
    fn mute(&mut self, track: Track, muted: bool);
    /// The file's size as last read.
    fn bytes(&self) -> u64;
    /// The outcomes reported since the last look.
    fn answered(&mut self) -> Vec<RecordingOutcome>;
    /// Whether its thread is done, letting it go if so; never waits.
    fn finished(&mut self) -> bool;
}

/// Whether the chrome's border strips and bar are all on screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ChromeHealth {
    Shown,
    Lost,
}

/// What the host does after the run heard something, in this order: draw
/// the chrome and report its health (to `start` when `start`, else to
/// `checked`), hide the chrome, end the run, say the line.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct RunNews {
    pub(super) draw: bool,
    pub(super) start: bool,
    pub(super) hide: bool,
    /// The run is over.
    pub(super) over: bool,
    /// Its recorder still owes its last outcome and finishes alone; `true`
    /// says only an outcome with a file is worth saying then.
    pub(super) let_go: Option<bool>,
    pub(super) say: Option<(RecordEnd, Option<PathBuf>)>,
}

impl RunNews {
    fn draw() -> RunNews {
        RunNews { draw: true, ..RunNews::default() }
    }

    /// The run ends now, saying `end`.
    fn over(end: Option<RecordEnd>, path: Option<PathBuf>) -> RunNews {
        RunNews { hide: true, over: true, say: end.map(|end| (end, path)), ..RunNews::default() }
    }
}

/// A recording from Record to its recorder's last outcome.
pub(super) struct RecordingRun<Hands> {
    pub(super) flow: RecordFlow,
    request: Option<RecordingRequest>,
    pub(super) recorder: Hands,
    /// The recorded screen, which its chip shows by.
    pub(super) screen: ScreenRectangle,
    /// When the recorder started, and when it was asked to stop.
    started_at: Option<Instant>,
    ending_at: Option<Instant>,
    /// Why the run stopped the recorder itself, for the chip.
    stopped_for: Option<SavedAfter>,
}

impl<Hands: Recorder> RecordingRun<Hands> {
    pub(super) fn new(flow: RecordFlow, request: RecordingRequest, recorder: Hands, screen: ScreenRectangle) -> Self {
        RecordingRun { flow, request: Some(request), recorder, screen, started_at: None, ending_at: None, stopped_for: None }
    }

    /// Whether it was asked to stop and waits for the recorder's file.
    pub(super) fn ending(&self) -> bool {
        self.flow.stage() == RecordStage::Ending
    }

    /// Fold `event` in at `now`.
    pub(super) fn on(&mut self, event: FlowEvent, now: Instant) -> RunNews {
        match self.flow.on(event) {
            FlowStep::Nothing => RunNews::default(),
            FlowStep::Muted(track, muted) => {
                self.recorder.mute(track, muted);
                RunNews::draw()
            }
            FlowStep::Redraw | FlowStep::Count { .. } => RunNews::draw(),
            FlowStep::StartRecorder => RunNews { draw: true, start: true, ..RunNews::default() },
            FlowStep::Cancelled { screens } => RunNews::over(screens.then_some(RecordEnd::CancelledScreens), None),
            FlowStep::Stop => self.stopping(now, false),
            FlowStep::Discard => self.stopping(now, true),
            FlowStep::Pause(paused) => {
                self.recorder.pause(paused);
                RunNews::draw()
            }
        }
    }

    /// The chrome was drawn for the start, the countdown's face gone: the
    /// recorder starts only when the border and the bar show.
    pub(super) fn start(&mut self, health: ChromeHealth, now: Instant) -> RunNews {
        let Some(request) = self.request.take() else {
            return RunNews::default();
        };
        if health == ChromeHealth::Lost {
            return RunNews::over(Some(RecordEnd::NoChrome), None);
        }
        if !self.recorder.start(request) {
            return RunNews::over(Some(RecordEnd::NotStarted), None);
        }
        self.started_at = Some(now);
        RunNews::default()
    }

    /// The chrome was drawn and is `health`: one lost before the recorder
    /// starts refuses it; one lost while it records stops it and keeps the
    /// file.
    pub(super) fn checked(&mut self, health: ChromeHealth, now: Instant) -> RunNews {
        match (health, self.flow.stage()) {
            (ChromeHealth::Shown, _) | (_, RecordStage::Ending) => RunNews::default(),
            (ChromeHealth::Lost, RecordStage::Countdown(_)) => {
                self.flow.on(FlowEvent::Cancel);
                RunNews::over(Some(RecordEnd::NoChrome), None)
            }
            (ChromeHealth::Lost, _) => self.stop_for(SavedAfter::ChromeLost, now),
        }
    }

    /// Stop for `reason`, though the person did not ask: a countdown is
    /// cancelled, recording nothing, and says so only for a change of
    /// screens; a recorder under way stops and keeps its file, its chip
    /// saying why.
    pub(super) fn stop_for(&mut self, reason: SavedAfter, now: Instant) -> RunNews {
        match self.flow.stage() {
            RecordStage::Ending => RunNews::default(),
            RecordStage::Countdown(_) if reason == SavedAfter::ScreensChanged => self.on(FlowEvent::ScreensChanged, now),
            RecordStage::Countdown(_) => {
                self.flow.on(FlowEvent::Cancel);
                RunNews::over(None, None)
            }
            RecordStage::Starting | RecordStage::Recording | RecordStage::Paused => {
                self.stopped_for = Some(reason);
                self.flow.on(FlowEvent::Stop);
                self.stopping(now, false)
            }
        }
    }

    /// What the recorder reported since the last look.
    pub(super) fn drain(&mut self, now: Instant) -> RunNews {
        let mut news = RunNews::default();
        for outcome in self.recorder.answered() {
            if let RecordingOutcome::Started { software, sound } = outcome {
                if software {
                    eprintln!("hexway: no hardware video encoder was found; the recording is capped at 1080p");
                }
                if !sound {
                    [Track::SystemSound, Track::Microphone].into_iter().for_each(|track| self.flow.lose_track(track));
                }
                news.draw |= self.flow.on(FlowEvent::FirstFrame(now)) != FlowStep::Nothing;
                continue;
            }
            let (mut end, path) = ending_of(outcome);
            if let (RecordEnd::Saved { after, .. }, Some(reason)) = (&mut end, self.stopped_for) {
                *after = reason;
            }
            return RunNews::over(Some(end), path);
        }
        news
    }

    /// The run's timer woke at `now`: a deadline passed, or the flow ticks.
    pub(super) fn tick(&mut self, now: Instant) -> RunNews {
        let late = |since: Option<Instant>, deadline| since.is_some_and(|since| now >= since + deadline);
        match self.flow.stage() {
            RecordStage::Starting if late(self.started_at, START_DEADLINE) => {
                eprintln!("hexway: no frame came from the recorded screen in time, so the recording stops");
                self.flow.on(FlowEvent::Stop);
                self.recorder.stop();
                RunNews { let_go: Some(true), ..RunNews::over(Some(RecordEnd::NotStarted), None) }
            }
            RecordStage::Ending if late(self.ending_at, END_DEADLINE) => {
                eprintln!("hexway: the recording's file is taking long to finish; it goes on alone");
                RunNews { let_go: Some(false), ..RunNews::over(Some(RecordEnd::StillSaving), None) }
            }
            _ => self.on(FlowEvent::Tick(now), now),
        }
    }

    /// How long from `now` until the run next has something to do on its
    /// own: the flow's next change, or a deadline.
    pub(super) fn next_wake(&self, now: Instant) -> Option<Duration> {
        let deadline = match self.flow.stage() {
            RecordStage::Starting => self.started_at.map(|since| since + START_DEADLINE),
            RecordStage::Ending => self.ending_at.map(|since| since + END_DEADLINE),
            _ => None,
        };
        let deadline = deadline.map(|due| due.saturating_duration_since(now));
        match (self.flow.next_wake(now), deadline) {
            (Some(flow), Some(deadline)) => Some(flow.min(deadline)),
            (flow, deadline) => flow.or(deadline),
        }
    }

    fn stopping(&mut self, now: Instant, discard: bool) -> RunNews {
        if discard { self.recorder.discard() } else { self.recorder.stop() }
        self.ending_at = Some(now);
        RunNews { hide: true, ..RunNews::default() }
    }
}

/// A recorder let go of before its last outcome, finishing alone.
pub(in crate::app::state::screen_tool) struct Finishing<Hands> {
    pub(super) recorder: Hands,
    pub(super) screen: ScreenRectangle,
    /// Only an outcome with a file is said.
    pub(super) quiet: bool,
    /// Its last outcome came.
    pub(super) said: bool,
}

impl<Hands: Recorder> Finishing<Hands> {
    /// Its last outcome, when it came now and is worth saying.
    pub(super) fn drain(&mut self) -> Option<(RecordEnd, Option<PathBuf>)> {
        let last = self.recorder.answered().into_iter().find(|outcome| !matches!(outcome, RecordingOutcome::Started { .. }))?;
        self.said = true;
        let (end, path) = ending_of(last);
        (!self.quiet || path.is_some()).then_some((end, path))
    }
}

/// What the chip says for a last outcome, and the file it is about.
pub(super) fn ending_of(outcome: RecordingOutcome) -> (RecordEnd, Option<PathBuf>) {
    let saved = |file: RecordedFile, after| {
        let RecordedFile { path, length, bytes, sound_lost, sound } = file;
        (RecordEnd::Saved { length, bytes, after, sound_lost, sound }, Some(path))
    };
    let name = |partial: &PathBuf| partial.file_name().map(|name| name.to_string_lossy().into_owned());
    match outcome {
        RecordingOutcome::Finished(file) => saved(file, SavedAfter::Asked),
        RecordingOutcome::Stopped { reason, file } => {
            let after = match reason {
                StopReason::LowSpace => SavedAfter::LowSpace,
                StopReason::ScreenChanged | StopReason::ScreenGone => SavedAfter::ScreensChanged,
                StopReason::Fault(_) => SavedAfter::Fault,
            };
            saved(file, after)
        }
        RecordingOutcome::Discarded => (RecordEnd::Discarded, None),
        RecordingOutcome::Failed { cause: RecordingCause::NotRemoved(_), kept: Some(partial) } => {
            (RecordEnd::NotDiscarded { kept: name(&partial) }, Some(partial))
        }
        RecordingOutcome::Failed { kept: Some(partial), .. } => (RecordEnd::NotSaved { kept: name(&partial) }, Some(partial)),
        RecordingOutcome::Failed { cause, kept: None } => (failure_end(cause), None),
        RecordingOutcome::Started { .. } => (RecordEnd::NotStarted, None),
    }
}

/// What the chip says for a recording that saved nothing.
fn failure_end(cause: RecordingCause) -> RecordEnd {
    match cause {
        RecordingCause::NoFolder => RecordEnd::NoFolder,
        RecordingCause::NoSpace => RecordEnd::NoSpace,
        RecordingCause::NoEncoder => RecordEnd::NoEncoder,
        RecordingCause::AreaTooSmall => RecordEnd::TooSmall,
        RecordingCause::NoFrames => RecordEnd::Nothing,
        RecordingCause::NamesTaken | RecordingCause::Rename(_) | RecordingCause::NotRemoved(_) | RecordingCause::Engine(_) => {
            RecordEnd::NotStarted
        }
    }
}
