//! Files that would not stay where they were dropped from: each drop of one
//! in a temporary folder is copied into Hexway's own (`shelf_copies`), and the
//! shelf, or the undo that would bring it back, links to its copy once it is
//! there. The person taking it off alone makes a copy leave. One that left for
//! good, once no undo brings it back, goes to the Recycle Bin, asked for only
//! while the shelf's file says all that the shelf that shows does. What an
//! earlier run left to copy or to clear away is seen to at the start.

// -- Std Imports --
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;

// -- Crate Imports --
use super::super::AppState;
use super::content::Notice;
use crate::app::shelf_copies::{Copied, CopyAnswer, CopyAsk, ShelfCopier, ToKeep, alike};
use crate::config::{ShelfChange, TakenOff, default_shelf_copies_folder};
use crate::platform::{HeldFile, SystemEvent, any_lies_in, temporary_folders};

/// Where the link to a file being copied is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Place {
    Shelf,
    /// Taken off, which can still be undone.
    Undo,
    /// Taken off for good.
    Gone,
}

/// One drop of a file, being copied.
#[derive(Debug)]
struct Going {
    number: u64,
    path: PathBuf,
    place: Place,
    /// An earlier run left it: no one waits to hear of it.
    resumed: bool,
}

/// The shelf's copies on their way in and out.
#[derive(Debug, Default)]
pub(super) struct Copying {
    going: Vec<Going>,
    /// The drops there were in this run.
    drops: u64,
    /// The copies that left the shelf for good and are still in the folder.
    leaving: Vec<PathBuf>,
    /// What an earlier run left was seen to.
    swept: bool,
    /// The files no copy was kept of that the card has not said yet, for each
    /// reason.
    failed: usize,
    too_large: usize,
    folders: usize,
}

impl Copying {
    /// Whether the file at `path` is being copied: its program may have
    /// deleted it already, which says nothing of the slot.
    pub(super) fn is(&self, path: &Path) -> bool {
        self.going.iter().any(|going| alike(&going.path, path))
    }

    /// Those of `paths`, just put on the shelf, that lie in one of `folders`:
    /// each is being copied now, by its number, whatever else of its path is.
    pub(super) fn begin(&mut self, paths: Vec<PathBuf>, folders: &[PathBuf], resumed: bool) -> Vec<(u64, PathBuf)> {
        let theirs = paths.into_iter().filter(|path| any_lies_in(std::slice::from_ref(path), folders));
        let new: Vec<(u64, PathBuf)> = (self.drops + 1..).zip(theirs).collect();
        self.drops += new.len() as u64;
        self.going.extend(new.iter().map(|(number, path)| Going { number: *number, path: path.clone(), place: Place::Shelf, resumed }));
        new
    }

    fn move_all(&mut self, from: Place, to: Place, paths: Option<&[PathBuf]>) {
        let moving = self.going.iter_mut().filter(|going| going.place == from && paths.is_none_or(|paths| paths.iter().any(|path| alike(path, &going.path))));
        moving.for_each(|going| going.place = to);
    }

    /// The links to `paths` were taken off, which can be undone.
    pub(super) fn take_off(&mut self, paths: &[PathBuf]) {
        self.move_all(Place::Shelf, Place::Undo, Some(paths));
    }

    /// What was taken off is on the shelf again.
    pub(super) fn put_back(&mut self) {
        self.move_all(Place::Undo, Place::Shelf, None);
    }

    /// Nothing brings `links` back any more.
    pub(super) fn let_go(&mut self, links: Option<TakenOff>) {
        self.move_all(Place::Undo, Place::Gone, None);
        self.leaving.extend(links.iter().flat_map(TakenOff::own_copies).map(Path::to_path_buf));
    }

    /// The drop `number` was copied to `copy`: what that changes on the shelf.
    /// In the `undo` that would bring its file back the copy stands for it.
    pub(super) fn settle(&mut self, number: u64, copy: PathBuf, undo: Option<&mut TakenOff>) -> Option<ShelfChange> {
        let Going { path: from, place, .. } = self.end(number)?;
        let again = self.going.iter().any(|other| alike(&other.path, &from) && other.place == place);
        match place {
            Place::Shelf => return Some(ShelfChange::LinkCopy { from, copy, again }),
            Place::Undo => undo.into_iter().for_each(|links| links.link_copy(&from, &copy, again)),
            Place::Gone => self.leaving.push(copy.clone()),
        }
        Some(ShelfChange::LeaveCopy(copy))
    }

    fn end(&mut self, number: u64) -> Option<Going> {
        let at = self.going.iter().position(|going| going.number == number)?;
        Some(self.going.remove(at))
    }

    /// No copy of the drop `number` was kept, for what `copied` says: the card
    /// says so of each the person dropped and did not take off again.
    pub(super) fn fail(&mut self, number: u64, copied: &Copied) {
        if self.end(number).is_some_and(|going| !going.resumed && going.place == Place::Shelf) {
            *match copied {
                Copied::TooLarge => &mut self.too_large,
                Copied::Folder => &mut self.folders,
                _ => &mut self.failed,
            } += 1;
        }
    }

    /// What the card is still to say of files no copy was kept of.
    pub(super) fn notice(&self) -> Option<Notice> {
        match (self.failed, self.too_large, self.folders) {
            (failed @ 1.., _, _) => Some(Notice::NotCopied(failed)),
            (_, 1.., _) => Some(Notice::TooLarge),
            (_, _, 1..) => Some(Notice::Temporary),
            _ => None,
        }
    }

