//! Hexsnap, the screen capture, as drawn: its overlay on each screen with the
//! dim, what a capture would take and the bar (`capture_overlay`), the bar's
//! parts and what a click on one asks for (`mode_bar`), the plate naming
//! what would be taken (`snap_readout`, with a control's role in
//! `role_words`), and the chip a capture leaves
//! behind (`capture_chip`).

// Submodules.
mod capture_chip;
mod capture_overlay;
mod mode_bar;
mod role_words;
mod snap_readout;
#[cfg(test)]
mod snap_hint_tests;

pub use capture_chip::{CaptureChip, ChipAction, ChipFace, NoteMark, THUMBNAIL, chip_size};
pub use capture_overlay::{CapturePainter, CaptureScreen};
pub use mode_bar::{SnapControl, snap_control, snap_shortcut};
