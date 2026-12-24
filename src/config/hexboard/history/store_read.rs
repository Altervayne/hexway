//! Reading the whole store without writing: the key, then the index, or the
//! items' own headers when the index is damaged or gone. Which files exist is
//! read after the index, so an item another process is adding is not taken
//! for one without a file.
//!
//! An item's file that the index neither lists nor records as deleted is
//! listed from its header, as an item just copied: a crash came before it was
//! listed, or the index is an older copy put back. One whose content another
//! listed item holds is recorded as deleted instead, once that item reads.

// -- Std Imports --
use std::cmp::Reverse;
use std::collections::BTreeSet;
use std::time::Duration;

// -- Crate Imports --
use super::blob_codec::BlobFile;
use super::contents::{Contents, Entry, StoreCondition};
use super::index_codec;
use super::key_file::{HeldKey, KeyState};
use super::outcome::{BlobError, StoreError};
use super::sealer::Sealer;
use super::store_files::{Listing, MOST_INDEX, StoreFiles, read_if_there};
use super::stored_item::decode as decode_item;

/// How long a file nothing lists is left alone: the process that wrote it may
/// be about to list it.
const IN_FLIGHT: Duration = Duration::from_secs(10 * 60);

/// Which files a read leaves out though nothing lists them.
pub(super) struct Waiting<'a> {
    /// Items this store wrote and has not listed yet.
    pub(super) added: &'a BTreeSet<u64>,
    /// No other process adds items: whatever file nothing lists was left behind.
    pub(super) alone: bool,
    /// In UTC milliseconds.
    pub(super) now: u64,
}

/// The store as its files are now.
pub(super) fn read_store(files: &StoreFiles, key: &mut HeldKey, waiting: &Waiting<'_>) -> Result<Contents, StoreError> {
    let nothing = |condition| Ok(Contents::holding_nothing(condition));
    let mut again = true;
    let (read, indexed) = loop {
        match key.sync(files)? {
            KeyState::Ready => {}
            KeyState::Newer => return nothing(StoreCondition::Newer),
            KeyState::Lost => return nothing(StoreCondition::KeyLost),
            KeyState::Missing if holds_anything(files)? => return nothing(StoreCondition::KeyLost),
            KeyState::Missing => return nothing(StoreCondition::Empty),
        }
        let sealer = key.sealer().ok_or(StoreError::KeyUnavailable(0))?;
        let index = read_if_there(&files.index(), MOST_INDEX).map_err(StoreError::Unreadable)?;
        let read = index.as_ref().map(|bytes| index_codec::decode(bytes, sealer)).transpose();
        let read = read.map_err(StoreError::KeyUnavailable)?.flatten();
        // Another process may have started a new key between the two reads.
        if read.is_some() || !std::mem::take(&mut again) {
            break (read, index.is_some());
        }
    };
    let sealer = key.sealer().ok_or(StoreError::KeyUnavailable(0))?;
    let listing = files.list().map_err(StoreError::Unreadable)?;
    match read {
        Some(contents) if contents.condition == StoreCondition::Newer => {
            let mut contents = contents;
            settle(&mut contents, &listing);
            Ok(contents)
        }
        Some(mut contents) => {
            settle(&mut contents, &listing);
            relist(files, &listing, sealer, waiting, &mut contents);
            Ok(contents)
        }
        None if !indexed && listing.blobs.is_empty() => nothing(StoreCondition::Empty),
        None => Ok(rebuilt(files, &listing, sealer, indexed)),
    }
}

/// Whether a store without a key holds something a key sealed.
fn holds_anything(files: &StoreFiles) -> Result<bool, StoreError> {
    let listing = files.list().map_err(StoreError::Unreadable)?;
    let index = files.index().try_exists().map_err(StoreError::Unreadable)?;
    Ok(index || !listing.blobs.is_empty() || !listing.damaged.is_empty())
}

