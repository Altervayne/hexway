//! Stopping the hook thread: a quit message posted to its queue ends it, and
//! the hook goes with it. Its owner waits for it until a deadline, never
//! forever; one still running then is let go, and Windows removes its hook
//! as the thread ends, at the process exit at the latest.

// -- Std Imports --
use std::time::Instant;

// -- Windows Imports --
use windows::Win32::Foundation::{LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{PostThreadMessageW, WM_QUIT};

// -- Crate Imports --
use super::WinKeyHook;
use crate::platform::bounded_join::{WATCH_STOP_LIMIT, join_by};

impl WinKeyHook {
    /// Ask the hook thread to end, without waiting.
    pub fn signal_stop(&self) {
        // SAFETY: posts a quit message to the hook thread's queue; no handle.
        unsafe {
            let _ = PostThreadMessageW(self.thread_id, WM_QUIT, WPARAM(0), LPARAM(0));
        }
    }

    /// Wait for the hook thread until `deadline`. Returns whether it was
    /// joined.
    pub fn finish_by(&mut self, deadline: Instant) -> bool {
        let Some(thread) = self.thread.take() else {
            return false;
        };
        let joined = join_by(thread, deadline).is_ok();
        if !joined {
            eprintln!("hexway: the win-key-hook thread did not stop in time; leaving it to the process exit");
        }
        joined
    }
}

impl Drop for WinKeyHook {
    fn drop(&mut self) {
        self.signal_stop();
        self.finish_by(Instant::now() + WATCH_STOP_LIMIT);
    }
}
