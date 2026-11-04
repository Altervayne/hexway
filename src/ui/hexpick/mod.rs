//! Hexpick, the colour picker, as drawn: its overlay on each screen with the
//! loupe and the instrument bar (`pick_overlay`), and the text a picked
//! colour is copied as (`colour_text`).

// Submodules.
mod colour_text;
mod pick_overlay;

pub use colour_text::colour_text;
pub use pick_overlay::{PickControl, PickPainter, PickScreen, pick_control};
