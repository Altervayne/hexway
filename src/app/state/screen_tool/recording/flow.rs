//! A recording from Record to its end, on Hexway's side: the run decides
//! (`run`), this carries it out on the desktop. Record on a held area makes
//! the chrome hidden, closes the overlay (which gives the focus back to the
//! person's app), then draws the chrome without taking the focus; a chrome
//! that cannot be made or shown refuses the start before anything records.
//! The countdown's end draws the chrome once more, its face gone, and only
//! then does the recorder start, so a face that captures would show is off
//! the screen first. Every draw tells the run whether the border and the
//! bar still show. Hexsnap's hotkey, its Snip item and the bar end it; Esc
//! is never heard. The run's one host timer wakes it for the flow and its
//! deadlines. The recorder's reports are taken in `outcomes`.

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::super::super::AppState;
use super::super::super::timers::tool_timers::RECORDING_TIMER;
use super::super::active_tool::ActiveTool;
use super::super::overlay::virtual_rect;
use super::super::snap_output::{recordings_folder_name, stem_now};
use super::chrome::{ChromeRefusal, RecordChrome, bar_face};
use super::deferred_exit::{exit_wake, timer_wake};
use super::record_clicks::{ClickMarks, ring_ink};
use super::run::{ChromeHealth, Finishing, Recorder, RecordingRun, RunNews};
use super::worker::RecordingWorker;
use super::{RecordTo, RecordingOutcome, RecordingRequest};
use crate::app::workers::WorkerSpawnError;
use crate::platform::{WindowHandle, WorkerPoster, flush_composition};
use crate::render::DpiScale;
use crate::screen_tools::{
    CloseReason, FileKind, FlowEvent, RecordFlow, RecordStage, Track, VirtualPoint, VirtualRect, recorded_area,
};
use crate::ui::{BORDER, RecordEnd, SavedAfter};

/// What makes a recording thread for a request.
type Spawn = Box<dyn FnMut(RecordingRequest) -> Result<RecordingWorker, WorkerSpawnError>>;

/// The recorder a run drives: a recording thread, made at its start.
pub(in crate::app::state::screen_tool) struct WorkerRecorder {
    spawn: Spawn,
    pub(super) worker: Option<RecordingWorker>,
}

impl WorkerRecorder {
    /// Threads that wake the UI thread through `poster`.
    fn new(poster: WorkerPoster) -> WorkerRecorder {
        WorkerRecorder::with(Box::new(move |request| RecordingWorker::spawn(request, poster)))
    }

    pub(super) fn with(spawn: Spawn) -> WorkerRecorder {
        WorkerRecorder { spawn, worker: None }
    }
}

impl Recorder for WorkerRecorder {
    fn start(&mut self, request: RecordingRequest) -> bool {
        match (self.spawn)(request) {
            Ok(worker) => {
                // The session's end stops it and waits for its file.
                worker.session_stop().register();
                self.worker = Some(worker);
            }
            Err(error) => eprintln!("hexway: {error}"),
        }
        self.worker.is_some()
    }

    fn stop(&mut self) {
        self.worker.iter().for_each(RecordingWorker::signal_stop);
    }

    fn discard(&mut self) {
        self.worker.iter().for_each(RecordingWorker::signal_discard);
    }

    fn pause(&mut self, paused: bool) {
        self.worker.iter().for_each(|worker| worker.set_paused(paused));
    }

    fn mute(&mut self, track: Track, muted: bool) {
        self.worker.iter().for_each(|worker| worker.set_muted(track, muted));
    }

    fn bytes(&self) -> u64 {
        self.worker.as_ref().map_or(0, RecordingWorker::bytes)
    }

    fn answered(&mut self) -> Vec<RecordingOutcome> {
        self.worker.as_ref().map(RecordingWorker::answered).unwrap_or_default()
    }

    fn finished(&mut self) -> bool {
        self.worker.as_mut().is_none_or(RecordingWorker::try_finish)
    }
}

/// A recording on the desktop: its run and its chrome, until the run ends.
/// Field order is drop order: the chrome goes first.
pub(in crate::app::state::screen_tool) struct Recording {
    pub(super) chrome: Option<RecordChrome>,
    pub(super) run: RecordingRun<WorkerRecorder>,
    /// The recorded screen's DPI at Record: another one stops the recording.
    pub(super) dpi: u32,
}

