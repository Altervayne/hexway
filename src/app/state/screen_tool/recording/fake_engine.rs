//! The stand-in recorder the run's tests drive: it writes a plain partial
//! file, plays the host's script of what each tick finds, and notes each
//! sample's time and length and the folder's file names at each write. A
//! stand-in click source hands over the clicks its script holds and notes
//! its start, each hold's rings and its stop.

// -- Std Imports --
use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::fs::File;
use std::io::Write;
use std::os::windows::fs::OpenOptionsExt;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::Duration;

// -- Crate Imports --
use super::record_clicks::ClickFeed;
use super::record_run::RecordingEngine;
use super::record_run_harness::{TICK, Tick, names};
use crate::platform::{FrameNews, RecordingFailure, RingMark};
use crate::screen_tools::Click;

/// The stand-in recorder on its partial file.
pub(super) struct FakeEngine {
    pub(super) file: File,
    pub(super) partial: PathBuf,
    pub(super) clock: Rc<Cell<Duration>>,
    pub(super) script: Rc<RefCell<VecDeque<Tick>>>,
    pub(super) written: Rc<RefCell<Vec<(i64, i64)>>>,
    pub(super) seen: Rc<RefCell<Vec<Vec<String>>>>,
    pub(super) holder: Option<Rc<RefCell<Option<File>>>>,
    /// The time of the sample held.
    pub(super) held: Option<i64>,
    /// The ticks the next write holds the thread.
    pub(super) slow: u32,
    pub(super) fail_next_write: Option<RecordingFailure>,
    pub(super) finish_fails: Option<RecordingFailure>,
    /// Where its sound is noted, when the file has a sound stream.
    pub(super) sound: Option<SoundNotes>,
    /// Where each hold's rings are noted.
    pub(super) clicks: ClickNotes,
}

/// Each block of sound's time, length and samples, as written.
pub(super) type SoundNotes = Rc<RefCell<Vec<(i64, i64, Vec<i16>)>>>;

/// What became of the stand-in click source, in order.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum ClickEvent {
    /// Started, with this many samples written by then.
    Started(usize),
    /// A frame held with these rings over it.
    Held(Vec<RingMark>),
    /// The source was dropped.
    Stopped,
}

/// The stand-in click source's script, and its events.
#[derive(Default)]
pub(super) struct ClickLog {
    /// The start fails so.
    pub(super) refused: Option<RecordingFailure>,
    /// What each take hands over, in turn; nothing once they run out.
    pub(super) takes: VecDeque<Vec<Click>>,
    /// The holds the rings are drawn on before the drawing gives up; every
    /// one without.
    pub(super) drawn_for: Option<usize>,
    pub(super) events: Vec<ClickEvent>,
}

/// The click log, shared by the host, its engine and its source.
#[derive(Clone, Default)]
pub(super) struct ClickNotes(pub(super) Rc<RefCell<ClickLog>>);

impl ClickNotes {
    /// Start a stand-in source, `written` samples written by now.
    pub(super) fn start(&self, written: usize) -> Result<Box<dyn ClickFeed>, RecordingFailure> {
        let mut log = self.0.borrow_mut();
        if let Some(failure) = log.refused {
            return Err(failure);
        }
        log.events.push(ClickEvent::Started(written));
        Ok(Box::new(FakeClicks(self.clone())))
    }

    /// The events so far.
    pub(super) fn events(&self) -> Vec<ClickEvent> {
        self.0.borrow().events.clone()
    }

    /// Whether the rings are still drawn after the holds so far.
    fn drawn(&self) -> bool {
        let log = self.0.borrow();
        let holds = log.events.iter().filter(|event| matches!(event, ClickEvent::Held(_))).count();
        log.drawn_for.is_none_or(|drawn_for| holds < drawn_for)
    }
}

/// The stand-in click source.
struct FakeClicks(ClickNotes);

impl ClickFeed for FakeClicks {
    fn drain(&mut self) -> Vec<Click> {
        self.0.0.borrow_mut().takes.pop_front().unwrap_or_default()
    }

    /// The stand-in's presses are stamped on the run's clock itself.
    fn counter_start(&self) -> i64 {
        0
    }
}

impl Drop for FakeClicks {
    fn drop(&mut self) {
        self.0.0.borrow_mut().events.push(ClickEvent::Stopped);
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

    fn hold_frame(&mut self, time: i64, marks: &[RingMark]) -> Result<(), RecordingFailure> {
        self.held = Some(time);
        self.clicks.0.borrow_mut().events.push(ClickEvent::Held(marks.to_vec()));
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

    fn frame_age(&self) -> Option<i64> {
        None
    }

    fn has_sound(&self) -> bool {
        self.sound.is_some()
    }

    fn draws_rings(&self) -> bool {
        self.clicks.drawn()
    }

    fn write_sound(&mut self, time: i64, length: i64, samples: &[i16]) -> Result<(), RecordingFailure> {
        let sounds = self.sound.as_ref().expect("a file with a sound stream");
        sounds.borrow_mut().push((time, length, samples.to_vec()));
        Ok(())
    }

    fn finish(self) -> Result<(), RecordingFailure> {
        drop(self.file);
        if let Some(holder) = self.holder {
            let unshared = File::options().read(true).share_mode(0).open(&self.partial).expect("the partial opens");
            *holder.borrow_mut() = Some(unshared);
        }
        self.finish_fails.map_or(Ok(()), Err)
    }
}
