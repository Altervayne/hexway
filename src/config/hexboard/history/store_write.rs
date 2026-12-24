//! Writing the history. Every write holds the store's lock, `store.lock`
//! beside the folder, reads the files again under it and applies its change to
//! what they hold, so two processes lose nothing of each other.
//!
//! An item's file is written before the index names it, and deleted before
//! the index forgets it, so a crash leaves a file nothing lists or an entry
//! without a file, never a deleted item listed. A file is deleted only for an
//! item a change took out; one that could not be deleted is recorded in the
//! index and tried again at each save.

// -- Std Imports --
use std::hash::{BuildHasher, Hasher, RandomState};
use std::io;
use std::time::Duration;

// -- Crate Imports --
use super::blob_codec::{PlainParts, encode as encode_blob};
use super::contents::{Contents, StoreCondition};
use super::formats_codec::{StoredFormat, encode as encode_formats};
use super::index_codec;
use super::key_file::KeyState;
use super::outcome::{BlobError, StoreError};
use super::sealer::Sealer;
use super::store::HistoryStore;
use super::store_files::{delete, read_if_there};
use super::store_read::settle;
use super::stored_item::encode as encode_item;
use crate::config::write_lock::WriteLock;
use crate::hexboard::Item;

// The most ids tried for one item.
const ID_TRIES: usize = 100;
/// How long a file set aside as damaged is kept.
const DAMAGED_KEPT: Duration = Duration::from_secs(7 * 24 * 60 * 60);

impl HistoryStore {
    /// Seal an item into a file of its own under a new id, and return it with
    /// that id. It is listed once a `save` adds it. One that is given up
    /// before that is passed to `Contents::delete`, or it is listed later.
    pub fn add_blob(
        &mut self,
        mut item: Item,
        thumbnail: Option<&[u8]>,
        formats: &[StoredFormat],
        now: u64,
    ) -> Result<Item, StoreError> {
        let content = encode_formats(formats).map_err(|_| StoreError::Unfit)?;
        let _lock = self.lock()?;
        self.ready_key(now)?;
        match read_if_there(&self.files.index(), index_codec::PREFIX_BYTES as u64).map_err(StoreError::Unreadable)? {
            Some(start) if index_codec::is_newer(&start) => return Err(StoreError::Newer),
            Some(_) => {}
            // A store that has items always has an index, so one without it
            // is known to have lost it.
            None if self.files.list().map_err(StoreError::Unreadable)?.blobs.is_empty() => {
                self.write_index(&mut Contents::holding_nothing(StoreCondition::Empty))?;
            }
            None => {}
        }
        for _ in 0..ID_TRIES {
            item.id = random_id();
            if self.files.damaged_blob(item.id).exists() {
                continue;
            }
            let header = encode_item(&item, &[]).map_err(|_| StoreError::Unfit)?;
            let parts = PlainParts { header: &header, thumbnail, content: &content };
            let bytes = encode_blob(item.id, &parts, self.sealer()?)?;
            match self.files.write_new(&self.files.blob(item.id), &bytes) {
                Ok(()) => {
                    self.added.insert(item.id);
                    return Ok(item);
                }
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
                Err(error) => return Err(StoreError::NotWritten(error)),
            }
        }
        Err(StoreError::NotWritten(io::Error::from(io::ErrorKind::AlreadyExists)))
    }

    /// Apply `change` to the list and write it. An entry it takes out has its
    /// files deleted, and one it adds must have its file. Damaged files are
    /// renamed here, and deleted a week later by a change that sets
    /// `drop_damage`, unless the list is `Rebuilt`. Nothing is written when
    /// nothing changed.
    pub fn save(&mut self, now: u64, change: impl FnOnce(&mut Contents)) -> Result<Contents, StoreError> {
        self.apply(now, false, change)
    }

    /// The person was told that the list was rebuilt without its pins: a list
    /// this store handed out as `Rebuilt` reads as any other from now on. One
    /// that nobody was shown stays `Rebuilt`.
    pub fn acknowledge(&mut self, now: u64) -> Result<Contents, StoreError> {
        self.apply(now, true, |_| {})
    }

    fn apply(&mut self, now: u64, acknowledged: bool, change: impl FnOnce(&mut Contents)) -> Result<Contents, StoreError> {
        let _lock = self.lock()?;
        self.ready_key(now)?;
        let mut contents = self.read_to_write(now)?;
        let (ids, body, classifier) = (contents.ids(), contents.body(), contents.classifier);
        let read_as = contents.condition;
        change(&mut contents);
        let told = acknowledged && self.told && read_as == StoreCondition::Rebuilt;
        contents.condition = if told { StoreCondition::Read } else { read_as };
        if contents.drop_damage && contents.condition != StoreCondition::Rebuilt {
            self.drop_old_damage(&mut contents, now)?;
        }

        let listed = contents.ids();
        contents.deleted.extend(ids.difference(&listed));
        contents.deleted.retain(|id| !listed.contains(id));
        for &id in &contents.deleted {
            self.delete_item(id);
        }
        #[cfg(test)]
        super::crash_at(super::CrashPoint::AfterBlobsDeleted);
        self.set_damaged_aside(&contents);
        let kept = contents.entries.len();
        settle(&mut contents, &self.files.list().map_err(StoreError::Unreadable)?);
        if contents.entries.len() < kept {
            eprintln!("hexway: {} clipboard history items without a file were dropped", kept - contents.entries.len());
        }
        self.files.sweep_temporaries();
        if contents.corrected || contents.body() != body || contents.classifier != classifier {
            self.write_index(&mut contents)?;
        }
        self.added.retain(|id| !listed.contains(id) && !contents.deleted.contains(id));
        self.told = contents.condition == StoreCondition::Rebuilt;
        Ok(contents)
    }

