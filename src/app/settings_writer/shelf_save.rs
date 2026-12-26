//! One change of the shelf on its way into its file: tried a few times, since
//! an editor or a scanner can hold the file for a moment, and once alone, with
//! no pause, when the writer is stopping, so that every change still queued
//! has its turn before the process ends. What came of it is told to who asked;
//! a change that could not be saved stays with the store for its next save.

// -- Std Imports --
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;

// -- Crate Imports --
use super::writer_loop::{SAVE_ATTEMPTS, SAVE_RETRY_PAUSE};
use crate::config::{ShelfChange, ShelfRecord, ShelfStore, Taken};

/// What came of a change of the shelf.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShelfSaved {
    /// What is on the shelf now, whatever else was found in its file.
    pub record: ShelfRecord,
    /// What the change did.
    pub taken: Taken,
    /// It, or one before it, still waits to be saved.
    pub waits: bool,
    /// The file is there and still cannot be read.
    pub unread: bool,
}

/// Who hears what came of a change.
pub type TellShelf = Box<dyn FnOnce(ShelfSaved) + Send>;

/// A change to make to the shelf kept in `store`, and to save; with none, its
/// file is read again if it could not be, and what waits is saved.
pub struct ShelfSave {
    pub(super) store: Arc<Mutex<ShelfStore>>,
    pub(super) change: Option<ShelfChange>,
    /// Whether the writer is stopping.
    pub(super) stopping: Arc<AtomicBool>,
    pub(super) told: TellShelf,
}

impl ShelfSave {
    /// Make the change and save it. Returns the store when the change still
    /// waits in it.
    pub(super) fn run(self) -> Option<Arc<Mutex<ShelfStore>>> {
        let mut store = self.store.lock().unwrap_or_else(PoisonError::into_inner);
        let mut outcome = match self.change {
            Some(change) => store.change(change),
            None => store.save_waiting(),
        };
        for _ in 1..SAVE_ATTEMPTS {
            if outcome.is_ok() || self.stopping.load(Ordering::SeqCst) {
                break;
            }
            thread::sleep(SAVE_RETRY_PAUSE);
            outcome = store.save_waiting();
        }
        if let Err(error) = &outcome {
            eprintln!("hexway: shelf.ini could not be read or saved ({error}); it is tried again when the shelf opens or changes");
        }
        let waits = store.waits();
        (self.told)(ShelfSaved { record: store.record(), taken: outcome.unwrap_or_default(), waits, unread: store.is_unread() });
        drop(store);
        waits.then_some(self.store)
    }

    /// Try the change once, with no writer to hand it to.
    pub(super) fn run_alone(self) {
        self.stopping.store(true, Ordering::SeqCst);
        self.run();
    }
}

