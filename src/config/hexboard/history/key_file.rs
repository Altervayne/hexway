//! `key.hbk`, the history's key: the letters `HXBK`, a 16-bit version, then
//! the key as the Windows account wrapped it. The key is unwrapped once and
//! its sealer kept while the file's bytes stay the same, so another process
//! that starts a new key is noticed at the next read or write. A file that is
//! deleted or damaged while the key is held costs nothing: as long as the held
//! key is the one that opens the store, it stays in use and its wrapped bytes
//! are written back.

// -- Crate Imports --
use super::blob_codec::BlobFile;
use super::index_codec;
use super::outcome::StoreError;
use super::sealer::{KeyKeeper, KeyRefused, Sealer};
use super::store_files::{MOST_INDEX, StoreFiles, read_if_there};

const MAGIC: &[u8; 4] = b"HXBK";
const VERSION: u16 = 1;
const PREFIX_BYTES: usize = 6;
/// Far past the size of a wrapped key. A longer file is cut there, and no key
/// unwraps from it.
const MOST_KEY_FILE: u64 = 64 * 1024;

/// What the key file gives.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum KeyState {
    Ready,
    Missing,
    /// It does not unwrap for this account, or is not a key file any more.
    Lost,
    Newer,
}

struct Key {
    /// The whole key file.
    bytes: Vec<u8>,
    sealer: Box<dyn Sealer>,
}

/// What the key file holds, before the held key is weighed.
enum Found {
    Key(Key),
    State(KeyState),
    Unavailable(u32),
}

/// The store's key, as last read.
pub(super) struct HeldKey {
    keeper: Box<dyn KeyKeeper>,
    held: Option<Key>,
    /// Whether the key file no longer holds the held key and should.
    unwritten: bool,
}

impl HeldKey {
    pub(super) fn new(keeper: Box<dyn KeyKeeper>) -> HeldKey {
        HeldKey { keeper, held: None, unwritten: false }
    }

    /// Read the key file of `files`. A file or a system that does not answer
    /// now is an error, never a lost key.
    pub(super) fn sync(&mut self, files: &StoreFiles) -> Result<KeyState, StoreError> {
        self.unwritten = false;
        let bytes = read_key(files)?;
        if self.held.is_some() && self.held.as_ref().map(|key| &key.bytes) == bytes.as_ref() {
            return Ok(KeyState::Ready);
        }
        let found = self.find(bytes);
        if let Some(held) = &self.held {
            // Another key was started unless the held one opens the index.
            let holds = match &found {
                Found::State(KeyState::Newer) => false,
                Found::State(_) => opens_index(files, &*held.sealer)? == Some(true) || opens_an_item(files, &*held.sealer)?,
                Found::Key(_) | Found::Unavailable(_) => opens_index(files, &*held.sealer)? == Some(true),
            };
            if holds {
                self.unwritten = true;
                return Ok(KeyState::Ready);
            }
        }
        match found {
            Found::Key(key) => {
                self.held = Some(key);
                Ok(KeyState::Ready)
            }
            Found::State(state) => {
                self.held = None;
                Ok(state)
            }
            Found::Unavailable(code) => Err(StoreError::KeyUnavailable(code)),
        }
    }

    fn find(&self, bytes: Option<Vec<u8>>) -> Found {
        let Some(bytes) = bytes else {
            return Found::State(KeyState::Missing);
        };
        match version(&bytes) {
            None | Some(0) => Found::State(KeyState::Lost),
            Some(VERSION) => match self.keeper.unwrap(&bytes[PREFIX_BYTES..]) {
                Ok(sealer) => Found::Key(Key { bytes, sealer }),
                Err(KeyRefused::Lost) => Found::State(KeyState::Lost),
                Err(KeyRefused::Failed(code)) => Found::Unavailable(code),
            },
            Some(_) => Found::State(KeyState::Newer),
        }
    }

    /// Write the held key back when its file lost it. What the file holds is
    /// first copied aside.
    pub(super) fn write_back(&mut self, files: &StoreFiles) -> Result<(), StoreError> {
        let Some(key) = self.held.as_ref().filter(|_| self.unwritten) else {
            return Ok(());
        };
        if let Some(damaged) = read_key(files)? {
            files.copy_key_aside(&damaged).map_err(StoreError::NotWritten)?;
        }
        files.write_over(&files.key(), &key.bytes).map_err(StoreError::NotWritten)?;
        self.unwritten = false;
        eprintln!("hexway: the clipboard history's key file was damaged or gone; it is written again");
        Ok(())
    }

    /// Make a new key, written by `write`, and hold it once it is.
    pub(super) fn renew(&mut self, write: impl FnOnce(&[u8]) -> Result<(), StoreError>) -> Result<(), StoreError> {
        let made = self.keeper.make().map_err(StoreError::KeyUnavailable)?;
        let mut bytes = MAGIC.to_vec();
        bytes.extend(VERSION.to_le_bytes());
        bytes.extend(made.wrapped);
        write(&bytes)?;
        self.held = Some(Key { bytes, sealer: made.sealer });
        self.unwritten = false;
        Ok(())
    }

    /// The sealer of a key last read as `Ready` or just made.
    pub(super) fn sealer(&self) -> Option<&dyn Sealer> {
        self.held.as_ref().map(|key| &*key.sealer)
    }
}

fn read_key(files: &StoreFiles) -> Result<Option<Vec<u8>>, StoreError> {
    read_if_there(&files.key(), MOST_KEY_FILE).map_err(StoreError::Unreadable)
}

/// The version a key file states; `None` when it is no key file.
fn version(bytes: &[u8]) -> Option<u16> {
    match bytes.get(..PREFIX_BYTES)? {
        [magic @ .., low, high] if magic == MAGIC => Some(u16::from_le_bytes([*low, *high])),
        _ => None,
    }
}

/// Whether `sealer` opens the index; `None` without one.
fn opens_index(files: &StoreFiles, sealer: &dyn Sealer) -> Result<Option<bool>, StoreError> {
    let bytes = read_if_there(&files.index(), MOST_INDEX).map_err(StoreError::Unreadable)?;
    bytes.map(|bytes| index_codec::opens(&bytes, sealer).map_err(StoreError::KeyUnavailable)).transpose()
}

/// Whether `sealer` opens the header of any item.
fn opens_an_item(files: &StoreFiles, sealer: &dyn Sealer) -> Result<bool, StoreError> {
    let blobs = files.list().map_err(StoreError::Unreadable)?.blobs;
    let opens = |id: u64| BlobFile::open(&files.blob(id)).and_then(|mut file| file.header(id, sealer)).is_ok();
    Ok(blobs.into_iter().any(opens))
}
