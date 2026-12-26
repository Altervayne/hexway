//! A file dragged off the open card. The shell's own list for it is asked for
//! on a thread of its own, as a dead network drive answers late; the drag
//! begins once that is there, if the button is still held, and runs outside
//! every handler, as it pumps messages until it ends. The card may close, move
//! or go meanwhile: the drag holds nothing of it. Nothing here deletes a file.
//! What a drop did shows by a look at the disk, at once and again a little
//! later, as the program that took a file may still be moving it.

// -- Std Imports --
use std::path::{Path, PathBuf};
use std::sync::{Arc, PoisonError};
use std::thread;
use std::time::Duration;

// -- Crate Imports --
use super::super::AppState;
use super::receiving::LEFT_TIMER;
use crate::app::request_worker::{OutcomeQueue, outcome_queue, take_outcomes};
use crate::platform::{ComApartment, DragStop, SystemEvent, TimerId, WindowHandle, drag_file_out, file_id_list, is_network_path};

/// The second look after a drag: a one-shot timer on the notch.
const LOOK_TIMER: TimerId = TimerId(89);
const LOOK_WAIT: Duration = Duration::from_millis(2000);
/// The most threads that ask for a file's list at a time, of each place.
const MOST_ASKING: usize = 4;
/// The places of the threads' count: those that ask a disk, and those that ask
/// a network, which may not answer for a long time.
const PLACES: usize = 2;

/// What a thread found of the drag it asked for, by its number.
type FoundList = (u64, Result<Vec<u8>, u32>);

/// How far the drag of a file has come.
#[derive(Debug, Default)]
pub(super) enum DragStage {
    #[default]
    None,
    /// The shell is asked what the file is.
    Asked(PathBuf),
    Runs(PathBuf, DragStop),
}

/// The file being dragged off the shelf, if one is.
pub(super) struct DraggedFile {
    pub(super) stage: DragStage,
    number: u64,
    /// Held by each thread that still asks, by where it does.
    asking: [Arc<()>; PLACES],
    found: OutcomeQueue<FoundList>,
    /// The number of the drag that ended.
    ended: OutcomeQueue<u64>,
}

impl Default for DraggedFile {
    fn default() -> DraggedFile {
        DraggedFile { stage: DragStage::None, number: 0, asking: Default::default(), found: outcome_queue(), ended: outcome_queue() }
    }
}

impl DraggedFile {
    pub(super) fn is(&self, path: &Path) -> bool {
        matches!(&self.stage, DragStage::Asked(dragged) | DragStage::Runs(dragged, _) if dragged == path)
    }

    /// Begin the drag of `path`, on a `network` or not. Returns its number and
    /// what its thread holds while it asks, or `None` while another drag has not
    /// ended or too many threads still ask there: shares that do not answer
    /// never hold up a file on a disk.
    pub(super) fn ask(&mut self, path: PathBuf, network: bool) -> Option<(u64, Arc<()>)> {
        let asking = &self.asking[usize::from(network)];
        if !matches!(self.stage, DragStage::None) || Arc::strong_count(asking) > MOST_ASKING {
            return None;
        }
        let held = Arc::clone(asking);
        self.number += 1;
        self.stage = DragStage::Asked(path);
        Some((self.number, held))
    }

    /// Give up a drag that has not begun. Returns whether there was one.
    pub(super) fn forget(&mut self) -> bool {
        let asked = matches!(self.stage, DragStage::Asked(_));
        if asked {
            self.stage = DragStage::None;
        }
        asked
    }

    /// The list to drag with, once it is there: `answers` are taken, and only
    /// that of the drag still asked for counts. An error ends it.
    pub(super) fn next(&mut self, answers: Vec<FoundList>) -> Option<Result<Vec<u8>, u32>> {
        let DragStage::Asked(path) = &self.stage else {
            return None;
        };
        let (_, list) = answers.into_iter().find(|(number, _)| *number == self.number)?;
        self.stage = if list.is_ok() { DragStage::Runs(path.clone(), DragStop::default()) } else { DragStage::None };
        Some(list)
    }

