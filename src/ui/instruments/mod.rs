//! The instrument kit the screen tools draw over a frozen screen with: the
//! halo hairline and the contrast plate that keep a mark readable on any
//! content, readouts, the frame a frozen screen wears, the instrument bar
//! and its hint (`instrument_bar`, with the state it keeps across frames in
//! `bar_state`, its richer parts in `bar_parts` and a menu hung under it in
//! `bar_menu`, and the snapping magnet both tools' bars carry in
//! `magnet_part`; the hint's list in `hint_list` and its items, read from the
//! shortcut tables, in `hint_items`), the loupe the tools share, where
//! plates go, and where a desktop pixel lands on an overlay. What a capture
//! would take is marked with the dim round it (`dim`), its outline, handles
//! and pin (`selection`) and the guide along a caught edge (`guides`). A
//! recording's dot, Record button and stated toggles are in `record_parts`.

// Submodules.
pub(super) mod bar_menu;
mod bar_parts;
pub(super) mod bar_state;
pub(super) mod contrast_plate;
pub(super) mod dim;
pub(super) mod frame_space;
pub(super) mod guides;
pub(super) mod halo_line;
pub(super) mod hint_items;
pub(super) mod hint_list;
#[cfg(test)]
mod hint_tests;
pub(super) mod instrument_bar;
pub(super) mod loupe;
pub(super) mod magnet_part;
pub(super) mod placement;
pub(super) mod readout;
pub(super) mod record_parts;
pub(super) mod screen_mark;
pub(super) mod selection;
