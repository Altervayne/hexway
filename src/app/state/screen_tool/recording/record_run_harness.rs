//! A stand-in recording thread for the run's tests: a host on a virtual
//! clock that advances to each tick it is asked to wait for, and a recorder
//! that writes a plain partial file and plays a script of what each tick
//! finds. Both note what they were asked, and the recorder notes each
//! sample's time and length and the folder's file names at each write. With
//! a stop to watch, the host also sleeps a moment per tick, so a worker
//! thread runs on it at a real pace.

// -- Std Imports --
use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::fs::File;
use std::io::Write;
use std::os::windows::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::AtomicBool;
use std::time::Duration;

// -- Crate Imports --
use super::record_run::{RecordingEngine, RecordingHost, run_recording};
use super::{RecordTo, RecordingOutcome, RecordingRequest};
use crate::platform::{
    ClockWake, EncoderProbe, FrameNews, RecordingFailure, RecordingSetup, RecordingStep, RecordingStop, ScreenRectangle,
};
use crate::screen_tools::VirtualRect;

pub(super) const STEM: &str = "Screen Recording 2026-11-04 145203";
pub(super) const GIGABYTE: u64 = 1 << 30;
const SCREEN: ScreenRectangle = ScreenRectangle { left: 0, top: 0, right: 1920, bottom: 1080 };
/// One tick of the timeline, rounded up.
const TICK: Duration = Duration::from_nanos(33_333_334);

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
        }
    }
}

/// The stand-in recorder on its partial file.
pub(super) struct FakeEngine {
    file: File,
    partial: PathBuf,
    clock: Rc<Cell<Duration>>,
    script: Rc<RefCell<VecDeque<Tick>>>,
    written: Rc<RefCell<Vec<(i64, i64)>>>,
    seen: Rc<RefCell<Vec<Vec<String>>>>,
    holder: Option<Rc<RefCell<Option<File>>>>,
    /// The time of the sample held.
    held: Option<i64>,
    /// The ticks the next write holds the thread.
    slow: u32,
    fail_next_write: Option<RecordingFailure>,
    finish_fails: Option<RecordingFailure>,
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
        })
    }

    fn wait_until(&mut self, due: Duration) -> Result<ClockWake, RecordingFailure> {
        self.waits += 1;
        if let Some((at, failure)) = self.stage.clock_fails_at {
            if at == self.waits {
                return Err(failure);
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

impl RecordingEngine for FakeEngine {
    fn take_newest_frame(&mut self) -> Result<FrameNews, RecordingFailure> {
        let next = self.script.borrow_mut().pop_front().unwrap_or(Tick::New);
        match next {
            Tick::New => Ok(FrameNews::New),
            Tick::Same => Ok(FrameNews::Same),
            Tick::Changed => Ok(FrameNews::ScreenChanged),
            Tick::Gone => Ok(FrameNews::ScreenGone),
            Tick::SlowNew(ticks) => {
                self.slow = ticks;
                Ok(FrameNews::New)
            }
            Tick::WriteFails(failure) => {
                self.fail_next_write = Some(failure);
                Ok(FrameNews::New)
            }
            Tick::FrameFails(failure) => Err(failure),
        }
    }

    fn hold_frame(&mut self, time: i64) -> Result<(), RecordingFailure> {
        self.held = Some(time);
        Ok(())
    }

    fn write_held(&mut self, length: i64) -> Result<(), RecordingFailure> {
        let time = self.held.take().expect("a sample is held");
        if let Some(failure) = self.fail_next_write.take() {
            return Err(failure);
        }
        self.written.borrow_mut().push((time, length));
        self.seen.borrow_mut().push(names(self.partial.parent().expect("a folder")));
        self.file.write_all(b"frame").expect("the partial takes the frame");
        let held = std::mem::take(&mut self.slow);
        self.clock.set(self.clock.get() + TICK * held);
        Ok(())
    }

    fn finish(self) -> Result<(), RecordingFailure> {
        self.file.sync_all().expect("the partial is written");
        drop(self.file);
        if let Some(holder) = self.holder {
            let unshared = File::options().read(true).share_mode(0).open(&self.partial).expect("the partial opens");
            *holder.borrow_mut() = Some(unshared);
        }
        self.finish_fails.map_or(Ok(()), Err)
    }
}

/// The file names in `folder`, sorted.
pub(super) fn names(folder: &Path) -> Vec<String> {
    let mut found: Vec<String> = std::fs::read_dir(folder)
        .expect("the folder")
        .map(|entry| entry.expect("an entry").file_name().to_string_lossy().into_owned())
        .collect();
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
        save_to: RecordTo::Chosen(folder.to_path_buf()),
        stem: STEM.to_owned(),
    }
}

/// Run `request` on `host` to its end and give every outcome.
pub(super) fn run(host: &mut FakeHost, request: &RecordingRequest) -> Vec<RecordingOutcome> {
    let mut outcomes = Vec::new();
    run_recording(request, host, &AtomicBool::new(false), &mut |outcome| outcomes.push(outcome));
    outcomes
}
