//! Waiting for the compositor's next pass. A window hidden a moment ago is
//! still in the last composed frame until the desktop composes again, so a
//! grab taken before then would still show it.

// -- Windows Imports --
use windows::Win32::Graphics::Dwm::DwmFlush;

/// Block until the desktop has composed once more. Returns false when the
/// compositor does not answer, and the grab goes ahead without the wait.
pub fn flush_composition() -> bool {
    // SAFETY: a call with no arguments that waits on the compositor.
    unsafe { DwmFlush() }.is_ok()
}