    /// The card said `notice`, and closed.
    pub(super) fn said(&mut self, notice: Notice) {
        match notice {
            Notice::NotCopied(_) => self.failed = 0,
            Notice::TooLarge => self.too_large = 0,
            Notice::Temporary => self.folders = 0,
            _ => {}
        }
    }

    /// The copies to send away now: none while a change of the shelf is still
    /// `on_its_way` into its file.
    pub(super) fn ready(&mut self, on_its_way: bool) -> Vec<PathBuf> {
        if on_its_way { Vec::new() } else { std::mem::take(&mut self.leaving) }
    }
}

impl AppState {
    /// Copy those of the first `kept` files on the shelf that lie where their
    /// programs delete them, from the handles in `held` where there is one.
    pub(super) fn copy_temporary_files(&mut self, kept: usize, held: Vec<HeldFile>) {
        let paths = self.shelf.first_paths(kept);
        self.copy_those_that_go(paths, held, false);
    }

    fn copy_those_that_go(&mut self, paths: Vec<PathBuf>, mut held: Vec<HeldFile>, resumed: bool) {
        let mut unasked = false;
        for (number, path) in self.shelf.copying.begin(paths, &temporary_folders(), resumed) {
            let held = held.iter().position(|held| held.path == path).map(|at| held.swap_remove(at));
            let store = Arc::clone(&self.shelf.kept().store);
            if !self.ask_shelf_copier(CopyAsk::Keep(ToKeep { number, path, held, resumed }, store)) {
                self.shelf.copying.fail(number, &Copied::Failed);
                unasked = true;
            }
        }
        if unasked {
            self.show_shelf();
        }
    }

    /// Hand `ask` to the worker, started when there is none. Returns whether
    /// it will be answered.
    fn ask_shelf_copier(&mut self, ask: CopyAsk) -> bool {
        if self.workers.shelf_copies.is_none() {
            let Some(folder) = default_shelf_copies_folder() else {
                return false;
            };
            let poster = self.host.handle().worker_poster();
            let notify = move || {
                let _ = poster.post_signal(SystemEvent::WorkResultsReady);
            };
            match ShelfCopier::spawn(folder, notify) {
                Ok(copier) => self.workers.shelf_copies = Some(copier),
                Err(error) => {
                    eprintln!("hexway: files on the shelf are not copied: {error}");
                    return false;
                }
            }
        }
        self.workers.shelf_copies.as_ref().is_some_and(|copier| copier.ask(ask))
    }

    /// Take what became of the shelf's copies.
    pub(super) fn drain_shelf_copies(&mut self) {
        let going = self.shelf.copying.going.len();
        let change = self.settle_shelf_copies();
        let linked = change.is_some();
        if let Some(change) = change {
            self.change_shelf(change);
        }
        if linked || self.shelf.copying.going.len() != going {
            // Whatever became of a file itself shows again.
            self.show_shelf();
            self.look_at_shelf();
        }
    }

    /// What the copies answered for change on the shelf, as one change.
    fn settle_shelf_copies(&mut self) -> Option<ShelfChange> {
        let answers = self.workers.shelf_copies.as_ref().map(ShelfCopier::answers).unwrap_or_default();
        let mut changes = Vec::new();
        for answer in answers {
            let shelf = &mut self.shelf;
            match answer {
                CopyAnswer::Kept(number, Copied::Kept(copy)) => changes.extend(shelf.copying.settle(number, copy, shelf.taken_off.as_mut())),
                CopyAnswer::Kept(number, copied) => shelf.copying.fail(number, &copied),
                CopyAnswer::LetGo(gone) if gone.is_empty() => {}
                CopyAnswer::LetGo(gone) => changes.push(ShelfChange::Forget(gone)),
            }
        }
        (!changes.is_empty()).then_some(ShelfChange::Several(changes))
    }

    /// The workers have stopped, the shelf's writer too: link what they still
    /// copied, in one save and none past `deadline`. What is not linked then
    /// is copied again at the next start.
    pub(in crate::app::state) fn link_last_copies(&mut self, deadline: Instant) {
        if Instant::now() >= deadline {
            return;
        }
        if let Some(change) = self.settle_shelf_copies() {
            self.change_shelf(change);
        }
    }

    /// Send away the copies that left the shelf for good, once its file says
    /// that they did.
    pub(super) fn clear_away_copies(&mut self) {
        let on_its_way = self.shelf.kept().is_sending();
        let copies = self.shelf.copying.ready(on_its_way);
        if !copies.is_empty() {
            self.ask_to_let_go(copies);
        }
    }

    fn ask_to_let_go(&mut self, copies: Vec<PathBuf>) {
        let store = Arc::clone(&self.shelf.kept().store);
        self.ask_shelf_copier(CopyAsk::LetGo(copies, store));
    }

    /// Once a run, and once the shelf's file is read, see to what an earlier
    /// run left: the copies still to be cleared away, and the links to files
    /// that go and were not copied yet. With a copy on the shelf or gone from
    /// it, this Hexway is the one that clears them away.
    pub(super) fn sweep_shelf_copies(&mut self) {
        if self.shelf.kept().unread || std::mem::replace(&mut self.shelf.copying.swept, true) {
            return;
        }
        let record = &self.shelf.kept().record;
        let left: Vec<PathBuf> = record.left_copies().map(|copy| copy.path.clone()).collect();
        if !left.is_empty() || record.files().any(|file| file.own_copy) {
            self.ask_to_let_go(left);
        }
        // Those dropped before the file could be read are on their way already.
        let paths: Vec<PathBuf> = self.shelf.paths().into_iter().filter(|path| !self.shelf.copying.is(path)).collect();
        self.copy_those_that_go(paths, Vec::new(), true);
    }
}
