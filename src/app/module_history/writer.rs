//! The modules' history writer: one thread per process that writes what the
//! UI thread notes, so no disk work for the history ever runs there. An
//! entry's payload is written first, then the spool record that adds it; a
//! file an entry points to has its size, write time and file id read here,
//! and a file the reader found moved is pointed at its new place. A
//! recording's facts read from its file land as an update, a file found
//! missing has its thumbnails deleted here, and entries the person removed
//! are purged here, in turn with everything else (`purge_order`). The spool
//! is folded into `history.ini` once it holds `FOLD_AT` records, and again
//! as the writer stops. A store the fold may not touch (one a newer build
//! wrote, one that does not read, one that cannot be set aside) is said
//! once and left alone until its size or write time changes; adds keep
//! landing in the spool meanwhile, and a store another writer holds is
//! folded next time. A write that fails is said and dropped, and the writer
//! goes on with the next. Dropping it stops it, waiting up to the stop
//! deadline; past that it is left to the process exit. No message names a
//! path.

// -- Std Imports --
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

// -- Crate Imports --
use super::entries::NotePayload;
use super::file_facts::{file_facts, say_unwritable_save, with_file_facts, without_payload};
use super::purge_order::{PurgeOrder, serve_purge};
use super::store_watch::{StoreWatch, store_stamp};
use crate::app::loop_worker::{LoopWorker, serve_batches};
use crate::app::workers::WorkerSpawnError;
use crate::config::KeepingRename;
use crate::config::module_history::{
    BurnEvent, EntryId, EntryUpdate, FOLD_AT, FileReference, HistoryEntry, HistoryModule, SpoolRecord, StoreNotSaved,
    PayloadKind, burn_masters, fold, next_order, payload_path, spool_count, write_payload, write_record,
};
use crate::platform::rename_never_replacing;

const WORKER_NAME: &str = "modules-history";
const MODULES: [HistoryModule; 2] = [HistoryModule::Hexsnap, HistoryModule::Hexspan];

/// The stores' folders, resolved once by whoever starts the writer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::app) struct StoreFolders {
    pub(in crate::app) hexsnap: PathBuf,
    pub(in crate::app) hexspan: PathBuf,
}

impl StoreFolders {
    /// Each module's `%LOCALAPPDATA%\<Module>\history`, in Hexway and in a
    /// module's own program alike; `None` when `%LOCALAPPDATA%` is unset.
    pub(in crate::app) fn local() -> Option<StoreFolders> {
        Some(StoreFolders { hexsnap: HistoryModule::Hexsnap.folder()?, hexspan: HistoryModule::Hexspan.folder()? })
    }

    /// The folder of `module`'s store.
    pub(in crate::app) fn of(&self, module: HistoryModule) -> &Path {
        match module {
            HistoryModule::Hexsnap => &self.hexsnap,
            HistoryModule::Hexspan => &self.hexspan,
        }
    }
}

/// How the writer reads the time and moves a record into place.
#[derive(Clone, Copy)]
pub(in crate::app) struct WriterHands {
    pub(in crate::app) clock: fn() -> SystemTime,
    /// A move that never replaces a file.
    pub(in crate::app) rename: KeepingRename,
}

impl WriterHands {
    pub(in crate::app) const SYSTEM: WriterHands = WriterHands { clock: SystemTime::now, rename: rename_never_replacing };
}

/// What the writer is asked to do; a clone shares a payload's bytes.
#[derive(Clone)]
pub(in crate::app) enum WriterCommand {
    /// Add an entry, after writing the payload it keeps.
    Add(HistoryEntry, Option<NotePayload>),
    /// Point the screenshot with that id at the file it was saved to after
    /// all, dropping the image it kept.
    Saved(EntryId, PathBuf),
    /// Point the entry with that id at the place its file was found moved
    /// to, written as given: nothing is read again.
    Moved(EntryId, FileReference),
    /// Set what was read of a recording's file (its frame size, its
    /// length) on its entry.
    Facts(EntryUpdate),
    /// Delete what `BurnEvent` burns of the thumbnails of Hexsnap's entry
    /// with that id: only Hexsnap's entries have files and thumbnails.
    Burn(EntryId, BurnEvent),
    /// Take entries out of a store, after every record handed over before.
    Purge(PurgeOrder),
    /// Replace the image Hexsnap's entry with that id keeps with an edit of
    /// it, when it keeps one; handed over after the entry's own add, so the
    /// edit never lands under it.
    Image(EntryId, Arc<[u8]>),
}

