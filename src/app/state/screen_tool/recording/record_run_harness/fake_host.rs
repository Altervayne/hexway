//! The stand-in recording thread itself: a host on a virtual clock that
//! advances to each tick it is asked to wait for, opening the stand-in
//! recorder (`fake_engine`) on the stage's script and noting what it was
//! asked. With a stop to watch it sleeps a moment per tick; with controls to
//! set, it pauses and discards at the waits its stage names.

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
use super::super::fake_engine::{ClickNotes, FakeEngine, SoundNotes};
use super::super::record_clicks::ClickFeed;
use super::super::record_run::RecordingHost;
use super::super::record_sound::SoundFeed;
use super::super::RecordTo;
use super::{Stage, Tick};
use crate::platform::{ClockWake, EncoderProbe, RecordingFailure, RecordingSetup, RecordingStep, RecordingStop, ScreenRectangle, SoundDevice};
use crate::screen_tools::SoundPacket;

/// The stand-in host, with what it was asked.
pub(in super::super) struct FakeHost {
    pub(in super::super) stage: Stage,
    pub(super) clock: Rc<Cell<Duration>>,
    script: Rc<RefCell<VecDeque<Tick>>>,
    waits: u32,
    /// Each sample's time and length, as written.
    pub(in super::super) written: Rc<RefCell<Vec<(i64, i64)>>>,
    /// The folder's file names at each write.
    pub(in super::super) seen: Rc<RefCell<Vec<Vec<String>>>>,
    /// The partial held open once finished.
    holder: Rc<RefCell<Option<File>>>,
    pub(in super::super) opened: Vec<RecordingSetup>,
    pub(in super::super) lowered: bool,
    /// The packets its system sound and microphone captures send at once,
    /// and how often a capture was started.
    pub(in super::super) sound: Vec<SoundPacket>,
    pub(in super::super) microphone: Vec<SoundPacket>,
    pub(in super::super) sound_starts: u32,
    pub(in super::super) sounds: SoundNotes,
    /// The file refuses a sound stream; the system sound's capture, or the
    /// microphone's, never opens; a feed the test made itself.
    pub(in super::super) stream_refused: bool,
    pub(in super::super) capture_shut: bool,
    pub(in super::super) microphone_shut: bool,
    pub(in super::super) feed: Option<SoundFeed>,
    /// The stand-in click source's script and what became of it.
    pub(in super::super) clicks: ClickNotes,
}

impl FakeHost {
    pub(in super::super) fn new(stage: Stage) -> FakeHost {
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
