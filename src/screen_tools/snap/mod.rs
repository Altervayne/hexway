//! The pure part of Hexsnap: the names files are saved under and which
//! leftovers are old enough to sweep (`file_name`), cutting a region or the
//! whole desktop out of the frozen frames (`crop`), and which window, child
//! rectangle or window with a display affinity lies where (`window_hits`).
//! The overlay's tool is here: its words (`capture_kinds`), what it lights
//! or draws (`selection`), smart selection's levels (`smart_area`), where a
//! drawn side snaps (`window_snap`), the tool over a session (`snap_tool`,
//! with what its keys ask in `snap_keys`), and a still's delay (`delay`). A
//! recording's rules are here too: the area it covers and the size it is
//! encoded at (`record_area`), the free space it needs (`record_space`) and
//! its constant timeline (`record_timeline`).

// Submodules.
pub(super) mod capture_kinds;
pub(super) mod crop;
pub(super) mod delay;
pub(super) mod file_name;
#[cfg_attr(not(test), expect(dead_code, reason = "nothing records the screen yet"))]
pub(super) mod record_area;
#[cfg_attr(not(test), expect(dead_code, reason = "nothing records the screen yet"))]
pub(super) mod record_space;
#[cfg_attr(not(test), expect(dead_code, reason = "nothing records the screen yet"))]
pub(super) mod record_timeline;
pub(super) mod selection;
pub(super) mod smart_area;
mod snap_keys;
pub(super) mod snap_tool;
#[cfg(test)]
mod snap_tool_tests;
pub(super) mod window_hits;
pub(super) mod window_snap;