/// The running writer.
pub(in crate::app) struct ModuleHistoryWriter {
    worker: LoopWorker<WriterCommand>,
}

impl ModuleHistoryWriter {
    /// Start the writer for the stores in `folders`.
    pub(in crate::app) fn spawn(folders: StoreFolders, hands: WriterHands) -> Result<ModuleHistoryWriter, WorkerSpawnError> {
        let worker = LoopWorker::spawn(WORKER_NAME, move |receiver, _callbacks| {
            let mut writer = Writer::new(folders, hands);
            serve_batches(&receiver, |batch| {
                let written: Vec<HistoryModule> = batch.inputs.into_iter().filter_map(|command| writer.serve(command)).collect();
                for module in MODULES.into_iter().filter(|module| written.contains(module)) {
                    writer.fold_when_full(module);
                }
                None
            });
            writer.fold_waiting();
        })?;
        Ok(ModuleHistoryWriter { worker })
    }

    /// Hand the writer `command`. Returns false when it has stopped.
    pub(in crate::app) fn send(&self, command: WriterCommand) -> bool {
        self.worker.send(command)
    }

    /// Stop the writer and wait for it until `deadline`, as a drop does
    /// with the stop deadline.
    #[cfg(test)]
    pub(super) fn stop_by(mut self, deadline: std::time::Instant) -> bool {
        self.end_by(deadline)
    }

    /// Stop the writer, waiting for it until `deadline`, and keep it: it
    /// then takes nothing more, as a writer that died.
    #[cfg(test)]
    pub(in crate::app) fn end_by(&mut self, deadline: std::time::Instant) -> bool {
        self.signal_stop();
        self.finish_by(deadline)
    }

    /// Stop the writer as a quit does, and fail when only a hang would
    /// explain that it has not ended.
    #[cfg(test)]
    pub(in crate::app) fn quit(mut self) {
        assert!(self.end_by(std::time::Instant::now() + std::time::Duration::from_secs(60)), "the writer did not stop");
    }

    /// Ask the writer to stop once it has written what it was handed,
    /// without waiting.
    pub(in crate::app) fn signal_stop(&self) {
        self.worker.signal_stop();
    }

    /// Wait for the writer until `deadline`. Returns whether it stopped.
    pub(in crate::app) fn finish_by(&mut self, deadline: std::time::Instant) -> bool {
        self.worker.finish_by(deadline)
    }
}

/// The writer's side of the thread.
pub(super) struct Writer {
    folders: StoreFolders,
    hands: WriterHands,
    watches: [StoreWatch; 2],
}

impl Writer {
    pub(super) fn new(folders: StoreFolders, hands: WriterHands) -> Writer {
        Writer { folders, hands, watches: Default::default() }
    }

    /// Carry out `command`; the module whose spool took a record.
    pub(super) fn serve(&mut self, command: WriterCommand) -> Option<HistoryModule> {
        match command {
            WriterCommand::Add(entry, payload) => self.add(entry, payload),
            WriterCommand::Saved(id, path) => {
                let Some(update) = EntryUpdate::file_saved(&id, &file_facts(&path)) else {
                    say_unwritable_save();
                    return None;
                };
                self.update(&update)
            }
            WriterCommand::Moved(id, file) => self.update(&EntryUpdate::file_moved(&id, &file)?),
            WriterCommand::Facts(update) => self.update(&update),
            WriterCommand::Burn(id, event) => {
                burn_masters(self.folders.of(HistoryModule::Hexsnap), &id, &event);
                None
            }
            WriterCommand::Purge(order) => {
                let (now, module) = (self.seconds(), order.module);
                serve_purge(order, self.folders.of(module), now);
                None
            }
            WriterCommand::Image(id, png) => {
                replace_image(self.folders.of(HistoryModule::Hexsnap), &id, &png);
                None
            }
        }
    }