impl Recording {
    /// Whether `window` is one of its chrome's.
    pub(in crate::app::state::screen_tool) fn owns(&self, window: WindowHandle) -> bool {
        self.chrome.as_ref().is_some_and(|chrome| chrome.owns(window))
    }

    /// Whether it was asked to stop and waits for its file.
    pub(in crate::app::state::screen_tool) fn ending(&self) -> bool {
        self.run.ending()
    }

    /// The recorded screen.
    pub(in crate::app::state::screen_tool) fn screen(&self) -> crate::platform::ScreenRectangle {
        self.run.screen
    }

    /// Move its chrome's surfaces onto `device`.
    pub(in crate::app::state::screen_tool) fn rebind(&mut self, device: &crate::render::RenderDevice) -> Result<(), crate::render::Error> {
        self.chrome.as_mut().map_or(Ok(()), |chrome| chrome.rebind(device))
    }
}

/// A recorder finishing alone.
pub(in crate::app::state::screen_tool) type FinishingRecorder = Finishing<WorkerRecorder>;

impl AppState {
    /// Record `area`, held in the open session, with the pre-record bar's
    /// choices.
    pub(in crate::app::state::screen_tool) fn begin_recording(&mut self, area: VirtualRect) {
        if self.screen_tool.recording.is_some() {
            return eprintln!("hexway: a recording is still under way, so another does not start");
        }
        if self.screen_tool.quitting() {
            return eprintln!("hexway: Hexway is quitting, so no recording starts");
        }
        self.watch_session();
        let Some(session) = self.screen_tool.session.as_ref() else {
            return;
        };
        let ActiveTool::Snap(tool) = &session.tool else {
            return;
        };
        let pre = tool.pre_record();
        let middle = VirtualPoint { x: (area.left + area.right) / 2, y: (area.top + area.bottom) / 2 };
        let Some(overlay) = session.overlays.iter().find(|overlay| overlay.screen().contains(middle)) else {
            return;
        };
        let (screen, work, dpi) = (overlay.bounds, virtual_rect(overlay.work_area), overlay.dpi);
        let border = DpiScale::from_dots_per_inch(dpi).logical_to_physical(BORDER).max(1) as u32;
        let bounds = virtual_rect(screen);
        let Some(recorded) = recorded_area(area, bounds, border) else {
            return;
        };
        let (left, top) = (bounds.left + recorded.left as i32, bounds.top + recorded.top as i32);
        let area = VirtualRect { left, top, right: left + recorded.width as i32, bottom: top + recorded.height as i32 };
        let now = Instant::now();
        let (tracks, pointer, clicks) = (pre.tracks, pre.pointer, pre.clicks);
        let flow = RecordFlow::new(pre.countdown, tracks, now);
        let save_to = match self.screen_tool.snap.record.folder.clone() {
            Some(folder) => RecordTo::Chosen(folder),
            None => RecordTo::Recordings(recordings_folder_name(self.catalog()).to_owned()),
        };
        let stem = stem_now(self.catalog(), FileKind::Recording);
        let first = bar_face(&flow, 0, self.catalog(), now);
        let counts = matches!(flow.stage(), RecordStage::Countdown(countdown) if countdown.counts());
        let chrome = RecordChrome::new(&self.render_device, (area, work, dpi), (counts, &first, self.catalog()));
        // The overlays fade out letting every click through: left out of
        // captures first so none lands in the first frames; with Windows
        // refusing, they end at once.
        match self.leave_overlays_out() {
            true => self.close_for_recording(),
            false => self.end_screen_tool(CloseReason::Finished),
        }
        // A tip shown before the recording began was made for captures that held it.
        self.drop_converter_tip();
        let chrome = match chrome {
            Ok(chrome) => chrome,
            Err(refusal) => {
                match refusal {
                    ChromeRefusal::Window(error) => eprintln!("hexway: the recording's chrome could not be made: {error}"),
                    ChromeRefusal::NoRoom => eprintln!("hexway: the recording's bar has nowhere to go beside its area"),
                }
                return self.say_record_end(RecordEnd::NoChrome, screen);
            }
        };
        let clicks = clicks.then(|| ClickMarks { ink: ring_ink(&self.settings.instrument_palette), dpi, bar: chrome.bar_spot.clone() });
        let request = RecordingRequest { screen, area, border, pointer, clicks, tracks, save_to, stem };
        let recorder = WorkerRecorder::new(self.host.handle().worker_poster());
        let run = RecordingRun::new(flow, request, recorder, screen);
        self.screen_tool.recording = Some(Recording { chrome: Some(chrome), run, dpi });
        self.record_news(RunNews { draw: true, ..RunNews::default() });
        self.on_record_flow(FlowEvent::Tick(now));
    }

