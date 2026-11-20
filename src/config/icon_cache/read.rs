//! Reading pixels back: a batch of keys in one pass over the pack, in file
//! order. Every read is checked against the entry's content hash, so damage
//! the index could not see is caught before a picture is handed out.

// -- Std Imports --
use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom};

// -- Crate Imports --
use super::format::{IconFacts, content_hash};
use super::pack::{CachedPixels, IconPack, IndexEntry, PixelHome};

impl IconPack {
    /// The pixels of each of `keys` the pack holds. A key not held, or whose
    /// read fails, is a miss; one whose pixels no longer match their content
    /// hash is forgotten, so the next save drops it.
    pub fn read_pixels(&mut self, keys: &[u64]) -> Vec<CachedPixels> {
        let mut keys = keys.to_vec();
        keys.sort_unstable();
        keys.dedup();
        let mut found = Vec::new();
        let mut packed = Vec::new();
        for key in &keys {
            match self.entries.get(key) {
                Some(IndexEntry { facts, home: PixelHome::Pending(bytes) }) => found.push(CachedPixels {
                    key: *key,
                    width: facts.width,
                    height: facts.height,
                    bytes: (**bytes).as_ref().to_vec(),
                }),
                Some(IndexEntry { facts, home: PixelHome::Packed { offset } }) => packed.push((*offset, *key, *facts)),
                None => {}
            }
        }
        packed.sort_unstable_by_key(|(offset, _, _)| *offset);
        if packed.is_empty() {
            return found;
        }
        let Ok(mut file) = File::open(&self.path) else {
            return found;
        };
        for (offset, key, facts) in packed {
            match read_packed(&mut file, offset, &facts) {
                Ok(Some(bytes)) => found.push(CachedPixels { key, width: facts.width, height: facts.height, bytes }),
                Ok(None) => {
                    self.entries.remove(&key);
                    self.changed = true;
                }
                Err(_) => {}
            }
        }
        found
    }
}

/// The pixels of an entry at `offset` in `file`, or `None` when they do not
/// match the entry's content hash.
pub(super) fn read_packed(file: &mut File, offset: u64, facts: &IconFacts) -> io::Result<Option<Vec<u8>>> {
    let length = usize::try_from(facts.byte_length()).map_err(io::Error::other)?;
    file.seek(SeekFrom::Start(offset))?;
    let mut bytes = vec![0; length];
    file.read_exact(&mut bytes)?;
    Ok((content_hash(&bytes) == facts.content_hash).then_some(bytes))
}
