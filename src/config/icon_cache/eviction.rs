//! Which entries a save keeps: entries unused for `UNUSED_DAYS` or more go
//! first, then the least recently used, until the file fits its cap. Ties go
//! by key, so the same index always keeps the same entries.

// -- Crate Imports --
use super::format::{HEAD_BYTES, HEADER_BYTES};

/// Days without a draw after which an entry is dropped whatever the room.
pub(super) const UNUSED_DAYS: u32 = 30;

/// An entry as eviction weighs it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Candidate {
    pub(super) key: u64,
    pub(super) last_used_day: u32,
    pub(super) byte_length: u64,
}

/// The keys to keep, in key order, so the file they make is at most
/// `cap_bytes` long. A last-used day after `today` (the clock moved back)
/// counts as today.
pub(super) fn kept_keys(mut candidates: Vec<Candidate>, today: u32, cap_bytes: u64) -> Vec<u64> {
    candidates.retain(|candidate| today.saturating_sub(candidate.last_used_day) < UNUSED_DAYS);
    // Most recently used first; the tail is what goes.
    candidates.sort_unstable_by_key(|candidate| (std::cmp::Reverse(candidate.last_used_day.min(today)), candidate.key));
    let mut total = HEADER_BYTES;
    let mut kept: Vec<u64> = Vec::with_capacity(candidates.len());
    for candidate in candidates {
        let size = HEAD_BYTES.saturating_add(candidate.byte_length);
        if total.saturating_add(size) > cap_bytes {
            break;
        }
        total += size;
        kept.push(candidate.key);
    }
    kept.sort_unstable();
    kept
}