    /// Fold `event` into the recording and do what it asks.
    pub(in crate::app::state) fn on_record_flow(&mut self, event: FlowEvent) {
        let news = self.screen_tool.recording.as_mut().map(|recording| recording.run.on(event, Instant::now()));
        news.into_iter().for_each(|news| self.record_news(news));
    }

    /// The run's timer woke.
    pub(in crate::app::state) fn on_recording_timer(&mut self) {
        self.exit_cap_passed();
        let news = self.screen_tool.recording.as_mut().map(|recording| recording.run.tick(Instant::now()));
        match news {
            Some(news) => self.record_news(news),
            None => self.arm_recording_timer(),
        }
    }

    /// The chrome was drawn because the system asked: the run hears its
    /// health.
    pub(super) fn record_drawn(&mut self) {
        self.record_news(RunNews { draw: true, ..RunNews::default() });
    }

    /// Do what the run asks, in its order: draw the chrome and tell the run
    /// how it stands, hide it, end the run, say the line; then wake the run
    /// when it next has something to do.
    pub(super) fn record_news(&mut self, mut news: RunNews) {
        while news.draw || news.start {
            // A window whose draw failed is drawn again at once before the
            // run hears it is lost.
            let mut health = self.draw_record_chrome();
            if health == ChromeHealth::Lost {
                health = self.draw_record_chrome();
            }
            let Some(recording) = self.screen_tool.recording.as_mut() else {
                return;
            };
            if news.start {
                // The face is hidden and the overlays are gone; the screen
                // composes without them before the recorder's first frame.
                let _ = flush_composition();
            }
            let now = Instant::now();
            let rescaled = recording.chrome.as_ref().is_some_and(RecordChrome::rescaled);
            news = match (news.start, rescaled) {
                (true, _) => recording.run.start(health, now),
                (false, true) => recording.run.stop_for(SavedAfter::ScreensChanged, now),
                (false, false) => recording.run.checked(health, now),
            };
        }
        if news.hide {
            if let Some(mut chrome) = self.screen_tool.recording.as_mut().and_then(|recording| recording.chrome.take()) {
                chrome.hide();
            }
        }
        let mut screen = self.screen_tool.recording.as_ref().map(|recording| recording.run.screen);
        if news.over {
            if let Some(recording) = self.screen_tool.recording.take() {
                screen = Some(recording.run.screen);
                self.let_recorder_go(recording.run, news.let_go);
            }
        }
        if let (Some((end, path)), Some(screen)) = (news.say, screen) {
            self.say_recording_end(end, path, screen);
        }
        self.arm_recording_timer();
        self.sync_recording_marks();
    }

    /// A run that ended leaves its recorder: let go at once when its thread
    /// is done, else kept until it is, saying its last outcome when it still
    /// owes one.
    fn let_recorder_go(&mut self, run: RecordingRun<WorkerRecorder>, let_go: Option<bool>) {
        let (mut recorder, screen) = (run.recorder, run.screen);
        if let_go.is_none() && recorder.finished() {
            return;
        }
        let (quiet, said) = (let_go.unwrap_or(true), let_go.is_none());
        self.screen_tool.finishing.push(Finishing { recorder, screen, quiet, said });
    }

    /// Wake the run when it next has something to do on its own, and a quit
    /// waiting for a file at its cap.
    pub(super) fn arm_recording_timer(&mut self) {
        let (host, now) = (self.host.handle(), Instant::now());
        let wake = self.screen_tool.recording.as_ref().and_then(|recording| recording.run.next_wake(now));
        let cap = self.screen_tool.lifecycle.exit_asked.map(|asked| exit_wake(asked, now));
        match timer_wake(wake, cap) {
            Some(wait) => {
                if let Err(error) = host.start_interval_timer(RECORDING_TIMER, wait.max(Duration::from_millis(1))) {
                    eprintln!("hexway: the recording has no timer ({error}); its time stands still");
                }
            }
            None => host.stop_timer(RECORDING_TIMER),
        }
    }
}
