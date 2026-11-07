//! Media Foundation started on the recording thread for as long as the
//! recording lives, and shut down after every object made under it.

// -- Std Imports --
use std::marker::PhantomData;

// -- Windows Imports --
use windows::Win32::Media::MediaFoundation::{MF_VERSION, MFSTARTUP_LITE, MFShutdown, MFStartup};

// -- Crate Imports --
use super::{RecordingFailure, RecordingStep, failed_at};

/// Media Foundation started on this thread, shut down when dropped, after
/// every object made under it. Not `Send`.
pub(super) struct MediaFoundation {
    _not_send: PhantomData<*const ()>,
}

impl MediaFoundation {
    pub(super) fn start() -> Result<MediaFoundation, RecordingFailure> {
        // SAFETY: balanced by the `MFShutdown` of `drop`; without sockets,
        // which a local file never needs.
        unsafe { MFStartup(MF_VERSION, MFSTARTUP_LITE) }.map_err(failed_at(RecordingStep::MediaStart))?;
        Ok(MediaFoundation { _not_send: PhantomData })
    }
}

impl Drop for MediaFoundation {
    fn drop(&mut self) {
        // SAFETY: balances the successful `MFStartup` of `start`.
        let _ = unsafe { MFShutdown() };
    }
}
