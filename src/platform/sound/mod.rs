//! Sound through Core Audio, for the sound worker: the device enumerator and
//! its notifications, the default output's volume and mute, and the per-app
//! sessions while the mixer is open. Every object lives on the worker that
//! made it, in the multithreaded apartment, and is not `Send`. Every OS
//! callback only calls the worker's nudge, never the objects it came from:
//! the worker reads again on its own thread.

// Submodules.
mod audio_devices;
mod audio_mixer;
mod audio_output;
mod device_names;

// -- Std Imports --
use std::sync::Arc;

pub use audio_devices::{AudioDevices, OutputFault};
pub use audio_mixer::{AudioMixer, MixerReading};
pub use audio_output::{AudioOutput, OutputReading};

/// What an OS callback calls to wake its worker. It may run on any thread,
/// under the OS's own locks, so it only sends.
pub type Nudge = Arc<dyn Fn() + Send + Sync>;

/// What kind of output a device is, for its glyph.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum OutputKind {
    #[default]
    Speakers,
    /// Headphones or a headset.
    Headset,
}

/// Copy a string Core Audio allocated, then free it.
///
/// # Safety
///
/// `text` is null or a string allocated with `CoTaskMemAlloc` that nothing
/// else frees.
pub(super) unsafe fn take_text(text: windows::core::PWSTR) -> Option<String> {
    if text.is_null() {
        return None;
    }
    // SAFETY: the caller's contract: a live, terminated string, freed once.
    unsafe {
        let copied = text.to_string().ok();
        windows::Win32::System::Com::CoTaskMemFree(Some(text.0 as *const core::ffi::c_void));
        copied
    }
}
