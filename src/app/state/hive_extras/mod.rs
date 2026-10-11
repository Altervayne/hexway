//! The hive conveniences around the shipped hives: a hive of every window on
//! a bar's screen in one choice, a button dropped on another or on a hive,
//! a hive's own icon, its member rows on a Wide bar, the line under its
//! members while its card is up, Pick for a member bound by guess, and the
//! second look a placed member gets once the switch that placed it is done.

// Submodules.
mod all_on_screen;
mod drag_merge;
mod hive_icon;
mod member_pick;
mod member_underline;
mod settle;
mod wide_rows;

pub(super) use drag_merge::DragMerge;
pub(super) use settle::HiveSettle;
pub(super) use wide_rows::{WideHives, narrowed};
