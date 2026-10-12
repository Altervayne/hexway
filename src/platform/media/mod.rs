//! Media sessions through WinRT, for the media worker: the players that
//! publish to Windows' media controls, which one Windows calls current (the
//! one the media keys control), each one's title, artist, art, playback and
//! timeline, and the transport commands. Everything lives on the worker in
//! the multithreaded apartment; every handler only nudges it, and every call
//! that answers later is waited for with a limit.

// Submodules.
mod media_art;
mod media_reading;
mod media_sessions;
mod watched_session;

// -- Windows Imports --
use windows::Win32::System::SystemInformation::GetSystemTimeAsFileTime;

#[cfg(test)]
pub use media_reading::ArtReading;
pub use media_reading::{
    MediaAction, MediaReading, PlaybackState, SessionReading, TimelineReading,
};
pub use media_sessions::MediaSessions;

/// The time now, in 100 ns ticks since 1601 in UTC: the clock a session's
/// last update is stamped with.
pub fn system_ticks() -> i64 {
    // SAFETY: reads the system clock; no pointer is involved.
    let time = unsafe { GetSystemTimeAsFileTime() };
    ((u64::from(time.dwHighDateTime) << 32) | u64::from(time.dwLowDateTime)) as i64
}
