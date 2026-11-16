//! The modules' history reader: one worker thread that reads the stores
//! back for the UI thread, so no read, stat or file probe of the history
//! ever runs there. Nothing watches the folders: each request stats every
//! store (its `history.ini`, its spool folder) and Hexpick's
//! `history.ini`, and re-reads only what changed since the last request,
//! the stamp taken before the read so a write in between shows next time.
//! The merged list is sent only when something changed. Only the files of
//! the entries the request names (those on screen) are probed, a share
//! never; a file found at a new place (moved, or moved and then edited) is
//! reported once per place, with the facts to write as they were kept, for
//! the writer to point its entry there, and the next read finds the entry
//! there. A store that cannot be read keeps showing what it last read and
//! is tried again at a later request (`store_gate`). No message names a
//! path.

// -- Std Imports --
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

// -- Crate Imports --
use super::feed::{FeedItem, merged};
use super::file_probe::probe_file;
use super::store_gate::{StoreGate, StoreSeen};
use super::writer::StoreFolders;
use crate::app::request_worker::{OutcomeQueue, RequestWorker, ServeOrder, outcome_queue, take_outcomes};
use crate::app::workers::WorkerSpawnError;
use crate::config::ColourBook;
use crate::config::module_history::{
    EntryBody, EntryId, FileReference, FileSighting, FileState, HistoryEntry, HistoryModule, file_state,
};
use crate::platform::{DriveKind, drive_kind};

const WORKER_NAME: &str = "modules-history-reader";
const MODULES: [HistoryModule; 2] = [HistoryModule::Hexsnap, HistoryModule::Hexspan];

/// What the reader reads: the two stores, and Hexpick's `history.ini` when
/// it has a place.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::app) struct ReadSources {
    pub(in crate::app) stores: StoreFolders,
    pub(in crate::app) colours: Option<PathBuf>,
}

/// How the reader reads the time and looks at a file.
#[derive(Clone, Copy)]
pub(in crate::app) struct ReaderHands {
    pub(in crate::app) clock: fn() -> SystemTime,
    pub(in crate::app) probe: fn(&FileReference) -> FileSighting,
}

impl ReaderHands {
    pub(in crate::app) const SYSTEM: ReaderHands = ReaderHands { clock: SystemTime::now, probe: probe_file };
}

/// One request: read what changed, and check the files of `shown`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::app) struct ReadRequest {
    /// The entries on screen; no other entry's file is looked at.
    pub(in crate::app) shown: Vec<EntryId>,
    /// How many colours Hexpick's history keeps.
    pub(in crate::app) colour_size: u32,
}

/// What one request found.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::app) struct ReadAnswer {
    /// The whole history, newest first; `None` when nothing changed since
    /// the last answer.
    pub(in crate::app) feed: Option<Arc<[FeedItem]>>,
    /// The state of each shown entry's file; an entry with no file has none.
    pub(in crate::app) states: Vec<(EntryId, FileState)>,
    /// Those of them whose file is on a fixed disk, from its letter alone.
    pub(in crate::app) fixed: Vec<EntryId>,
    /// The bytes Hexsnap's clipboard-only images take.
    pub(in crate::app) payload_bytes: u64,
    /// Entries whose file was found at a new place, each with its file as
    /// it is to be written: once per place.
    pub(in crate::app) moved: Vec<(EntryId, FileReference)>,
}

/// The reader's side of the thread.
pub(in crate::app) struct HistoryReader {
    sources: ReadSources,
    hands: ReaderHands,
    /// Each store's reads, so only a changed store is read again.
    gates: [StoreGate; 2],
    /// The colour history's size at the last read.
    colour_size: Option<u32>,
    /// Each store's entries as last read, within its cap, newest first.
    entries: [Vec<HistoryEntry>; 2],
    colours: ColourBook,
    /// The last place each entry was reported moved to, so each move is
    /// written once; forgotten when Hexsnap's store is read again, which
    /// then holds the move or, if its write failed, has it written again.
    moves_sent: Vec<(EntryId, PathBuf)>,
}

impl HistoryReader {
    pub(in crate::app) fn new(sources: ReadSources, hands: ReaderHands) -> HistoryReader {
        HistoryReader {
            sources,
            hands,
            gates: Default::default(),
            colour_size: None,
            entries: Default::default(),
            colours: ColourBook::default(),
            moves_sent: Vec::new(),
        }
    }

    /// Answer `request`.
    pub(in crate::app) fn serve(&mut self, request: &ReadRequest) -> ReadAnswer {
        let clock = (self.hands.clock)();
        let now = self.seconds();
        let mut changed = false;
        for (index, module) in MODULES.into_iter().enumerate() {
            let folder = self.folder(module).to_owned();
            let seen = StoreSeen::of(&folder);
            let Some(entries) = self.gates[index].read(module, &folder, seen, (clock, now)) else {
                continue;
            };
            self.entries[index] = entries;
            if module == HistoryModule::Hexsnap {
                self.moves_sent.clear();
            }
            changed = true;
        }
        changed |= self.read_colours(request.colour_size, now);
        let feed = changed.then(|| self.feed());
        let checked = self.check(&request.shown);
        let moved = self.new_moves(&checked);
        let on_fixed = |file: &FileReference| file.path.to_str().is_some_and(|path| drive_kind(path) == DriveKind::Fixed);
        let fixed = checked.iter().filter(|(_, file, _)| on_fixed(file)).map(|(id, ..)| id.clone()).collect();
        let states = checked.into_iter().map(|(id, _, state)| (id, state)).collect();
        ReadAnswer { feed, states, fixed, payload_bytes: self.payload_bytes(), moved }
    }

