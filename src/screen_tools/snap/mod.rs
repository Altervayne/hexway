//! The pure part of saving what Hexsnap captures: the names files are saved
//! under and which leftovers are old enough to sweep (`file_name`), cutting a
//! region or the whole desktop out of the frozen frames (`crop`), and which
//! window, child rectangle or window with a display affinity lies where
//! (`window_hits`).

// Submodules.
pub(super) mod crop;
pub(super) mod file_name;
pub(super) mod window_hits;