/// Tell each entry's damage by its file's name, and drop the entries that have
/// no file, a deletion that a crash cut short, and the records of the deleted
/// items whose file is gone.
pub(super) fn settle(contents: &mut Contents, listing: &Listing) {
    let before = (contents.entries.len(), contents.deleted.len());
    contents.entries.retain_mut(|entry| {
        let id = entry.item.id;
        entry.damaged = !listing.blobs.contains(&id) && listing.damaged.contains(&id);
        entry.damaged || listing.blobs.contains(&id)
    });
    contents.deleted.retain(|id| listing.blobs.contains(id) || listing.damaged.contains(id));
    contents.aside.retain(|id, _| listing.damaged.contains(id));
    contents.files_left = contents.deleted.len();
    contents.corrected |= before != (contents.entries.len(), contents.deleted.len());
}

/// List the items whose file the index does not know.
fn relist(files: &StoreFiles, listing: &Listing, sealer: &dyn Sealer, waiting: &Waiting<'_>, contents: &mut Contents) {
    let listed = contents.ids();
    let unknown = |id: &&u64| !listed.contains(id) && !contents.deleted.contains(id) && !waiting.added.contains(id);
    let unknown: Vec<u64> = listing.blobs.iter().filter(unknown).copied().collect();
    for id in unknown.into_iter().filter(|id| waiting.alone || files.is_older(*id, IN_FLIGHT, waiting.now)) {
        let Some(mut entry) = read_unlisted(files, id, sealer, contents) else {
            continue;
        };
        contents.corrected = true;
        let twin = contents.entries.iter_mut().find(|held| !held.damaged && held.item.key == entry.item.key);
        if let Some(twin) = twin {
            let read = BlobFile::open(&files.blob(twin.item.id)).and_then(|mut file| file.content(twin.item.id, sealer));
            match read {
                Ok(_) => {
                    contents.deleted.insert(id);
                    continue;
                }
                Err(BlobError::Damaged) => {
                    twin.damaged = true;
                    contents.unlisted.insert(twin.item.id);
                }
                Err(_) => {}
            }
            entry.item.pinned |= twin.item.pinned;
        }
        contents.insert_by_use(entry);
    }
    // A record that does not read may list a file, whose content may be whole.
    if !contents.others.is_empty() {
        contents.unlisted.clear();
    }
}

/// The list as the items' own headers give it, last used first. `indexed`
/// says that there is an index, which does not read.
fn rebuilt(files: &StoreFiles, listing: &Listing, sealer: &dyn Sealer, indexed: bool) -> Contents {
    let mut contents = Contents::holding_nothing(StoreCondition::Rebuilt);
    contents.index_damaged = indexed;
    contents.corrected = true;
    for &id in &listing.blobs {
        if let Some(entry) = read_unlisted(files, id, sealer, &mut contents) {
            contents.entries.push(entry);
        }
    }
    contents.entries.sort_by_key(|entry| Reverse(entry.item.used));
    contents
}

/// The entry of a file nothing lists. One without an entry stays on disk:
/// noted when it is damaged, counted when it cannot be read now, and left to
/// the build that reads it when it is newer.
fn read_unlisted(files: &StoreFiles, id: u64, sealer: &dyn Sealer, contents: &mut Contents) -> Option<Entry> {
    match BlobFile::open(&files.blob(id)).and_then(|mut file| file.header(id, sealer)) {
        // It opened, so what does not read was written by another build.
        Ok(bytes) => {
            let (item, others) = decode_item(&bytes).ok()?;
            return Some(Entry::new(item, others));
        }
        Err(BlobError::Damaged) => {
            contents.unlisted.insert(id);
        }
        Err(BlobError::Newer | BlobError::Missing) => {}
        Err(BlobError::NoKey | BlobError::Unreadable(_) | BlobError::Unavailable(_)) => contents.unread += 1,
    }
    None
}
