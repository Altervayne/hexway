//! Freezing the screens: each screen's pixels grabbed through GDI
//! (`screen_grab`), after the compositor has drawn Hexway's hidden surfaces
//! out of the desktop (`dwm_flush`), and which screens show HDR (`hdr`),
//! which a grab cannot hold.

// Submodules.
mod dwm_flush;
mod hdr;
mod screen_grab;

pub use dwm_flush::flush_composition;
pub use hdr::hdr_screens;
pub use screen_grab::{GrabFailure, grab_screen};