    /// The drag `ended` is over. Returns whether it was the one that ran.
    pub(super) fn end(&mut self, ended: &[u64]) -> bool {
        let over = matches!(self.stage, DragStage::Runs(..)) && ended.contains(&self.number);
        if over {
            self.stage = DragStage::None;
        }
        over
    }
}

impl AppState {
    /// The file at `index` is dragged: ask the shell for it.
    pub(super) fn ask_to_drag(&mut self, index: usize) {
        let Some(path) = self.shelf.path_at(index) else {
            return;
        };
        let network = is_network_path(&path.to_string_lossy());
        let Some((number, held)) = self.shelf.dragged.ask(path.clone(), network) else {
            return;
        };
        let poster = self.host.handle().worker_poster();
        let found = Arc::clone(&self.shelf.dragged.found);
        let asking = thread::Builder::new().name("shelf-drag".to_owned()).spawn(move || {
            let _apartment = ComApartment::enter_single_threaded();
            let list = file_id_list(&path);
            drop(held);
            found.lock().unwrap_or_else(PoisonError::into_inner).push((number, list));
            let _ = poster.post_signal(SystemEvent::WorkResultsReady);
        });
        if let Err(error) = asking {
            self.shelf.dragged.forget();
            eprintln!("hexway: a file could not be dragged off the shelf: {error}");
        }
        self.show_shelf();
    }

    /// The button came up, or the pointer was taken away, before the drag
    /// began.
    pub(super) fn forget_shelf_drag(&mut self) {
        if self.shelf.dragged.forget() {
            self.show_shelf();
        }
    }

    /// End a drag off the shelf, begun or not, with nothing dropped.
    pub(in crate::app::state) fn stop_shelf_drag(&mut self) {
        if let DragStage::Runs(_, stop) = &self.shelf.dragged.stage {
            stop.ask();
        }
        self.forget_shelf_drag();
    }

    /// Take what the shell said of the file asked for, and the end of a drag.
    pub(super) fn drain_shelf_drag(&mut self) {
        let ended = take_outcomes(&self.shelf.dragged.ended);
        if self.shelf.dragged.end(&ended) {
            self.show_shelf();
            self.look_at_shelf();
            if let Some(instance) = &self.shelf.notch {
                let _ = instance.handle.start_interval_timer(LOOK_TIMER, LOOK_WAIT);
                // The drag kept the pointer: the card it left closes now.
                instance.handle.hear_leave();
            }
        }
        let answers = take_outcomes(&self.shelf.dragged.found);
        match self.shelf.dragged.next(answers) {
            Some(Ok(list)) => self.run_shelf_drag(list),
            Some(Err(code)) => {
                eprintln!("hexway: a file could not be dragged off the shelf (hresult 0x{code:08X})");
                self.show_shelf();
                self.look_at_shelf();
            }
            None => {}
        }
    }

    /// Drag the file of `list` until it is dropped or given up.
    fn run_shelf_drag(&mut self, list: Vec<u8>) {
        let DragStage::Runs(_, stop) = &self.shelf.dragged.stage else {
            return;
        };
        let (stop, number, ended) = (stop.clone(), self.shelf.dragged.number, Arc::clone(&self.shelf.dragged.ended));
        let poster = self.host.handle().worker_poster();
        let scheduled = self.host.handle().run_outside_handler(move || {
            drag_file_out(&list, &stop);
            ended.lock().unwrap_or_else(PoisonError::into_inner).push(number);
            let _ = poster.post_signal(SystemEvent::WorkResultsReady);
        });
        if let Err(error) = scheduled {
            self.shelf.dragged.stage = DragStage::None;
            eprintln!("hexway: a file could not be dragged off the shelf: {error}");
            self.show_shelf();
        }
    }

    /// Whether a drag off the shelf runs.
    pub(super) fn shelf_drag_runs(&self) -> bool {
        matches!(self.shelf.dragged.stage, DragStage::Runs(..))
    }

    /// Returns whether `timer` was one of a drag's.
    pub(super) fn on_shelf_drag_timer(&mut self, window: WindowHandle, timer: TimerId) -> bool {
        match timer {
            LEFT_TIMER => self.close_left_card(),
            LOOK_TIMER => {
                window.stop_timer(LOOK_TIMER);
                self.look_at_shelf();
            }
            _ => return false,
        }
        true
    }
}
