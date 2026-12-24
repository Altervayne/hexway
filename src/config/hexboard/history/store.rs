//! The history on disk: reading it, and one item's thumbnail or content.
//! Nothing here writes; `store_write` and `store_clear` hold the changes.

// -- Std Imports --
use std::collections::BTreeSet;
use std::path::PathBuf;

// -- Crate Imports --
use super::blob_codec::BlobFile;
use super::contents::{Contents, StoreCondition};
use super::formats_codec::{StoredFormat, decode as decode_formats};
use super::key_file::{HeldKey, KeyState};
use super::outcome::{BlobError, StoreError};
use super::sealer::{KeyKeeper, Sealer};
use super::store_files::StoreFiles;
use super::store_read::{Waiting, read_store};
use crate::config::KeepingRename;

pub struct HistoryStore {
    pub(super) files: StoreFiles,
    pub(super) key: HeldKey,
    /// Items whose file did not read as sealed, checked again and renamed by
    /// the next save.
    pub(super) suspect: BTreeSet<u64>,
    /// Items whose file this store wrote and no save has listed yet.
    pub(super) added: BTreeSet<u64>,
    /// Whether this process alone adds items now.
    pub(super) alone: bool,
    /// How the store read, and what did not, when it was last said.
    said: Option<(StoreCondition, usize)>,
    /// Whether the last list handed out said that it was rebuilt.
    pub(super) told: bool,
}

impl HistoryStore {
    /// The store in `folder`, which is not touched before the first read or
    /// write. `rename` is the platform's never-replace move.
    pub fn new(folder: PathBuf, keeper: Box<dyn KeyKeeper>, rename: KeepingRename) -> HistoryStore {
        HistoryStore {
            files: StoreFiles { folder, rename },
            key: HeldKey::new(keeper),
            suspect: BTreeSet::new(),
            added: BTreeSet::new(),
            alone: false,
            said: None,
            told: false,
        }
    }

    /// Say whether this process alone adds items, as the one that holds the
    /// right to record does. A file nothing lists is then listed at once.
    pub fn set_alone(&mut self, alone: bool) {
        self.alone = alone;
    }

    /// Read the list, writing nothing. A store that does not read is empty,
    /// said once, with the reason in its condition. `now` is in UTC
    /// milliseconds, as everywhere in the store.
    pub fn load(&mut self, now: u64) -> Contents {
        let contents = self.read(now).unwrap_or_else(|error| {
            eprintln!("hexway: the clipboard history could not be read: {error}");
            Contents::holding_nothing(StoreCondition::Unavailable)
        });
        self.told = contents.condition == StoreCondition::Rebuilt;
        if self.said.replace((contents.condition, contents.unread)) == Some((contents.condition, contents.unread)) {
            return contents;
        }
        match contents.condition {
            StoreCondition::KeyLost => {
                eprintln!("hexway: the clipboard history's key does not open for this account; its files are kept");
            }
            StoreCondition::Rebuilt => {
                eprintln!("hexway: the clipboard history was listed again from its items, without their pins");
            }
            _ => {}
        }
        if contents.unread > 0 {
            eprintln!("hexway: {} clipboard history items could not be read now; they are kept", contents.unread);
        }
        contents
    }

    pub(super) fn read(&mut self, now: u64) -> Result<Contents, StoreError> {
        read_store(&self.files, &mut self.key, &Waiting { added: &self.added, alone: self.alone, now })
    }

    /// The thumbnail of `id`, if it has one. A damaged one is no damage to
    /// the item.
    pub fn read_thumbnail(&mut self, id: u64) -> Result<Option<Vec<u8>>, BlobError> {
        self.open_blob(id, |file, sealer| file.thumbnail(id, sealer))
    }

    /// The formats of `id`.
    pub fn read_body(&mut self, id: u64) -> Result<Vec<StoredFormat>, BlobError> {
        let bytes = self.open_blob(id, |file, sealer| file.content(id, sealer));
        if matches!(bytes, Err(BlobError::Damaged)) {
            self.suspect.insert(id);
        }
        // It opened, so what does not read was written by another build.
        decode_formats(&bytes?).map_err(|_| BlobError::Newer)
    }

    /// Read from the file of `id`. One that does not open is tried again with
    /// the key as its file is then: another process may have started a new one.
    fn open_blob<T>(
        &mut self,
        id: u64,
        read: impl Fn(&mut BlobFile, &dyn Sealer) -> Result<T, BlobError>,
    ) -> Result<T, BlobError> {
        let mut again = true;
        loop {
            match self.key.sync(&self.files) {
                Ok(KeyState::Ready) => {}
                Ok(KeyState::Newer) => return Err(BlobError::Newer),
                Ok(KeyState::Missing | KeyState::Lost) => return Err(BlobError::NoKey),
                Err(StoreError::KeyUnavailable(code)) => return Err(BlobError::Unavailable(code)),
                Err(StoreError::Unreadable(error)) => return Err(BlobError::Unreadable(error)),
                Err(_) => return Err(BlobError::NoKey),
            }
            let sealer = self.key.sealer().ok_or(BlobError::NoKey)?;
            let done = BlobFile::open(&self.files.blob(id)).and_then(|mut file| read(&mut file, sealer));
            if !matches!(done, Err(BlobError::Damaged)) || !std::mem::take(&mut again) {
                return done;
            }
        }
    }
}
