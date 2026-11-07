//! The stand-in recorder the run's tests drive: it writes a plain partial
//! file, plays the host's script of what each tick finds, and notes each
//! sample's time and length and the folder's file names at each write.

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
use super::record_run::RecordingEngine;
use super::record_run_harness::{TICK, Tick, names};
use crate::platform::{FrameNews, RecordingFailure};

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
}

/// Each block of sound's time, length and samples, as written.
pub(super) type SoundNotes = Rc<RefCell<Vec<(i64, i64, Vec<i16>)>>>;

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

    fn frame_age(&self) -> Option<i64> {
        None
    }

    fn has_sound(&self) -> bool {
        self.sound.is_some()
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
