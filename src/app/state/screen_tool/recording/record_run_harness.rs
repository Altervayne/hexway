//! A stand-in recording thread for the run's tests: a host on a virtual
//! clock that advances to each tick it is asked to wait for, and the
//! stand-in recorder it opens (`fake_engine`), which plays the host's script
//! of what each tick finds. Both note what they were asked. With a stop to
//! watch, the host also sleeps a moment per tick, so a worker thread runs on
//! it at a real pace; with controls to set, it pauses and discards at the
//! waits its stage names, as the person's clicks would.

// -- Std Imports --
use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::fs::File;
use std::os::windows::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::channel;
use std::time::Duration;

// -- Crate Imports --
use super::fake_engine::{ClickNotes, FakeEngine, SoundNotes};
use super::record_clicks::ClickFeed;
use super::record_run::{RecordingHost, run_recording};
use super::record_sound::SoundFeed;
use super::{RecordTo, RecordingControls, RecordingOutcome, RecordingRequest};
use crate::platform::{
    ClockWake, EncoderProbe, RecordingFailure, RecordingSetup, RecordingStep, RecordingStop, ScreenRectangle, SoundDevice,
};
use crate::screen_tools::{SoundPacket, Tracks, VirtualRect};

pub(super) const STEM: &str = "Screen Recording 2026-11-04 145203";
pub(super) const GIGABYTE: u64 = 1 << 30;
const SCREEN: ScreenRectangle = ScreenRectangle { left: 0, top: 0, right: 1920, bottom: 1080 };
/// One tick of the timeline, rounded up.
pub(super) const TICK: Duration = Duration::from_nanos(33_333_334);

/// What the stand-in finds at one tick.
#[derive(Clone, Copy)]
pub(super) enum Tick {
    New,
    Same,
    Changed,
    /// The capture's item closed: the screen is gone.
    Gone,
    /// A new frame, and the write at this tick holds the thread this many
    /// ticks.
    SlowNew(u32),
    /// A new frame, and the next write fails.
    WriteFails(RecordingFailure),
    FrameFails(RecordingFailure),
}

/// What a stand-in run is set up with.
pub(super) struct Stage {
    pub(super) folder: Option<PathBuf>,
    pub(super) free_at_start: Option<u64>,
    pub(super) free_running: Option<u64>,
    /// The screen is gone when the run looks for it.
    pub(super) screen_gone: bool,
    pub(super) probe: Result<EncoderProbe, RecordingFailure>,
    pub(super) open_fails: Option<RecordingFailure>,
    /// Opens that find their name taken after the look, as a race would.
    pub(super) races: u32,
    ticks: VecDeque<Tick>,
    /// New frames forever once the ticks run out, until the stop.
    pub(super) endless: bool,
    /// The wait, counted from 1, that fails, and how.
    pub(super) clock_fails_at: Option<(u32, RecordingFailure)>,
    pub(super) finish_fails: Option<RecordingFailure>,
    /// Once finished, the partial is opened without sharing and held by the
    /// host, as another program could.
    pub(super) hold_partial: bool,
    pub(super) stop: Option<RecordingStop>,
    /// The controls the person's clicks set, at the waits below.
    pub(super) controls: Option<Arc<RecordingControls>>,
    /// The waits, counted from 1, from which and until which it is paused.
    pub(super) paused_waits: Option<(u32, u32)>,
    /// The wait, counted from 1, at which the person discards it.
    pub(super) discard_at: Option<u32>,
}

/// A run in `folder` with room, both encoders, and `ticks` then a stop.
pub(super) fn stage(folder: &Path, ticks: &[Tick]) -> Stage {
    Stage {
        folder: Some(folder.to_path_buf()),
        free_at_start: Some(100 * GIGABYTE),
        free_running: Some(100 * GIGABYTE),
        screen_gone: false,
        probe: Ok(EncoderProbe { hardware: true, software: true }),
        open_fails: None,
        races: 0,
        ticks: ticks.iter().copied().collect(),
        endless: false,
        clock_fails_at: None,
        finish_fails: None,
        hold_partial: false,
        stop: None,
        controls: None,
        paused_waits: None,
        discard_at: None,
    }
}

