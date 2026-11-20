//! The icon pack: icons read from the shell, kept on disk across runs in one
//! file, `%LOCALAPPDATA%\Hexway\icons.bin`, so a start draws them without
//! asking the shell again. Only the index lives in memory; pixels are read by
//! offset when asked. The file can always be thrown away: a damaged one reads
//! as fewer entries or none, never as a wrong picture, and every lost entry is
//! read from its source again. No path or name is written, only hashes.
//!
//! The format (`format`), the index read (`load`), pixels read back (`read`),
//! which entries a save keeps (`eviction`) and the save by rename (`save`).

// Submodules.
mod eviction;
mod format;
mod load;
mod pack;
mod read;
mod save;
#[cfg(test)]
mod damage_tests;
#[cfg(test)]
mod pack_tests;
#[cfg(test)]
mod save_tests;

// -- Std Imports --
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

// -- Crate Imports --
#[cfg_attr(not(test), expect(unused_imports, reason = "no worker reads or writes the icon pack yet"))]
pub use format::{CachedKind, IconFacts, PackEnvironment, content_hash};
#[cfg_attr(not(test), expect(unused_imports, reason = "no worker reads or writes the icon pack yet"))]
pub use pack::{CachedPixels, FULL_CHECK_DAYS, IconPack, NewIcon};
#[cfg_attr(not(test), expect(unused_imports, reason = "no worker reads or writes the icon pack yet"))]
pub use save::{PackNotSaved, PackSaved};

/// The largest the pack file grows, in bytes.
pub const ICON_PACK_CAP: u64 = 16 * 1024 * 1024;

const PACK_FILE_NAME: &str = "icons.bin";

/// `%LOCALAPPDATA%\Hexway\icons.bin`, or `None` when the variable is unset.
pub fn icon_pack_path() -> Option<PathBuf> {
    Some(super::hexway_folder("LOCALAPPDATA")?.join(PACK_FILE_NAME))
}

/// The day `now` falls on, in days since 1970-01-01; a clock before then
/// reads as day zero.
pub fn day_number(now: SystemTime) -> u32 {
    let seconds = now.duration_since(UNIX_EPOCH).map_or(0, |since| since.as_secs());
    u32::try_from(seconds / 86_400).unwrap_or(u32::MAX)
}
