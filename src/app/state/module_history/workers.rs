//! The history's workers as a program waits on them or ends: the work a
//! module's own program stays open for (a file on its way to the Recycle
//! Bin, a still or kept text being read for the clipboard), and the stop
//! every worker shares as the history drops. Each wait ends with the answer,
//! with the worker's own end, or at `WORK_CAP`, so none holds the program
//! for good.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::ModuleHistoryApp;
use crate::app::module_history::{FileRecycler, StillReader};
use crate::app::standalone::Awaited;

impl ModuleHistoryApp {
    /// The Recycle Bin requests not answered yet, then the copy under way.
    pub(in crate::app::state) fn work_awaited(&self) -> [Awaited; 2] {
        let recycling = Awaited {
            asked: self.recycles_asked.front().copied(),
            worker_ended: self.recycler.as_ref().is_none_or(FileRecycler::has_ended),
        };
        // A still's copy holds the slot from its read to the clipboard's answer.
        let copying = Awaited {
            asked: self.still_key.and(self.copy_asked),
            worker_ended: self.stills.as_ref().is_none_or(StillReader::has_ended),
        };
        [recycling, copying]
    }

    /// Stop every worker of the history against one `deadline`: each is told
    /// first (a removal held is already with the writer), then each is waited
    /// for, the writer first, so a worker with nothing to do is joined, never
    /// let go. The workers that missed the deadline, by name.
    pub(super) fn stop_workers(&mut self, deadline: Instant) -> Vec<&'static str> {
        if let Some(writer) = &self.writer {
            writer.signal_stop();
        }
        if let Some(reader) = &self.reader {
            reader.signal_stop();
        }
        self.thumbs.signal_stop();
        if let Some(stills) = &self.stills {
            stills.signal_stop();
        }
        if let Some(recycler) = &self.recycler {
            recycler.signal_stop();
        }
        let mut missed = Vec::new();
        let mut waited = |stopped: bool, name: &'static str| {
            if !stopped {
                missed.push(name);
            }
        };
        if let Some(writer) = self.writer.as_mut() {
            waited(writer.finish_by(deadline), "writer");
        }
        if let Some(reader) = self.reader.as_mut() {
            waited(reader.finish_by(deadline), "reader");
        }
        waited(self.thumbs.finish_by(deadline), "thumbnails");
        if let Some(stills) = self.stills.as_mut() {
            waited(stills.finish_by(deadline), "copy");
        }
        if let Some(recycler) = self.recycler.as_mut() {
            waited(recycler.finish_by(deadline), "recycle");
        }
        missed
    }
}
