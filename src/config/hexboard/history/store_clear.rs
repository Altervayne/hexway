//! Clearing the history: every item but the pinned ones, or everything, the
//! stores moved aside for a lost key included.

// -- Std Imports --
use std::io;

// -- Crate Imports --
use super::contents::{Contents, StoreCondition};
use super::outcome::StoreError;
use super::store::HistoryStore;
use super::store_files::delete;

impl HistoryStore {
    /// Delete every item but the pinned ones, and the files set aside as
    /// damaged. Refused while the list is `Rebuilt`: its pins were lost, and
    /// clearing around them would delete them. A file nothing here lists
    /// stays, since it may be a pinned item that is not listed yet.
    pub fn clear_unpinned(&mut self, now: u64) -> Result<Contents, StoreError> {
        let _lock = self.lock()?;
        self.ready_key(now)?;
        let mut contents = self.read_to_write(now)?;
        if contents.condition == StoreCondition::Rebuilt {
            return Err(StoreError::NotAcknowledged);
        }
        let listed = contents.ids();
        contents.entries.retain(|entry| entry.item.pinned);
        let kept = contents.ids();
        let damaged = self.files.list().map_err(StoreError::Unreadable)?.damaged;
        // Without a record of its own, a damaged item of another build is kept.
        let ours = |id: &&u64| listed.contains(id) || contents.others.is_empty();
        let mut gone = std::mem::take(&mut contents.deleted);
        gone.extend(listed.iter());
        gone.extend(damaged.iter().filter(ours));
        gone.extend(&self.added);
        gone.retain(|id| !kept.contains(id));
        gone.retain(|id| !self.delete_item(*id));
        #[cfg(test)]
        super::crash_at(super::CrashPoint::AfterBlobsDeleted);
        contents.files_left = gone.len() + self.files.delete_set_aside();
        contents.deleted = gone;
        self.files.sweep_temporaries();
        self.finish_clearing(&mut contents)?;
        Ok(contents)
    }

    /// Delete every item, pinned or not, read or not, whatever was set aside,
    /// and every store moved aside, and start a new key. It asks nothing of
    /// the list or the key, so it also empties a store that a newer build
    /// wrote or whose key is lost. Refused as `Linked`, with nothing deleted,
    /// when the store or a folder in it is a link. `files_left` counts what
    /// could not be deleted.
    pub fn clear_everything(&mut self) -> Result<Contents, StoreError> {
        let _lock = self.lock()?;
        if self.files.is_linked().map_err(StoreError::Unreadable)? {
            return Err(StoreError::Linked);
        }
        let listing = self.files.list().map_err(StoreError::Unreadable)?;
        let mut gone = &listing.blobs | &listing.damaged;
        gone.retain(|id| !self.delete_item(*id));
        let others_left = self.files.delete_set_aside() + self.files.sweep_temporaries() + self.files.delete_stores_aside();
        #[cfg(test)]
        super::crash_at(super::CrashPoint::AfterBlobsDeleted);
        // The old index goes before its key, or it would read as damaged.
        if !delete(&self.files.index()) {
            return Err(StoreError::NotWritten(io::Error::from(io::ErrorKind::PermissionDenied)));
        }
        let (files, path) = (&self.files, self.files.key());
        self.key.renew(|bytes| files.write_over(&path, bytes).map_err(StoreError::NotWritten))?;
        let mut contents = Contents::holding_nothing(StoreCondition::Empty);
        contents.files_left = gone.len() + others_left;
        contents.deleted = gone;
        self.finish_clearing(&mut contents)?;
        Ok(contents)
    }

    fn finish_clearing(&mut self, contents: &mut Contents) -> Result<(), StoreError> {
        self.suspect.clear();
        self.added.clear();
        self.told = false;
        self.write_index(contents)
    }
}
