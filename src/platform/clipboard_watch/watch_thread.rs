//! The watch's thread: a message-only window that Windows reports each
//! clipboard change to, and the waits on the thread's own queue. The window
//! lives and dies on this thread; it takes no broadcasts and is never shown.

// -- Std Imports --
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

// -- Windows Imports --
use windows::Win32::Foundation::{HWND, WAIT_FAILED};
use windows::Win32::System::DataExchange::{AddClipboardFormatListener, RemoveClipboardFormatListener};
use windows::Win32::System::Threading::INFINITE;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DestroyWindow, DispatchMessageW, HWND_MESSAGE, MSG, MWMO_INPUTAVAILABLE, MsgWaitForMultipleObjectsEx,
    PM_REMOVE, PeekMessageW, QS_ALLINPUT, WINDOW_EX_STYLE, WINDOW_STYLE, WM_CLIPBOARDUPDATE, WM_QUIT,
};
use windows::core::{PCWSTR, w};

// -- Crate Imports --
use super::look::held_at_start;
use super::source::WindowsClipboard;
use super::watch_loop::{ChangeWait, Woken, watch_clipboard};
use super::{Shared, WatchOrder, WatchRefused};
use crate::platform::{SystemEvent, most_recent_error_code};

/// A message-only window of the calling thread, destroyed when this drops.
pub(super) struct MessageWindow(pub(super) HWND);

impl MessageWindow {
    /// A window of a class Windows itself registers, so no window procedure
    /// of Hexway's is called.
    pub(super) fn create() -> Result<MessageWindow, u32> {
        // SAFETY: a system class and no pointers that outlive the call; the
        // window is this thread's and `drop` destroys it here.
        let window = unsafe {
            CreateWindowExW(
                WINDOW_EX_STYLE(0),
                w!("STATIC"),
                PCWSTR::null(),
                WINDOW_STYLE(0),
                0,
                0,
                0,
                0,
                Some(HWND_MESSAGE),
                None,
                None,
                None,
            )
        };
        window.map(MessageWindow).map_err(|_| most_recent_error_code())
    }
}

impl Drop for MessageWindow {
    fn drop(&mut self) {
        // SAFETY: the window this value created, destroyed once, on the thread
        // that made it: a raw handle keeps this value from crossing threads.
        let _ = unsafe { DestroyWindow(self.0) };
    }
}

/// The report of every clipboard change to one window.
struct Listener(HWND);

impl Listener {
    fn add(window: &MessageWindow) -> Result<Listener, u32> {
        // SAFETY: registers this thread's own window, unregistered on drop.
        match unsafe { AddClipboardFormatListener(window.0) } {
            Ok(()) => Ok(Listener(window.0)),
            Err(_) => Err(most_recent_error_code()),
        }
    }
}

impl Drop for Listener {
    fn drop(&mut self) {
        // SAFETY: the window registered in `add`, which outlives this value.
        let _ = unsafe { RemoveClipboardFormatListener(self.0) };
    }
}

/// The body of the watch's thread. `shared` takes the window's bits once it
/// listens, or hears that it cannot.
pub(super) fn run_clipboard_thread(shared: &Shared, wake: &dyn Fn(SystemEvent)) {
    // The listener is the last made here, so it drops before its window.
    let made = MessageWindow::create().and_then(|window| {
        let clipboard = WindowsClipboard::new(window.0)?;
        let listener = Listener::add(&window)?;
        // Once every change is reported: a copy made from here on is heard of.
        let held = held_at_start(&clipboard);
        Ok((window, clipboard, held, listener))
    });
    match made {
        Ok((window, clipboard, held, _listener)) => {
            // Stored before the first wait looks for a stop and for orders.
            shared.window.store(window.0.0 as isize, Ordering::SeqCst);
            watch_clipboard(shared, (&clipboard, &clipboard), &QueueWait { shared }, wake, held);
        }
        Err(code) => {
            shared.failed.store(true, Ordering::SeqCst);
            eprintln!("hexway: the clipboard is not recorded: {}", WatchRefused::WindowsFailed(code));
        }
    }
}

/// Waiting on this thread's message queue.
struct QueueWait<'a> {
    shared: &'a Shared,
}

impl QueueWait<'_> {
    /// What the messages waiting now say, or `None` when they say nothing.
    fn drain(&self) -> Option<Woken> {
        let mut message = MSG::default();
        // SAFETY: pulls messages from this thread's own queue into a local.
        while unsafe { PeekMessageW(&mut message, None, 0, 0, PM_REMOVE) }.as_bool() {
            match message.message {
                WM_QUIT => return Some(Woken::Stopped),
                WM_CLIPBOARDUPDATE => return Some(Woken::Changed),
                _ => {
                    // SAFETY: a message just pulled, for a window of this
                    // thread.
                    unsafe {
                        DispatchMessageW(&message);
                    }
                }
            }
        }
        None
    }
}

impl ChangeWait for QueueWait<'_> {
    fn wait(&self, limit: Option<Duration>) -> Woken {
        let deadline = limit.map(|limit| Instant::now() + limit);
        loop {
            if self.shared.stopping() {
                return Woken::Stopped;
            }
            if let Some(woken) = self.drain() {
                return woken;
            }
            if let Some(WatchOrder::Look) = self.shared.take_order() {
                return Woken::Changed;
            }
            if limit.is_none() && self.shared.write_waits() {
                return Woken::Asked;
            }
            let left = deadline.map(|deadline| deadline.saturating_duration_since(Instant::now()));
            let milliseconds = match left {
                Some(Duration::ZERO) => return Woken::TimedOut,
                // Rounded up, so the last part of a millisecond is no spin.
                Some(left) => left.as_millis() as u32 + 1,
                None => INFINITE,
            };
            // SAFETY: waits on this thread's own queue and no handle. A
            // message already there ends the wait at once.
            let woken = unsafe { MsgWaitForMultipleObjectsEx(None, milliseconds, QS_ALLINPUT, MWMO_INPUTAVAILABLE) };
            if woken == WAIT_FAILED {
                eprintln!("hexway: the clipboard is no longer watched: its thread cannot wait");
                return Woken::Stopped;
            }
        }
    }
}
