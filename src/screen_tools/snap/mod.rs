//! The pure part of Hexsnap: the names files are saved under and which
//! leftovers are old enough to sweep (`file_name`), cutting a region or the
//! whole desktop out of the frozen frames (`crop`), and which window, child
//! rectangle or window with a display affinity lies where (`window_hits`).
//! The overlay's tool is here: its words (`capture_kinds`), what it lights
//! or draws (`selection`), smart selection's levels (`smart_area`) and the
//! steps through them (`box_steps`, with where a lit element's plate stands
//! in `plate_room`), where a drawn side snaps (`window_snap`), the tool over
//! a session (`snap_tool`, its remembered snapping mode in `snapping`,
//! with what its keys ask in `snap_keys` and what it asks of UI Automation
//! in `found_controls`, the roles of what it finds in `control_roles`), the
//! boxes drawn on a frozen screen (`box_index`, from its edges in
//! `box_edges`, kept in `edge_lines`), what taking an area does, holding it
//! first where it can be adjusted (`take_area`, `held_area`, pulled onto
//! lines as drawing is in `held_pull`, the pointer's shape over it in
//! `grip_shape`), and a still's delay (`delay`).
//! Text mode's text, and the size a crop is read at, are in
//! `recognized_text`. A recording's rules are here too: the area it covers
//! and the size it is encoded at (`record_area`), the free space it needs
//! (`record_space`), its constant timeline (`record_timeline`), its
//! countdown (`countdown`), its flow from Record to its end (`record_flow`),
//! where its border and control bar go (`record_chrome`) and its sound laid
//! on the video's time (`audio_fill`, against its clock in `sound_time`),
//! each source apart, then mixed into one track (`audio_mix`), and the
//! rings it draws where the person clicks (`click_rings`). What an edited
//! recording's export writes, its sound included, is worked out in `video`.

// Submodules.
pub(super) mod audio_fill;
pub(super) mod audio_mix;
mod box_edges;
pub(super) mod box_index;
mod box_steps;
#[cfg(test)]
mod box_steps_tests;
pub(super) mod capture_kinds;
pub(super) mod click_rings;
pub(super) mod control_roles;
pub(super) mod countdown;
pub(super) mod crop;
pub(super) mod delay;
mod edge_lines;
pub(super) mod editor;
pub(super) mod file_name;
mod found_controls;
pub(super) mod grip_shape;
mod held_area;
#[cfg(test)]
mod held_photo_tests;
mod held_pull;
#[cfg(test)]
mod held_pull_tests;
mod laid_sound;
mod plate_room;
pub(super) mod pre_record;
pub(super) mod recognized_text;
pub(super) mod record_area;
pub(super) mod record_chrome;
pub(super) mod record_flow;
pub(super) mod record_space;
pub(super) mod record_timeline;
pub(super) mod selection;
pub(super) mod smart_area;
mod snap_keys;
pub(super) mod snap_tool;
mod snapping;
pub(super) mod sound_time;
#[cfg(test)]
mod snap_tool_tests;
pub(super) mod take_area;
pub(super) mod video;
pub(super) mod window_hits;
pub(super) mod window_snap;