/// The stand-in host, with what it was asked.
pub(super) struct FakeHost {
    pub(super) stage: Stage,
    clock: Rc<Cell<Duration>>,
    script: Rc<RefCell<VecDeque<Tick>>>,
    waits: u32,
    /// Each sample's time and length, as written.
    pub(super) written: Rc<RefCell<Vec<(i64, i64)>>>,
    /// The folder's file names at each write.
    pub(super) seen: Rc<RefCell<Vec<Vec<String>>>>,
    /// The partial held open once finished.
    holder: Rc<RefCell<Option<File>>>,
    pub(super) opened: Vec<RecordingSetup>,
    pub(super) lowered: bool,
    /// The packets its system sound and microphone captures send at once,
    /// and how often a capture was started.
    pub(super) sound: Vec<SoundPacket>,
    pub(super) microphone: Vec<SoundPacket>,
    pub(super) sound_starts: u32,
    pub(super) sounds: SoundNotes,
    /// The file refuses a sound stream; the system sound's capture, or the
    /// microphone's, never opens; a feed the test made itself.
    pub(super) stream_refused: bool,
    pub(super) capture_shut: bool,
    pub(super) microphone_shut: bool,
    pub(super) feed: Option<SoundFeed>,
    /// The stand-in click source's script and what became of it.
    pub(super) clicks: ClickNotes,
}

impl FakeHost {
    pub(super) fn new(stage: Stage) -> FakeHost {
        let script = Rc::new(RefCell::new(stage.ticks.clone()));
        FakeHost {
            stage,
            clock: Rc::default(),
            script,
            waits: 0,
            written: Rc::default(),
            seen: Rc::default(),
            holder: Rc::default(),
            opened: Vec::new(),
            lowered: false,
            sound: Vec::new(),
            microphone: Vec::new(),
            sound_starts: 0,
            sounds: Rc::default(),
            stream_refused: false,
            capture_shut: false,
            microphone_shut: false,
            feed: None,
            clicks: ClickNotes::default(),
        }
    }
}

impl RecordingHost for FakeHost {
    type Engine = FakeEngine;

    fn folder(&mut self, place: &RecordTo) -> Option<PathBuf> {
        assert!(matches!(place, RecordTo::Chosen(_)), "a test never asks for the real Videos folder");
        self.stage.folder.clone()
    }

    fn free_space(&mut self, _folder: &Path) -> Option<u64> {
        if self.opened.is_empty() { self.stage.free_at_start } else { self.stage.free_running }
    }

    fn screen_present(&mut self, _screen: ScreenRectangle) -> bool {
        !self.stage.screen_gone
    }

    fn probe(&mut self) -> Result<EncoderProbe, RecordingFailure> {
        self.stage.probe
    }

    fn lower_priority(&mut self) {
        self.lowered = true;
    }

    fn open(&mut self, setup: &RecordingSetup) -> Result<FakeEngine, RecordingFailure> {
        self.opened.push(setup.clone());
        if let Some(failure) = self.stage.open_fails {
            return Err(failure);
        }
        if self.stage.races > 0 {
            self.stage.races -= 1;
            File::create_new(&setup.partial).expect("the raced partial");
            return Err(RecordingFailure { step: RecordingStep::File, code: 0x8007_0050 });
        }
        let file = File::create_new(&setup.partial).expect("a free partial name");
        Ok(FakeEngine {
            file,
            partial: setup.partial.clone(),
            clock: Rc::clone(&self.clock),
            script: Rc::clone(&self.script),
            written: Rc::clone(&self.written),
            seen: Rc::clone(&self.seen),
            holder: self.stage.hold_partial.then(|| Rc::clone(&self.holder)),
            held: None,
            slow: 0,
            fail_next_write: None,
            finish_fails: self.stage.finish_fails,
            sound: (setup.sound && !self.stream_refused).then(|| Rc::clone(&self.sounds)),
            clicks: self.clicks.clone(),
        })
    }

