//! Media Foundation started on a thread that records, plays or reads media
//! for as long as that work lives, and shut down after every object made
//! under it.

// -- Std Imports --
use std::marker::PhantomData;

// -- Windows Imports --
use windows::Win32::Media::MediaFoundation::{MF_VERSION, MFSTARTUP_LITE, MFShutdown, MFStartup};

// -- Crate Imports --
use super::{RecordingFailure, RecordingStep, failed_at};

/// Media Foundation started on this thread, shut down when dropped, after
/// every object made under it. Not `Send`.
pub(in crate::platform) struct MediaFoundation {
    _not_send: PhantomData<*const ()>,
}

impl MediaFoundation {
    pub(in crate::platform) fn start() -> Result<MediaFoundation, RecordingFailure> {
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
