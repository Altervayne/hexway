//! The hive conveniences around the shipped hives: a hive of every window on
//! a bar's screen in one choice, a button dropped on another or on a hive,
//! a hive's own icon, its member rows on a Wide bar, the line under its
//! members while its card is up, Pick for a member bound by guess, the
//! second look a placed member gets once the switch that placed it is done,
//! and the places equal members compete by.

// Submodules.
mod all_on_screen;
mod drag_merge;
mod hive_icon;
mod member_names;
mod member_pick;
mod member_underline;
mod place_spots;
mod settle;
mod wide_rows;
mod window_hive_rows;

pub(super) use drag_merge::DragMerge;
pub(super) use place_spots::SpotsMemo;
pub(super) use settle::HiveSettle;
pub(super) use wide_rows::{WideHives, narrowed};