    /// Write `update` to the store that keeps files, Hexsnap's.
    fn update(&mut self, update: &EntryUpdate) -> Option<HistoryModule> {
        let order = next_order(self.millis());
        self.write(HistoryModule::Hexsnap, &SpoolRecord::update(update, order))
    }

    fn add(&mut self, entry: HistoryEntry, payload: Option<NotePayload>) -> Option<HistoryModule> {
        let module = entry.kind().module();
        let mut entry = with_file_facts(entry);
        if let Some((kind, bytes)) = payload {
            if let Err(error) = write_payload(self.folders.of(module), &entry.id, kind, &bytes) {
                eprintln!("hexway: a {} history entry keeps no copy: it could not be written ({error})", module.name());
                entry = without_payload(entry);
            }
        }
        let order = next_order(self.millis());
        self.write(module, &SpoolRecord::add(&entry, order))
    }

    fn write(&mut self, module: HistoryModule, record: &SpoolRecord) -> Option<HistoryModule> {
        match write_record(self.folders.of(module), record, self.hands.rename) {
            Ok(_) => Some(module),
            Err(error) => {
                eprintln!("hexway: a {} history record was not written ({error}); that change is lost", module.name());
                None
            }
        }
    }

    /// Fold `module`'s spool once it holds `FOLD_AT` records.
    pub(super) fn fold_when_full(&mut self, module: HistoryModule) {
        if spool_count(self.folders.of(module)) >= FOLD_AT {
            self.fold(module);
        }
    }

    /// Fold every spool that holds a record, as the writer stops.
    pub(super) fn fold_waiting(&mut self) {
        for module in MODULES {
            if spool_count(self.folders.of(module)) > 0 {
                self.fold(module);
            }
        }
    }

    fn fold(&mut self, module: HistoryModule) {
        let folder = self.folders.of(module).to_owned();
        let now = self.seconds();
        let watch = &mut self.watches[module_index(module)];
        if !watch.may_fold(store_stamp(&folder)) {
            return;
        }
        match fold(module, &folder, now) {
            Ok(_) => watch.failure_said = false,
            Err(StoreNotSaved::Locked(_)) => {}
            Err(refused @ (StoreNotSaved::Newer(_) | StoreNotSaved::Unreadable(_) | StoreNotSaved::NotSetAside(_))) => {
                eprintln!("hexway: {}'s {refused}; new entries wait beside it until it changes", module.name());
                watch.refused_at = Some(store_stamp(&folder));
            }
            Err(failed) => {
                if !std::mem::replace(&mut watch.failure_said, true) {
                    eprintln!("hexway: {}'s {failed}; new entries wait beside it", module.name());
                }
            }
        }
    }

    fn since_1970(&self) -> std::time::Duration {
        (self.hands.clock)().duration_since(UNIX_EPOCH).unwrap_or_default()
    }

    fn millis(&self) -> u64 {
        u64::try_from(self.since_1970().as_millis()).unwrap_or(u64::MAX)
    }

    fn seconds(&self) -> i64 {
        i64::try_from(self.since_1970().as_secs()).unwrap_or(i64::MAX)
    }
}

/// Replace the image entry `id` keeps in the store in `folder` with `png`;
/// an entry that keeps none, as one pointing at a file, is left alone.
fn replace_image(folder: &Path, id: &EntryId, png: &[u8]) {
    if !payload_path(folder, id, PayloadKind::Image).is_file() {
        eprintln!("hexway: a Hexsnap history entry keeps no copy of its image, so the edit was not kept there");
        return;
    }
    if let Err(error) = write_payload(folder, id, PayloadKind::Image, png) {
        eprintln!("hexway: a Hexsnap history entry still keeps the image before its edit: it could not be written ({error})");
    }
}

fn module_index(module: HistoryModule) -> usize {
    MODULES.iter().position(|known| *known == module).unwrap_or(0)
}

