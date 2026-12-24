//! Resting the UI thread while it still answers what is sent to it. Explorer
//! sends the bars `ABN_*` notifications while it lays out its appbars and
//! waits for each answer, so a thread that waits on the shell with a plain
//! sleep would hold Explorer up. A rest wakes for every sent message,
//! services it, and leaves every posted message queued for the message loop.
//! One that waits on another thread's work also wakes for its event.

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Windows Imports --
use windows::Win32::Foundation::{HANDLE, WAIT_FAILED};
use windows::Win32::UI::WindowsAndMessaging::{
    MSG, MWMO_NONE, MsgWaitForMultipleObjectsEx, PM_NOREMOVE, PM_QS_SENDMESSAGE, PeekMessageW, QS_SENDMESSAGE,
};

// -- Crate Imports --
use super::explorer_quit::QUIT;

/// Rest until a message is sent to this thread or `limit` passes, servicing
/// what was sent.
pub(super) fn rest_answering_sent(limit: Duration) {
    rest_on(None, limit);
}

/// Rest as `rest_answering_sent` does, also until `event` is signalled; the
/// caller keeps it open meanwhile.
pub(super) fn rest_answering_sent_or(event: HANDLE, limit: Duration) {
    rest_on(Some(&[event]), limit);
}

/// Wait `wait` for Explorer, answering what is sent to this thread
/// throughout; not at all once a quit found Explorer silent.
pub fn pause_answering_sent(wait: Duration) {
    if QUIT.silent() {
        return;
    }
    let began = Instant::now();
    while let Some(left) = wait.checked_sub(began.elapsed()).filter(|left| left.as_millis() > 0) {
        rest_answering_sent(left);
    }
}

fn rest_on(events: Option<&[HANDLE]>, limit: Duration) {
    let milliseconds = u32::try_from(limit.as_millis()).unwrap_or(u32::MAX);
    // SAFETY: waits on this thread's own queue, and on events their caller
    // keeps open, for a sent message, a signal or the timeout.
    let status = unsafe { MsgWaitForMultipleObjectsEx(events, milliseconds, QS_SENDMESSAGE, MWMO_NONE) };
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
