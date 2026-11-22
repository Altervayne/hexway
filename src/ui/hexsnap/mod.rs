//! Hexsnap, the screen capture, as drawn: its overlay on each screen with the
//! dim, what a capture would take and the bar (`capture_overlay`), the bar's
//! parts and what a click on one asks for (`mode_bar`, and on a held area
//! `held_photo_bar` or, for a video, `pre_record_bar`, laid out and drawn in
//! `held_bar`), the plate naming what would be taken (`snap_readout`,
//! with a control's role in `role_words`), and the chip a capture leaves
//! behind (`capture_chip`, its buttons in `capture_chip_actions`, with a
//! recording's faces in `record_chip`). A
//! recording's chrome is drawn here too: its border (`record_border`), its
//! countdown (`countdown_face`) and its control bar (`record_bar`, painted
//! by `record_bar_paint`).

// Submodules.
#[cfg(test)]
mod bar_fit_tests;
mod capture_chip;
mod capture_chip_actions;
mod capture_overlay;
mod countdown_face;
mod held_bar;
mod held_photo_bar;
mod mode_bar;
mod pre_record_bar;
mod record_bar;
mod record_bar_paint;
mod record_border;
mod record_chip;
mod role_words;
mod snap_readout;
#[cfg(test)]
mod snap_hint_tests;

#[cfg(test)]
pub use capture_chip::card_fits;
pub use capture_chip::{CaptureChip, ChipAction, ChipFace, NoteMark, THUMBNAIL, chip_size};
pub use capture_overlay::{CapturePainter, CaptureScreen};
pub use countdown_face::{FACE_SIDE, draw_countdown_face};
pub use mode_bar::{SnapControl, snap_control, snap_shortcut};
pub use pre_record_bar::{HeldFacts, pre_record_folded};
pub use record_bar::{MARGIN as RECORD_BAR_MARGIN, RecordBar, RecordBarAction, RecordBarFace, record_bar_size};
pub use record_border::{BORDER, StripSide, draw_record_strip};
pub use record_chip::{RecordEnd, SavedAfter, file_size_words, length_words, record_chip_face, size_words};
