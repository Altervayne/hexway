//! A screen's dock: one plate off the bottom edge holding Start, the hives
//! and the apps as large icons, with their marks in the plate's foot. Its row
//! is laid out here and returned as any bar's layout, so hit areas, drags,
//! tips and breaths read it as they read every bar. Its icons grow under the
//! pointer (`magnify`, `magnifier`), and its plate spreads to the screen's
//! sides (`spread`), over that same layout.

// Submodules.
mod draw;
mod icons;
mod lay;
#[cfg(test)]
pub(super) mod lay_tests;
mod magnifier;
mod magnifier_pointer;
#[cfg(test)]
mod magnifier_room_tests;
#[cfg(test)]
mod magnifier_state_tests;
#[cfg(test)]
mod magnifier_tests;
mod magnify;
#[cfg(test)]
mod magnify_cost_tests;
mod marks;
mod metrics;
#[cfg(test)]
mod reorder_tests;
mod spread;
#[cfg(test)]
mod start_tests;
#[cfg(test)]
pub(super) mod spread_tests;
mod tile;

pub(in crate::ui) use draw::dock_logo_side;
pub use magnify::DOCK_REACH;
pub(in crate::ui) use magnify::GROWN as DOCK_GROWN;
pub(in crate::ui) use metrics::dock_tile_shape;
pub(super) use draw::{draw_dock_button, draw_dock_shadows, draw_dock_start};
pub use {magnifier::Magnify, magnifier_pointer::PointerPlace};
pub(super) use magnifier::Magnifier;
pub(super) use lay::{DockSlot, lay_out};
pub(super) use marks::front_line_rect;
pub(super) use metrics::{DOCK_HEADROOM, DOCK_WINDOW, DockPlate, IconStep, back_plate, back_plate_rect, dock_shape, tile_rect};
pub(super) use spread::Spread;
