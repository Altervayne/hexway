//! Resting the UI thread while it still answers what is sent to it. Explorer
//! sends the bars `ABN_*` notifications while it lays out its appbars and
//! waits for each answer, so a thread that waits on the shell with a plain
//! sleep would hold Explorer up. A rest wakes for every sent message,
//! services it, and leaves every posted message queued for the message loop.

// -- Std Imports --
use std::time::Duration;

// -- Windows Imports --
use windows::Win32::Foundation::WAIT_FAILED;
use windows::Win32::UI::WindowsAndMessaging::{
    MSG, MWMO_NONE, MsgWaitForMultipleObjectsEx, PM_NOREMOVE, PM_QS_SENDMESSAGE, PeekMessageW, QS_SENDMESSAGE,
};

/// Rest until a message is sent to this thread or `limit` passes, servicing
/// what was sent.
pub(super) fn rest_answering_sent(limit: Duration) {
    let milliseconds = u32::try_from(limit.as_millis()).unwrap_or(u32::MAX);
    // SAFETY: waits on this thread's own queue, with no handles, for a sent
    // message or the timeout.
    let status = unsafe { MsgWaitForMultipleObjectsEx(None, milliseconds, QS_SENDMESSAGE, MWMO_NONE) };
    if status == WAIT_FAILED {
        // Never let a caller poll in a tight loop when the queue cannot be
        // waited on.
        std::thread::sleep(limit);
        return;
    }
    let mut message = MSG::default();
    // SAFETY: services the messages sent to this thread; with only sent
    // messages in its filter it retrieves and removes nothing posted.
    unsafe {
        let _ = PeekMessageW(&mut message, None, 0, 0, PM_NOREMOVE | PM_QS_SENDMESSAGE);
    }
}
