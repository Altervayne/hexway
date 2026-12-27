//! The shelf's changes on their way into its file. Each shows at once; what
//! came of its save, and whatever else the file held, comes back through the
//! work-results signal. The record that shows follows the file once no change
//! is still on its way, and one that could not be saved is said on the card.

// -- Std Imports --
use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError};

// -- Crate Imports --
use super::super::AppState;
use super::content::{Notice, clock_now};
use crate::app::request_worker::{OutcomeQueue, outcome_queue, take_outcomes};
use crate::app::settings_writer::change_shelf;
use crate::app::settings_writer::shelf_save::ShelfSaved;
use crate::app::shelf_copies::copy_mark;
use crate::config::{ShelfChange, ShelfRecord, ShelfStore, Taken};
use crate::platform::SystemEvent;

/// The record that shows, and the store the writer changes after it.
pub(super) struct Kept {
    pub(super) record: ShelfRecord,
    pub(super) store: Arc<Mutex<ShelfStore>>,
    /// The file was there and could not be read, as last heard.
    pub(super) unread: bool,
    /// How many changes the writer has not answered for yet.
    sent: usize,
    answers: OutcomeQueue<ShelfSaved>,
}

/// What the answers for some changes ask for.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Heard {
    /// The file held more than was shown, and that shows now.
    pub(super) found: bool,
    pub(super) notice: Option<Notice>,
    /// Whether the file could be read is not as it was.
    pub(super) turned: bool,
    /// Everything is in the file.
    pub(super) saved: bool,
}

impl Kept {
    pub(super) fn open(path: Option<PathBuf>) -> Kept {
        let (store, fault) = ShelfStore::open(path);
        if let Some(fault) = &fault {
            eprintln!("hexway: the shelf's file could not be read, and is read again when the shelf opens or changes: {fault}");
        }
        Kept { record: store.record(), store: Arc::new(Mutex::new(store.marking(copy_mark))), unread: fault.is_some(), sent: 0, answers: outcome_queue() }
    }

    /// Whether a change is still on its way into the file.
    pub(super) fn is_sending(&self) -> bool {
        self.sent > 0
    }

    /// Make `change`, if there is one, to the record that shows, and count it
    /// as sent.
    pub(super) fn send(&mut self, change: Option<&ShelfChange>) -> Taken {
        self.sent += 1;
        change.map(|change| change.apply(&mut self.record)).unwrap_or_default()
    }

    /// Take `answers`, the oldest first. The record is followed only once no
    /// later change of the person's is still to come into it.
    pub(super) fn hear(&mut self, answers: Vec<ShelfSaved>) -> Option<Heard> {
        self.sent = self.sent.saturating_sub(answers.len());
        let last = answers.into_iter().last()?;
        let found = self.sent == 0 && self.record != last.record;
        if found {
            self.record = last.record;
        }
        let turned = std::mem::replace(&mut self.unread, last.unread) != last.unread;
        let notice = if last.waits { Some(Notice::NotSaved) } else { Notice::of(last.taken).filter(|_| found) };
        Some(Heard { found, notice, turned, saved: !last.waits })
    }
}

impl AppState {
    /// Make `change` to the shelf, at once to the record that shows, and by
    /// the writer to its file. The card is the caller's to draw again.
    pub(super) fn change_shelf(&mut self, change: ShelfChange) -> Taken {
        self.send_to_shelf(Some(change))
    }

    /// Have the writer read the shelf's file again when it could not be read
    /// before.
    pub(super) fn read_shelf_again(&mut self) {
        if self.shelf.kept().unread {
            self.send_to_shelf(None);
        }
    }

    fn send_to_shelf(&mut self, change: Option<ShelfChange>) -> Taken {
        let poster = self.host.handle().worker_poster();
        let kept = self.shelf.kept();
        let taken = kept.send(change.as_ref());
        let (store, answers) = (Arc::clone(&kept.store), Arc::clone(&kept.answers));
        let told = move |saved| {
            answers.lock().unwrap_or_else(PoisonError::into_inner).push(saved);
            let _ = poster.post_signal(SystemEvent::WorkResultsReady);
        };
        change_shelf(self.workers.settings_writer.as_ref(), store, change, Box::new(told));
        taken
    }

    /// Put `paths` first on the shelf, as the person asked. Returns how many it
    /// keeps.
    pub(super) fn put_on_shelf(&mut self, paths: Vec<PathBuf>) -> usize {
        if paths.is_empty() {
            return 0;
        }
        let taken = self.change_shelf(ShelfChange::Put { paths, now: clock_now().0 });
        self.shelf.end_undo();
        self.shelf.notice = Notice::of(taken);
        if let Some(instance) = self.shelf.notch.as_mut() {
            instance.notch.show_first();
        }
        self.show_shelf();
        self.look_at_shelf();
        taken.kept
    }

    /// Take the links to `paths` off the shelf, and offer to undo it.
    pub(super) fn take_off_shelf(&mut self, paths: Vec<PathBuf>, notice: Notice) {
        self.shelf.end_undo();
        self.shelf.taken_off = Some(self.shelf.kept().record.links_to(&paths));
        self.shelf.copying.take_off(&paths);
        self.shelf.notice = Some(notice);
        self.change_shelf(ShelfChange::Remove(paths));
        self.show_shelf();
    }

    /// Put back what was taken off last.
    pub(super) fn undo_on_shelf(&mut self) {
        let Some(links) = self.shelf.taken_off.take() else {
            return;
        };
        self.shelf.notice = None;
        self.shelf.copying.put_back();
        self.change_shelf(ShelfChange::PutBack(links));
        self.show_shelf();
        self.look_at_shelf();
    }

    /// Take what the writer says became of the shelf's changes.
    pub(super) fn drain_shelf_saves(&mut self) {
        let Some(kept) = self.shelf.kept.as_mut() else {
            return;
        };
        let Some(heard) = kept.hear(take_outcomes(&kept.answers)) else {
            return;
        };
        let said = self.shelf.notice;
        if heard.notice.is_some() {
            self.shelf.notice = heard.notice;
        } else if heard.saved && said == Some(Notice::NotSaved) {
            self.shelf.notice = None;
        }
        if heard.found || heard.turned || self.shelf.notice != said {
            self.show_shelf();
        }
        if heard.found {
            self.look_at_shelf();
        }
        self.clear_away_copies();
        self.sweep_shelf_copies();
    }
}