/// Try once more, as the writer ends, the changes that still wait in `store`.
pub(super) fn save_last(store: &Mutex<ShelfStore>) {
    if let Err(error) = store.lock().unwrap_or_else(PoisonError::into_inner).save_waiting() {
        eprintln!("hexway: shelf.ini was not saved ({error}); the shelf's last changes are lost");
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::super::WriterCommand;
    use super::super::writer_loop::{DEBOUNCE, SAVE_RETRY_PAUSE, write_until_stopped};
    use super::{ShelfSave, ShelfSaved, save_last};
    use crate::config::scratch::ScratchDirectory;
    use crate::config::{ShelfChange, ShelfStore};
    use std::os::windows::fs::OpenOptionsExt;
    use std::path::{Path, PathBuf};
    use std::sync::atomic::AtomicBool;
    use std::sync::mpsc::{Receiver, channel};
    use std::sync::{Arc, Mutex};
    use std::time::Instant;

    const GOOD: &[u8] = b"[item.1]\r\nkind = file\r\npath = C:\\old.txt\r\n";

    fn held(path: &Path) -> std::fs::File {
        std::fs::OpenOptions::new().read(true).write(true).share_mode(0).open(path).expect("held")
    }

    fn count(path: &Path) -> usize {
        ShelfStore::open(Some(path.to_path_buf())).0.record().files().count()
    }

    /// Links to `names`, one change each, for the shelf at `path`.
    fn saves(path: &Path, names: &[&str], stopping: bool) -> (Vec<ShelfSave>, Receiver<ShelfSaved>) {
        let store = Arc::new(Mutex::new(ShelfStore::open(Some(path.to_path_buf())).0));
        let (tell, told) = channel();
        let save = |name: &&str| {
            let tell = tell.clone();
            ShelfSave {
                store: Arc::clone(&store),
                change: Some(ShelfChange::Put { paths: vec![PathBuf::from(format!("C:\\{name}"))], now: 7 }),
                stopping: Arc::new(AtomicBool::new(stopping)),
                told: Box::new(move |saved| tell.send(saved).expect("heard")),
            }
        };
        (names.iter().map(save).collect(), told)
    }

    #[test]
    fn a_stopping_writer_tries_each_queued_change_once_with_no_pause() {
        let folder = ScratchDirectory::new("shelf_stopping");
        let path = folder.write("shelf.ini", GOOD);
        let (saves, told) = saves(&path, &["a", "b", "c", "d", "e", "f"], true);
        let (commands, queue) = channel();
        for save in saves {
            commands.send(WriterCommand::Shelf(save)).expect("queued");
        }
        commands.send(WriterCommand::Stop).expect("queued");
        let holder = held(&path);
        let began = Instant::now();
        write_until_stopped(&queue, DEBOUNCE, |_| {}, |_| {});
        assert!(began.elapsed() < SAVE_RETRY_PAUSE * 4, "{:?} where pauses would take twelve", began.elapsed());
        let told: Vec<ShelfSaved> = told.try_iter().collect();
        assert!(told.len() == 6 && told.iter().all(|saved| saved.waits));
        assert_eq!(told[5].record.files().count(), 7, "all of them are on the shelf that shows");
        drop(holder);
        assert_eq!(std::fs::read(&path).expect("read"), GOOD);
    }

    #[test]
    fn changes_a_held_file_refused_go_in_with_the_next_or_as_the_writer_ends() {
        let folder = ScratchDirectory::new("shelf_queue");
        let path = folder.write("shelf.ini", GOOD);
        let (mut saves, told) = saves(&path, &["a", "b", "c", "d"], true);
        let last = saves.pop().expect("four");
        let holder = held(&path);
        let third = saves.pop().expect("three");
        assert!(saves.into_iter().all(|save| save.run().is_some()));
        drop(holder);
        assert!(third.run().is_none());
        assert_eq!(count(&path), 4);
        let holder = held(&path);
        let waiting = last.run().expect("held again");
        drop(holder);
        save_last(&waiting);
        assert_eq!(count(&path), 5);
        let taken: Vec<(usize, bool)> = told.try_iter().map(|saved| (saved.taken.kept, saved.waits)).collect();
        assert_eq!(taken, [(0, true), (0, true), (1, false), (0, true)]);
    }

    #[test]
    fn a_file_held_at_the_start_is_read_again_with_nothing_to_save_and_is_not_written() {
        let folder = ScratchDirectory::new("shelf_read_again");
        let path = folder.write("shelf.ini", GOOD);
        let holder = held(&path);
        let (mut saves, told) = saves(&path, &["a", "b"], true);
        for save in &mut saves {
            save.change = None;
        }
        let still = saves.remove(0);
        assert!(still.run().is_none(), "nothing waits");
        drop(holder);
        assert!(saves.remove(0).run().is_none());
        let told: Vec<_> = told.try_iter().map(|saved| (saved.record.files().count(), saved.waits, saved.unread)).collect();
        assert_eq!(told, [(0, false, true), (1, false, false)]);
        assert_eq!(std::fs::read(&path).expect("read"), GOOD);
    }

    #[test]
    fn a_file_held_for_a_moment_is_waited_for() {
        let folder = ScratchDirectory::new("shelf_moment");
        let path = folder.write("shelf.ini", GOOD);
        let (mut saves, _told) = saves(&path, &["a"], false);
        let holder = held(&path);
        let letting_go = std::thread::spawn(move || {
            std::thread::sleep(SAVE_RETRY_PAUSE / 2);
            drop(holder);
        });
        assert!(saves.remove(0).run().is_none());
        letting_go.join().expect("ended");
        assert_eq!(count(&path), 2);
    }
}
