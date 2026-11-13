//! What a store holds as the person sees it: `history.ini` with the spool
//! records not yet folded applied over it by the fold's own rules
//! (`apply`), in memory only, and the removed entries left out. Nothing is
//! written. While no fold can save (a store a newer build wrote, one that
//! cannot be read), the spool keeps growing, so only the newest
//! `MERGED_MOST` records are applied and the rest are said once per read.

// -- Std Imports --
use std::io;
use std::path::Path;

// -- Crate Imports --
use super::apply::apply_records;
use super::spool::scan_spool;
use super::store_read::{StoreRead, read_store};

/// The most spool records a merged read applies, the newest.
pub const MERGED_MOST: usize = 2000;

/// The store in `folder` with its spool applied, at `now` (seconds since
/// 1970 UTC).
pub fn read_history(folder: &Path, now: i64) -> io::Result<StoreRead> {
    read_history_within(folder, now, MERGED_MOST)
}

/// As `read_history`, applying at most the `most` newest records.
pub(super) fn read_history_within(folder: &Path, now: i64, most: usize) -> io::Result<StoreRead> {
    let read = read_store(folder)?;
    let mut records = scan_spool(folder).records;
    if records.len() > most {
        eprintln!("hexway: {} history records wait to be folded; the oldest are not shown", records.len());
        records.drain(..records.len() - most);
    }
    Ok(apply_records(read, &records, now).read.without_removed())
}