    fn folder(&self, module: HistoryModule) -> &Path {
        match module {
            HistoryModule::Hexsnap => &self.sources.stores.hexsnap,
            HistoryModule::Hexspan => &self.sources.stores.hexspan,
        }
    }

    /// Read Hexpick's history again if it changed or its size did; whether
    /// it was read.
    fn read_colours(&mut self, size: u32, now: i64) -> bool {
        if self.colour_size.replace(size) != Some(size) {
            self.colours = ColourBook::default();
        }
        self.colours.read_if_changed(self.sources.colours.as_deref(), size, now)
    }

    fn feed(&self) -> Arc<[FeedItem]> {
        let history = self.colours.history();
        let colours: Vec<_> = history.colours().iter().map(|colour| (*colour, history.picked_at(*colour))).collect();
        let stores: Vec<&[HistoryEntry]> = self.entries.iter().map(Vec::as_slice).collect();
        Arc::from(merged(&stores, &colours))
    }

    /// Each of `shown` that points to a file, with that file as kept and
    /// its state.
    fn check(&self, shown: &[EntryId]) -> Vec<(EntryId, FileReference, FileState)> {
        shown
            .iter()
            .filter_map(|id| {
                let file = self.entries.iter().flatten().find(|entry| entry.id == *id).and_then(file_of)?;
                Some((id.clone(), file.clone(), file_state(file, &(self.hands.probe)(file))))
            })
            .collect()
    }

    /// The files in `checked` found at a new place, not reported there
    /// before: each as kept, at that place. A capture written to since keeps
    /// the facts it was captured with, so it still reads as changed.
    fn new_moves(&mut self, checked: &[(EntryId, FileReference, FileState)]) -> Vec<(EntryId, FileReference)> {
        let mut moved = Vec::new();
        for (id, kept, state) in checked {
            let (FileState::Moved(path) | FileState::Changed { now_at: Some(path) }) = state else {
                continue;
            };
            match self.moves_sent.iter_mut().find(|(sent, _)| sent == id) {
                Some((_, last)) if last == path => continue,
                Some((_, last)) => *last = path.clone(),
                None => self.moves_sent.push((id.clone(), path.clone())),
            }
            moved.push((id.clone(), FileReference { path: path.clone(), ..kept.clone() }));
        }
        moved
    }

    fn payload_bytes(&self) -> u64 {
        self.entries.iter().flatten().filter_map(HistoryEntry::kept_payload_bytes).fold(0, u64::saturating_add)
    }

    fn seconds(&self) -> i64 {
        let since = (self.hands.clock)().duration_since(UNIX_EPOCH).unwrap_or_default();
        i64::try_from(since.as_secs()).unwrap_or(i64::MAX)
    }
}

/// The file `entry` points to.
fn file_of(entry: &HistoryEntry) -> Option<&FileReference> {
    match &entry.body {
        EntryBody::Screenshot(shot) => shot.file.as_ref(),
        EntryBody::Recording(recording) => recording.file.as_ref(),
        EntryBody::Text(_) | EntryBody::Measure(_) => None,
    }
}

/// The running reader.
pub(in crate::app) struct ModuleHistoryReader {
    worker: RequestWorker<ReadRequest>,
    answers: OutcomeQueue<ReadAnswer>,
}

impl ModuleHistoryReader {
    /// Start the reader of `sources`; `notify` tells the UI thread an
    /// answer waits.
    pub(in crate::app) fn spawn(
        sources: ReadSources,
        hands: ReaderHands,
        notify: impl Fn() + Send + 'static,
    ) -> Result<ModuleHistoryReader, WorkerSpawnError> {
        let answers = outcome_queue();
        let mut reader = HistoryReader::new(sources, hands);
        let worker = RequestWorker::spawn(WORKER_NAME, ServeOrder::InOrderPromptly, Arc::clone(&answers), notify, move |request, _| {
            reader.serve(&request)
        })?;
        Ok(ModuleHistoryReader { worker, answers })
    }

    /// Hand the reader `request`. Returns false when it has stopped.
    pub(in crate::app) fn ask(&self, request: ReadRequest) -> bool {
        self.worker.request(request)
    }

    /// Every answer waiting, oldest first.
    pub(in crate::app) fn answers(&self) -> Vec<ReadAnswer> {
        take_outcomes(&self.answers)
    }

    /// Ask the reader to stop at its next chance, without waiting.
    pub(in crate::app) fn signal_stop(&self) {
        self.worker.signal_stop();
    }

    /// Wait for the reader until `deadline`. Returns whether it stopped.
    pub(in crate::app) fn finish_by(&mut self, deadline: Instant) -> bool {
        self.worker.finish_by(deadline)
    }
}
