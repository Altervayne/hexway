//! The restore record's folder, watched while a hold stands: the record
//! deleted, or its folder, wakes the UI thread, which writes it again at
//! once instead of at its next second. A watch that ended (the folder itself
//! deleted, a share gone) is armed once more for the hold; one that ends
//! again, or never starts, leaves the second's look at the record as the net.

// -- Std Imports --
use std::io;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

// -- Crate Imports --
use crate::platform::{FolderWatcher, WatchPurpose, WatchedChanges};

/// A running watch of the record's folder, and whether it ended on its own.
pub(in crate::app) struct RecordWatch {
    _watcher: FolderWatcher,
    ended: Arc<AtomicBool>,
}

impl RecordWatch {
    /// Watch `folder`, calling `wake` once the watch is armed, after each
    /// settled change, and when the watch ends on its own.
    pub(in crate::app) fn start(folder: &Path, wake: impl Fn() + Send + Clone + 'static) -> io::Result<RecordWatch> {
        let ended = Arc::new(AtomicBool::new(false));
        let on_end = (Arc::clone(&ended), wake.clone());
        let watcher = FolderWatcher::spawn(folder, WatchedChanges::Files, WatchPurpose::RestoreRecord, wake, move || {
            on_end.0.store(true, Ordering::Release);
            (on_end.1)();
        })?;
        Ok(RecordWatch { _watcher: watcher, ended })
    }

    fn has_ended(&self) -> bool {
        self.ended.load(Ordering::Acquire)
    }
}

/// The app's watch of the record's folder, at most one, and whether it was
/// armed once more after it ended.
#[derive(Default)]
pub(in crate::app) struct RecordWatchSide {
    watch: Option<RecordWatch>,
    rearmed: bool,
}

/// What an ended watch is followed by.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::app) enum EndStep {
    /// Armed once more.
    Rearm,
    /// Given up for this hold: the second's look is the net.
    FallBack,
}

impl RecordWatchSide {
    /// A watch for a new hold.
    pub(in crate::app) fn begin(&mut self, watch: Option<RecordWatch>) {
        *self = RecordWatchSide { watch, rearmed: false };
    }

    /// Stop watching, at every give-back.
    pub(in crate::app) fn stop(&mut self) {
        *self = RecordWatchSide::default();
    }

    /// Whether a watch runs that will wake for a deleted record; else the
    /// second's look writes it again.
    pub(in crate::app) fn listening(&self) -> bool {
        self.watch.as_ref().is_some_and(|watch| !watch.has_ended())
    }

    /// The step for a wake from the folder: `None` while the watch runs.
    pub(in crate::app) fn on_wake(&mut self) -> Option<EndStep> {
        if !self.watch.as_ref().is_some_and(RecordWatch::has_ended) {
            return None;
        }
        let step = after_end(self.rearmed);
        self.rearmed = true;
        if step == EndStep::FallBack {
            self.watch = None;
        }
        Some(step)
    }

    /// Keep the watch an arming made after an ended one.
    pub(in crate::app) fn rearmed(&mut self, watch: Option<RecordWatch>) {
        self.watch = watch;
    }
}

/// An ended watch is armed once more the first time, then given up.
pub(in crate::app) fn after_end(rearmed: bool) -> EndStep {
    if rearmed { EndStep::FallBack } else { EndStep::Rearm }
}

/// Whether the record is gone from where it was written.
pub(in crate::app) fn record_gone(record: &Path) -> bool {
    !record.exists()
}
