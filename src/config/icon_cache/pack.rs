//! The icon pack in memory: an index of every entry, its facts and where its
//! pixels lie in the file, plus the pixels stored since the last save. Pixels
//! already in the file are never held; they are read by offset when asked.

// -- Std Imports --
use std::collections::HashMap;
use std::path::PathBuf;

// -- Crate Imports --
use super::format::{CachedKind, IconFacts, PackEnvironment, content_hash};

/// Pixels handed in to be kept: premultiplied BGRA, top row first. Boxed as
/// bytes alone, so the caller's own image type is held without a copy.
pub type HeldPixels = Box<dyn AsRef<[u8]> + Send>;

/// Days after which an icon is read again from its source even though its
/// stamp is unchanged, to catch what no stamp sees.
#[cfg_attr(not(test), expect(dead_code, reason = "nothing checks a cached icon against its source yet"))]
pub const FULL_CHECK_DAYS: u32 = 7;

/// Where an entry's pixels are.
pub(super) enum PixelHome {
    /// In the pack file, at this byte offset.
    Packed { offset: u64 },
    /// Stored since the last save.
    Pending(HeldPixels),
}

/// One entry of the index.
pub(super) struct IndexEntry {
    pub(super) facts: IconFacts,
    pub(super) home: PixelHome,
}

/// The icon pack: the index of `icons.bin` and what changed since it was
/// read or last saved.
pub struct IconPack {
    pub(super) path: PathBuf,
    pub(super) entries: HashMap<u64, IndexEntry>,
    /// What icons are drawn under now.
    pub(super) environment: PackEnvironment,
    /// What the next save writes in the header. It stays the old environment
    /// while a full recheck is due, so a run cut short before the recheck
    /// finishes leaves it due for the next run.
    pub(super) written_environment: PackEnvironment,
    pub(super) changed: bool,
}

/// An icon read from its source, to be kept under its key.
pub struct NewIcon {
    pub source_hash: u64,
    pub kind: CachedKind,
    pub pixels: u32,
    pub stamp: [u64; 2],
    pub width: u32,
    pub height: u32,
    pub bytes: HeldPixels,
    /// Today, in days since 1970-01-01.
    pub day: u32,
}

/// An entry's pixels as read back: premultiplied BGRA, top row first.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CachedPixels {
    pub key: u64,
    pub width: u32,
    pub height: u32,
    pub bytes: Vec<u8>,
}

impl IconPack {
    /// A pack with no entries, saved to `path`.
    pub fn empty(path: PathBuf, environment: PackEnvironment) -> IconPack {
        IconPack { path, entries: HashMap::new(), environment, written_environment: environment, changed: false }
    }

    /// Whether the OS build or the theme changed since the pack was written,
    /// so every entry may draw differently from its source now.
    pub fn full_recheck_due(&self) -> bool {
        self.written_environment != self.environment
    }

    /// Every entry has been read again from its source under the current
    /// environment; the next save writes it in the header.
    #[cfg_attr(not(test), expect(dead_code, reason = "nothing checks a cached icon against its source yet"))]
    pub fn finish_full_recheck(&mut self) {
        if self.full_recheck_due() {
            self.written_environment = self.environment;
            self.changed = true;
        }
    }

    pub fn facts(&self, key: u64) -> Option<&IconFacts> {
        self.entries.get(&key).map(|entry| &entry.facts)
    }

    pub fn entry_count(&self) -> usize {
        self.entries.len()
    }

    /// Whether anything changed since the pack was read or last saved.
    pub fn has_changes(&self) -> bool {
        self.changed
    }

    /// Keep `icon` under `key`, replacing what was there. Refused, with
    /// `false`, when the size does not fit the box or the bytes are not four
    /// a pixel.
    pub fn store(&mut self, key: u64, icon: NewIcon) -> bool {
        let bytes: &[u8] = (*icon.bytes).as_ref();
        let facts = IconFacts {
            source_hash: icon.source_hash,
            kind: icon.kind,
            pixels: icon.pixels,
            stamp: icon.stamp,
            width: icon.width,
            height: icon.height,
            content_hash: content_hash(bytes),
            last_used_day: icon.day,
            full_check_day: icon.day,
        };
        if !facts.has_sane_size() || facts.byte_length() != bytes.len() as u64 {
            return false;
        }
        self.entries.insert(key, IndexEntry { facts, home: PixelHome::Pending(icon.bytes) });
        self.changed = true;
        true
    }

    /// The icon under `key` was drawn on `day`.
    pub fn touch(&mut self, key: u64, day: u32) {
        if let Some(entry) = self.entries.get_mut(&key)
            && entry.facts.last_used_day != day
        {
            entry.facts.last_used_day = day;
            self.changed = true;
        }
    }

    /// The source of the icon under `key` changed its stamp on `day` but
    /// still draws the same pixels. The full check day is left as it is.
    #[cfg_attr(not(test), expect(dead_code, reason = "nothing checks a cached icon against its source yet"))]
    pub fn restamp(&mut self, key: u64, stamp: [u64; 2], day: u32) {
        if let Some(entry) = self.entries.get_mut(&key) {
            entry.facts.stamp = stamp;
            entry.facts.last_used_day = day;
            self.changed = true;
        }
    }

    /// The icon under `key` was read again from its source on `day`, whatever
    /// its stamp said, and drew the pixels the pack holds.
    #[cfg_attr(not(test), expect(dead_code, reason = "nothing checks a cached icon against its source yet"))]
    pub fn mark_fully_checked(&mut self, key: u64, day: u32) {
        if let Some(entry) = self.entries.get_mut(&key)
            && entry.facts.full_check_day != day
        {
            entry.facts.full_check_day = day;
            self.changed = true;
        }
    }

    /// The keys, in order, whose last full check is `FULL_CHECK_DAYS` or
    /// more before `today`. A day after `today` (the clock moved back) is
    /// not due.
    #[cfg_attr(not(test), expect(dead_code, reason = "nothing checks a cached icon against its source yet"))]
    pub fn due_full_check(&self, today: u32) -> Vec<u64> {
        let mut due: Vec<u64> = self
            .entries
            .iter()
            .filter(|(_, entry)| today.saturating_sub(entry.facts.full_check_day) >= FULL_CHECK_DAYS)
            .map(|(key, _)| *key)
            .collect();
        due.sort_unstable();
        due
    }

    /// Drop the entry under `key`.
    #[cfg_attr(not(test), expect(dead_code, reason = "nothing checks a cached icon against its source yet"))]
    pub fn forget(&mut self, key: u64) {
        self.changed |= self.entries.remove(&key).is_some();
    }
}
