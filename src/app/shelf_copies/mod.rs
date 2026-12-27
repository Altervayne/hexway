//! Hexway's own copies of the files on the shelf that would not stay: those a
//! browser or an archive program leaves in a temporary folder and deletes. One
//! worker copies them into Hexway's folder beside `shelf.ini` and, once they
//! left the shelf for good, sends them to the Recycle Bin (`let_go`): a copy
//! may be the only one there is. Only what the shelf's own file, read afresh,
//! says left it goes, and only by the one Hexway that holds the folder's lock.
//! A file in the folder that nothing names stays: nothing says whose it is. A
//! quit gives the copies asked for before it a moment to finish; one that does
//! not is made at the next start, from the link the shelf still has.

// Submodules.
mod keep;
mod let_go;
#[cfg(test)]
mod loss_tests;
#[cfg(test)]
mod shelf_copies_tests;

// -- Std Imports --
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::request_worker::{OutcomeQueue, RequestWorker, ServeOrder, outcome_queue, take_outcomes};
use super::workers::WorkerSpawnError;
use crate::config::{ShelfCopiesLock, ShelfStore};
use crate::platform::{FileLook, HeldFile, Recycling, file_identity, recycle_file};
use keep::Rules;
use let_go::let_go;

pub(in crate::app) use keep::{Copied, LARGEST_COPY};
pub(in crate::app) use let_go::alike;

const WORKER_NAME: &str = "shelf-copies";
/// How long the copies asked for before a quit may still take, inside the time
/// a quit waits for a worker.
const FINISH_WITHIN: Duration = Duration::from_secs(1);

type SharedStore = Arc<Mutex<ShelfStore>>;

/// A file to copy.
#[derive(Debug)]
pub(in crate::app) struct ToKeep {
    /// The drop it came by: the answer says which.
    pub(in crate::app) number: u64,
    pub(in crate::app) path: PathBuf,
    /// It is read from here where it was held in time.
    pub(in crate::app) held: Option<HeldFile>,
    /// An earlier run left it to be copied: one Hexway does that.
    pub(in crate::app) resumed: bool,
}

/// What the worker is asked.
pub(in crate::app) enum CopyAsk {
    /// Copy a file, to a name no copy has or had in the store.
    Keep(ToKeep, SharedStore),
    /// Send those of these copies away that left the shelf kept in the store.
    LetGo(Vec<PathBuf>, SharedStore),
}

/// What came of it.
#[derive(Debug, PartialEq, Eq)]
pub(in crate::app) enum CopyAnswer {
    Kept(u64, Copied),
    /// These are gone from the folder.
    LetGo(Vec<PathBuf>),
}

/// Which file is at `path` now, as words: by its id where the disk keeps one,
/// and by its size and time.
pub(in crate::app) fn copy_mark(path: &Path) -> Option<String> {
    let FileLook::Found(file) = file_identity(path) else {
        return None;
    };
    let id = file.id.map_or_else(|| "none".to_owned(), |id| id.iter().map(|byte| format!("{byte:02x}")).collect());
    Some(format!("{:x}-{id}-{:x}-{:x}", file.volume, file.size, file.written))
}

fn in_small(path: &Path) -> String {
    path.to_string_lossy().to_lowercase()
}

/// When a quit was asked, once it was.
#[derive(Clone, Debug, Default)]
struct Quit(Arc<OnceLock<Instant>>);

impl Quit {
    fn is_asked(&self) -> bool {
        self.0.get().is_some()
    }

    /// Whether what the quit gives a copy is over.
    fn is_over(&self) -> bool {
        self.0.get().is_some_and(|asked| asked.elapsed() >= FINISH_WITHIN)
    }
}

/// The copies in one folder, and the right to send any away.
struct Copies<Recycle> {
    folder: PathBuf,
    lock: Option<ShelfCopiesLock>,
    /// Every path given in this run, in small letters.
    given: HashSet<String>,
    recycle: Recycle,
}

impl<Recycle: FnMut(&Path) -> Recycling> Copies<Recycle> {
    fn over(folder: PathBuf, recycle: Recycle) -> Copies<Recycle> {
        Copies { folder, lock: None, given: HashSet::new(), recycle }
    }

    fn serve(&mut self, ask: CopyAsk, quit: &Quit) -> CopyAnswer {
        // Held from the first copy on, so that no other Hexway sends away what
        // this one can still bring back.
        if self.lock.is_none() {
            self.lock = ShelfCopiesLock::take(&self.folder).ok();
            if self.lock.is_some() {
                keep::clear_partials(&self.folder);
            }
        }
        match ask {
            CopyAsk::Keep(file, _) if file.resumed && self.lock.is_none() => CopyAnswer::Kept(file.number, Copied::Gone),
            CopyAsk::Keep(file, store) => {
                let given = &self.given;
                let named = |path: &Path| given.contains(&in_small(path)) || store.lock().unwrap_or_else(PoisonError::into_inner).names_copy(path);
                let rules = Rules { largest: LARGEST_COPY, named: &named, over: &|| quit.is_over() };
                let copied = keep::keep(&self.folder, (&file.path, file.held), &rules);
                if let Copied::Kept(copy) = &copied {
                    self.given.insert(in_small(copy));
                }
                CopyAnswer::Kept(file.number, copied)
            }
            CopyAsk::LetGo(copies, _) if self.lock.is_none() || copies.is_empty() || quit.is_asked() => CopyAnswer::LetGo(Vec::new()),
            CopyAsk::LetGo(copies, store) => {
                let left = store.lock().unwrap_or_else(PoisonError::into_inner).copies_that_left(&copies);
                let gone = left.into_iter().filter(|copy| !quit.is_asked() && let_go(&self.folder, copy, &mut self.recycle));
                CopyAnswer::LetGo(gone.map(|copy| copy.path).collect())
            }
        }
    }
}

/// The running worker.
pub(in crate::app) struct ShelfCopier {
    worker: RequestWorker<CopyAsk>,
    answers: OutcomeQueue<CopyAnswer>,
    quit: Quit,
}

impl ShelfCopier {
    /// Start the worker over `folder`, in the single-threaded apartment the
    /// shell's file operation runs in; `notify` tells the UI thread an answer
    /// waits.
    pub(in crate::app) fn spawn(folder: PathBuf, notify: impl Fn() + Send + 'static) -> Result<ShelfCopier, WorkerSpawnError> {
        let (answers, quit) = (outcome_queue(), Quit::default());
        let (mut copies, asked) = (Copies::over(folder, recycle_file), quit.clone());
        let worker = RequestWorker::spawn(WORKER_NAME, ServeOrder::InOrderPromptly, Arc::clone(&answers), notify, move |ask, _| copies.serve(ask, &asked))?;
        Ok(ShelfCopier { worker, answers, quit })
    }

    /// Returns false when the worker has stopped.
    pub(in crate::app) fn ask(&self, ask: CopyAsk) -> bool {
        self.worker.request(ask)
    }

    /// Every answer waiting, oldest first.
    pub(in crate::app) fn answers(&self) -> Vec<CopyAnswer> {
        take_outcomes(&self.answers)
    }

    /// Ask the worker to stop once what it was asked is copied, or the moment
    /// a quit gives that is over, without waiting.
    pub(in crate::app) fn signal_stop(&self) {
        let _ = self.quit.0.set(Instant::now());
        self.worker.signal_stop_after_queue();
    }

    /// Wait for the worker until `deadline`. Returns whether it stopped.
    pub(in crate::app) fn finish_by(&mut self, deadline: Instant) -> bool {
        self.worker.finish_by(deadline)
    }
}
