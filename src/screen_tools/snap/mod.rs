//! The pure part of saving what Hexsnap captures: the names files are saved
//! under and which leftovers are old enough to sweep (`file_name`), cutting a
//! region or the whole desktop out of the frozen frames (`crop`), and which
//! window, child rectangle or window with a display affinity lies where
//! (`window_hits`). A recording's rules are here too: the area it covers and
//! the size it is encoded at (`record_area`), the free space it needs
//! (`record_space`) and its constant timeline (`record_timeline`).

// Submodules.
pub(super) mod crop;
pub(super) mod file_name;
#[cfg_attr(not(test), expect(dead_code, reason = "nothing records the screen yet"))]
pub(super) mod record_area;
#[cfg_attr(not(test), expect(dead_code, reason = "nothing records the screen yet"))]
pub(super) mod record_space;
#[cfg_attr(not(test), expect(dead_code, reason = "nothing records the screen yet"))]
pub(super) mod record_timeline;
pub(super) mod window_hits;