    pub(super) fn lock(&self) -> Result<WriteLock, StoreError> {
        WriteLock::take(&self.files.folder).map_err(StoreError::Locked)
    }

    fn sealer(&self) -> Result<&dyn Sealer, StoreError> {
        self.key.sealer().ok_or(StoreError::KeyUnavailable(0))
    }

    /// Hold a key that opens the store, making the first one. A store whose
    /// key is lost is moved aside whole and a new one started.
    pub(super) fn ready_key(&mut self, now: u64) -> Result<(), StoreError> {
        let condition = match self.key.sync(&self.files)? {
            KeyState::Ready => return self.key.write_back(&self.files),
            KeyState::Newer => return Err(StoreError::Newer),
            KeyState::Missing | KeyState::Lost => self.read(now)?.condition,
        };
        if condition == StoreCondition::KeyLost {
            self.set_store_aside(now)?;
        }
        let (files, path) = (&self.files, self.files.key());
        self.key.renew(|bytes| files.write_new(&path, bytes).map_err(StoreError::NotWritten))
    }

    pub(super) fn set_store_aside(&mut self, now: u64) -> Result<(), StoreError> {
        self.files.set_store_aside(now).map_err(StoreError::NotSetAside)?;
        self.suspect.clear();
        self.added.clear();
        #[cfg(test)]
        super::crash_at(super::CrashPoint::AfterStoreSetAside);
        Ok(())
    }

    /// The store as it is under the lock, or why it is not written over.
    pub(super) fn read_to_write(&mut self, now: u64) -> Result<Contents, StoreError> {
        match self.read(now)? {
            contents if contents.condition == StoreCondition::Newer => Err(StoreError::Newer),
            contents => Ok(contents),
        }
    }

    pub(super) fn delete_item(&self, id: u64) -> bool {
        // Both are tried whatever the first gives.
        delete(&self.files.blob(id)) & delete(&self.files.damaged_blob(id))
    }

    /// Take out the items set aside as damaged more than `DAMAGED_KEPT` before
    /// `now`, and delete the index and key files set aside as long ago. An item
    /// with no time on record, or one yet to come, starts its wait here, where
    /// the clock is trusted. While a record does not read, a damaged item
    /// nothing lists may be another build's, and stays.
    fn drop_old_damage(&self, contents: &mut Contents, now: u64) -> Result<(), StoreError> {
        let listing = self.files.list().map_err(StoreError::Unreadable)?;
        for id in &listing.damaged - &listing.blobs {
            let since = contents.aside.entry(id).or_insert(now);
            *since = now.min(*since);
            let kept_for = Duration::from_millis(now - *since);
            let ours = contents.others.is_empty() || contents.entries.iter().any(|entry| entry.item.id == id);
            if ours && kept_for > DAMAGED_KEPT {
                contents.delete(id);
            }
        }
        self.files.delete_old_set_aside(DAMAGED_KEPT, now);
        Ok(())
    }

    /// Rename the files of damaged items: those nothing lists whose header
    /// does not open, and those a read found, which must fail again under the
    /// key held now.
    fn set_damaged_aside(&mut self, contents: &Contents) {
        let suspect = std::mem::take(&mut self.suspect);
        let failed = suspect.into_iter().filter(|&id| matches!(self.read_body(id), Err(BlobError::Damaged)));
        let failed: Vec<u64> = failed.collect();
        self.suspect.clear();
        for id in failed.into_iter().chain(contents.unlisted.iter().copied()) {
            if self.files.set_blob_aside(id) {
                eprintln!("hexway: a damaged clipboard history item was set aside");
            } else {
                self.suspect.insert(id);
            }
        }
    }

    /// Seal and write the index of `contents`, a damaged one copied aside first.
    pub(super) fn write_index(&mut self, contents: &mut Contents) -> Result<(), StoreError> {
        let path = self.files.index();
        let bytes = index_codec::encode(contents, self.sealer()?)?;
        if contents.index_damaged && path.exists() {
            self.files.set_index_aside().map_err(StoreError::NotWritten)?;
            #[cfg(test)]
            super::crash_at(super::CrashPoint::AfterIndexSetAside);
        }
        self.files.write_over(&path, &bytes).map_err(StoreError::NotWritten)?;
        if contents.condition == StoreCondition::Empty {
            contents.condition = StoreCondition::Read;
        }
        contents.index_damaged = false;
        contents.corrected = false;
        contents.unlisted.clear();
        Ok(())
    }
}

/// A random id. It only has to be unused, never secret: the item's file is
/// named by it.
fn random_id() -> u64 {
    RandomState::new().build_hasher().finish()
}
