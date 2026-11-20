//! Saving the pack: the kept entries are written to `icons.<pid>.tmp` beside
//! it, synced, then renamed over `icons.bin`, which replaces it whole or not
//! at all. Pixels already in the old file are carried over one entry at a
//! time, checked against their content hash on the way. A save that fails at
//! any step leaves the old file and the pack's changes in place.

// -- Std Imports --
use std::collections::HashMap;
use std::fs::{File, OpenOptions};
use std::io::{self, BufWriter, IntoInnerError, Seek, SeekFrom, Write};
use std::path::Path;

// -- Crate Imports --
use super::eviction::{Candidate, kept_keys};
use super::format::{COUNT_OFFSET, HEAD_BYTES, HEADER_BYTES, encode_head, encode_header};
use super::load::temporary_path;
use super::pack::{IconPack, PixelHome};
use super::read::read_packed;

/// Why a save left the old pack in place. The pack keeps its changes either
/// way, so a later save tries again.
#[derive(Debug)]
pub enum PackNotSaved {
    /// The temporary file could not be written, or the old pack not opened.
    Unwritten(io::Error),
    /// The temporary file could not replace the pack: another program holds
    /// it open.
    Refused(io::Error),
}

/// What a save did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PackSaved {
    /// Entries now in the file.
    pub kept: usize,
    /// Entries evicted, or dropped because their old pixels were damaged.
    pub dropped: usize,
}

impl IconPack {
    /// Write the pack, evicted down to `cap_bytes` as of `today` (days since
    /// 1970-01-01), over the old file. It writes whether or not anything
    /// changed; the caller saves only when `has_changes` says so.
    pub fn save(&mut self, today: u32, cap_bytes: u64) -> Result<PackSaved, PackNotSaved> {
        let candidates = self
            .entries
            .iter()
            .map(|(key, entry)| Candidate {
                key: *key,
                last_used_day: entry.facts.last_used_day,
                byte_length: entry.facts.byte_length(),
            })
            .collect();
        let kept = kept_keys(candidates, today, cap_bytes);
        let folder = self.path.parent().unwrap_or(Path::new("."));
        let temporary = temporary_path(folder);
        let written = std::fs::create_dir_all(folder).and_then(|()| self.write_pack(&temporary, &kept));
        let offsets = match written {
            Ok(offsets) => offsets,
            Err(error) => {
                let _ = std::fs::remove_file(&temporary);
                return Err(PackNotSaved::Unwritten(error));
            }
        };
        if let Err(error) = std::fs::rename(&temporary, &self.path) {
            let _ = std::fs::remove_file(&temporary);
            return Err(PackNotSaved::Refused(error));
        }
        let before = self.entries.len();
        let mut entries = HashMap::with_capacity(offsets.len());
        for (key, offset) in offsets {
            if let Some(mut entry) = self.entries.remove(&key) {
                entry.home = PixelHome::Packed { offset };
                entries.insert(key, entry);
            }
        }
        self.entries = entries;
        self.changed = false;
        Ok(PackSaved { kept: self.entries.len(), dropped: before - self.entries.len() })
    }

    /// Write the `kept` entries to `temporary`, created new and synced, and
    /// return where each one's pixels landed. The entry count is written
    /// last, once the entries skipped for damage are known.
    fn write_pack(&self, temporary: &Path, kept: &[u64]) -> io::Result<Vec<(u64, u64)>> {
        match std::fs::remove_file(temporary) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
            _ => {}
        }
        let carries_pixels = kept
            .iter()
            .any(|key| matches!(self.entries.get(key), Some(entry) if matches!(entry.home, PixelHome::Packed { .. })));
        // A pack removed under a running app takes its pixels with it: the
        // entries that lived there are dropped and the rest are saved.
        let mut old = match carries_pixels.then(|| File::open(&self.path)) {
            Some(Ok(old)) => Some(old),
            Some(Err(error)) if error.kind() != io::ErrorKind::NotFound => return Err(error),
            Some(Err(_)) | None => None,
        };
        let file = OpenOptions::new().write(true).create_new(true).open(temporary)?;
        let mut writer = BufWriter::new(file);
        writer.write_all(&encode_header(self.written_environment, 0))?;
        let mut position = HEADER_BYTES;
        let mut offsets = Vec::with_capacity(kept.len());
        for key in kept {
            let Some(entry) = self.entries.get(key) else {
                continue;
            };
            let carried;
            let bytes: &[u8] = match (&entry.home, old.as_mut()) {
                (PixelHome::Pending(bytes), _) => (**bytes).as_ref(),
                (PixelHome::Packed { offset }, Some(old)) => match read_packed(old, *offset, &entry.facts) {
                    Ok(Some(bytes)) => {
                        carried = bytes;
                        &carried
                    }
                    // Damaged or unreadable pixels are dropped; the source
                    // gives them again.
                    Ok(None) | Err(_) => continue,
                },
                (PixelHome::Packed { .. }, None) => continue,
            };
            writer.write_all(&encode_head(*key, &entry.facts))?;
            writer.write_all(bytes)?;
            position += HEAD_BYTES;
            offsets.push((*key, position));
            position += bytes.len() as u64;
        }
        let mut file = writer.into_inner().map_err(IntoInnerError::into_error)?;
        let count = u32::try_from(offsets.len()).map_err(io::Error::other)?;
        file.seek(SeekFrom::Start(COUNT_OFFSET))?;
        file.write_all(&count.to_le_bytes())?;
        file.sync_all()?;
        Ok(offsets)
    }
}