    fn start_sound(&mut self, device: SoundDevice) -> SoundFeed {
        self.sound_starts += 1;
        let (sender, packets) = channel();
        let (heard, shut) = match device {
            SoundDevice::SystemSound => (&mut self.sound, self.capture_shut),
            SoundDevice::Microphone => (&mut self.microphone, self.microphone_shut),
        };
        heard.drain(..).for_each(|packet| sender.send(packet).expect("the feed is open"));
        let opened = Arc::new(AtomicBool::new(!shut));
        self.feed.take().unwrap_or(SoundFeed { packets, worker: None, opened })
    }

    fn start_clicks(&mut self) -> Result<Box<dyn ClickFeed>, RecordingFailure> {
        self.clicks.start(self.written.borrow().len())
    }

    fn wait_until(&mut self, due: Duration) -> Result<ClockWake, RecordingFailure> {
        self.waits += 1;
        if let Some((at, failure)) = self.stage.clock_fails_at {
            if at == self.waits {
                return Err(failure);
            }
        }
        if let Some(controls) = self.stage.controls.as_ref() {
            let paused = self.stage.paused_waits.is_some_and(|(from, until)| (from..until).contains(&self.waits));
            controls.pause.store(paused, Ordering::SeqCst);
            if self.stage.discard_at == Some(self.waits) {
                controls.discard.store(true, Ordering::SeqCst);
                // Held as another program could: reading and writing are
                // shared, deleting is not.
                if self.stage.hold_partial {
                    let partial = &self.opened.last().expect("opened").partial;
                    let held = File::options().read(true).share_mode(1 | 2).open(partial).expect("the partial opens");
                    *self.holder.borrow_mut() = Some(held);
                }
                return Ok(ClockWake::Stopped);
            }
        }
        let raised = self.stage.stop.as_ref().is_some_and(RecordingStop::is_raised);
        if raised || (self.script.borrow().is_empty() && !self.stage.endless) {
            return Ok(ClockWake::Stopped);
        }
        if self.stage.stop.is_some() {
            std::thread::sleep(Duration::from_millis(1));
        }
        self.clock.set(self.clock.get().max(due));
        Ok(ClockWake::Due)
    }

    fn now(&self) -> Duration {
        self.clock.get()
    }
}

/// The file names in `folder`, sorted.
pub(super) fn names(folder: &Path) -> Vec<String> {
    let entries = std::fs::read_dir(folder).expect("the folder");
    let mut found: Vec<String> = entries.map(|entry| entry.expect("an entry").file_name().to_string_lossy().into_owned()).collect();
    found.sort();
    found
}

/// A whole-screen recording on a 1920 x 1080 screen into `folder`.
pub(super) fn request(folder: &Path) -> RecordingRequest {
    RecordingRequest {
        screen: SCREEN,
        area: VirtualRect { left: 0, top: 0, right: 1920, bottom: 1080 },
        border: 3,
        pointer: true,
        clicks: None,
        tracks: Tracks::default(),
        save_to: RecordTo::Chosen(folder.to_path_buf()),
        stem: STEM.to_owned(),
    }
}

/// Run `request` on `host` to its end and give every outcome.
pub(super) fn run(host: &mut FakeHost, request: &RecordingRequest) -> Vec<RecordingOutcome> {
    run_with(host, request, &RecordingControls::default()).into_iter().map(|(outcome, _)| outcome).collect()
}

/// Run `request` on `host` with `controls` to its end and give every
/// outcome with the host's clock when it came.
pub(super) fn run_with(host: &mut FakeHost, request: &RecordingRequest, controls: &RecordingControls) -> Vec<(RecordingOutcome, Duration)> {
    let (clock, mut outcomes) = (Rc::clone(&host.clock), Vec::new());
    run_recording(request, host, controls, &mut |outcome| outcomes.push((outcome, clock.get())));
    outcomes
}
