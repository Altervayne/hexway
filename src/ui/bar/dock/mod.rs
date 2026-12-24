//! A screen's dock: one plate off the bottom edge holding Start, the hives
//! and the apps as large icons, with their marks in the plate's foot. Its row
//! is laid out here and returned as any bar's layout, so hit areas, drags,
//! tips and breaths read it as they read every bar.

// Submodules.
mod draw;
mod icons;
mod lay;
#[cfg(test)]
pub(super) mod lay_tests;
mod marks;
mod metrics;
mod tile;

pub(in crate::ui) use draw::dock_logo_side;
pub(in crate::ui) use metrics::dock_tile_shape;
pub(super) use draw::{draw_dock_button, draw_dock_shadows, draw_dock_start};
pub(super) use lay::{DockSlot, lay_out};
pub(super) use marks::front_line_rect;
pub(super) use metrics::{DOCK_OVERHANG, IconStep, back_plate, back_plate_rect, dock_shape};
