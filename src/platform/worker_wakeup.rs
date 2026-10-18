//! The seam a background worker wakes the UI thread through: `WorkerPoster`
//! posts a `WorkerMessage` or a pending-event signal to one window, and
//! `WakeupPostError` says the post failed.

// -- Std Imports --
use std::error::Error as StandardError;
use std::fmt::{self, Display, Formatter};

// -- Windows Imports --
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::PostMessageW;

// -- Crate Imports --
use super::reserved_messages::{WATCH_SIGNAL_MESSAGE, WORKER_MESSAGE};
use super::system_event::SystemEvent;
use super::window::WindowHandle;

// ##################
// # Worker payload #
// ##################

/// A message posted from a background worker to wake the UI thread, delivered to
/// `WindowEventHandler::on_worker_message`. The meaning of `code` and `payload`
/// belongs to the layer above; `platform` only carries them.
#[derive(Clone, Copy, Debug)]
pub struct WorkerMessage {
    pub code: u32,
    pub payload: usize,
}

// ###########################
// # UI-thread wakeup poster #
// ###########################
//
// A worker runs off the UI thread, so it can hold neither an `HWND` (a `!Send`
// raw-pointer newtype) nor any other windows-rs type; the boundary keeps those
// inside `platform`. `WorkerPoster` therefore carries the target window as raw
// integer bits and turns them back into an `HWND` only inside `post`, on this
// side of the boundary. The `post` packing here is the exact inverse of the
// `WORKER_MESSAGE` unpack arm in the window procedure.

/// A `Send` handle a background worker holds to wake a specific window's UI
/// thread. Minted on the UI thread via `WindowHandle::worker_poster`, then moved
/// into the worker, which calls `post` to deliver a `WorkerMessage`.
#[derive(Clone, Copy)]
pub struct WorkerPoster {
    /// The target window's raw bits, deliberately an `isize` rather than an
    /// `HWND`: an integer is `Send`, so the poster crosses to a worker thread
    /// without an `unsafe impl Send` on a handle wrapper, and the boundary
    /// invariant (no windows-rs above `platform`) stays literally true. The
    /// bits are an opaque token we never dereference, reconstructed into an
    /// `HWND` only inside `post`; a stale one merely fails the post, never UB.
    target_window: isize,
}

impl WorkerPoster {
    /// Post a `WorkerMessage` to the target window's queue, waking its UI thread.
    /// Uses `PostMessageW`, which is asynchronous and thread-safe: it enqueues
    /// and returns at once without waiting on the UI thread, so a post racing
    /// shutdown never blocks the worker (a synchronous `SendMessage` would
    /// instead deadlock the join that runs after the pump has stopped). A
    /// destroyed or otherwise invalid target makes `PostMessageW` return `FALSE`,
    /// surfaced here as `WakeupPostError`: defined and harmless (a single lost
    /// sample), and distinct enough for the caller to tell a transiently full
    /// queue from a terminally gone window.
    pub fn post(&self, message: WorkerMessage) -> Result<(), WakeupPostError> {
        // Rebuild the handle from the stored bits only here, inside the boundary.
        let window = HWND(self.target_window as *mut core::ffi::c_void);
        // The exact inverse of the `WORKER_MESSAGE` unpack arm, which reads
        // `code: wparam.0 as u32` and `payload: lparam.0 as usize`.
        let wparam = WPARAM(message.code as usize);
        let lparam = LPARAM(message.payload as isize);
        // SAFETY: `PostMessageW` only enqueues the message onto the target's
        // queue; it neither dereferences the window nor blocks the caller. An
        // invalid `window` returns an error instead of causing undefined
        // behaviour, so reconstructing the handle from bits is sound.
        let posted = unsafe { PostMessageW(Some(window), WORKER_MESSAGE, wparam, lparam) };
        posted.map_err(|_| WakeupPostError)
    }

    /// Signal the target window with an event it delivers as a pending system
    /// event: after the handler call in progress, never inside one, so the
    /// re-entrancy guard can never drop it the way it drops a nested
    /// `WORKER_MESSAGE`. Signals of one event not yet delivered coalesce. Only
    /// the host acts on a signal.
    pub fn post_signal(&self, event: SystemEvent) -> Result<(), WakeupPostError> {
        let window = HWND(self.target_window as *mut core::ffi::c_void);
        let wparam = WPARAM(event.bit() as usize);
        // SAFETY: as in `post`, the call only enqueues; an invalid window fails
        // the post.
        let posted = unsafe { PostMessageW(Some(window), WATCH_SIGNAL_MESSAGE, wparam, LPARAM(0)) };
        posted.map_err(|_| WakeupPostError)
    }
}

impl WorkerPoster {
    /// A poster for the window whose raw bits are `target_window`, for a
    /// callback of Windows' that was handed them as its context.
    pub(super) fn for_bits(target_window: isize) -> WorkerPoster {
        WorkerPoster { target_window }
    }

    /// A poster with no window, for a worker's test: its wakes go to the
    /// posting thread's own queue, which nothing reads.
    #[cfg(test)]
    pub fn nowhere() -> WorkerPoster {
        WorkerPoster { target_window: 0 }
    }
}

impl WindowHandle {
    /// Mint a `Send` poster for this window, to hand to a background worker so it
    /// can wake this UI thread. Called on the UI thread, where the handle lives.
    pub fn worker_poster(self) -> WorkerPoster {
        WorkerPoster {
            target_window: self.hwnd().0 as isize,
        }
    }
}

// ################
// # Wakeup error #
// ################

/// Posting a wakeup to a window failed: `PostMessageW` returned `FALSE`. In
/// practice the target window is gone (destroyed during shutdown) or, far less
/// likely, its message queue is full. It is defined and harmless (a single
/// sample is lost, never more), and `post` returns it so a worker can tell a
/// transiently full queue from a terminally gone window and stop accordingly.
#[derive(Debug)]
pub struct WakeupPostError;

impl Display for WakeupPostError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "failed to post a wakeup message to the target window"
        )
    }
}

impl StandardError for WakeupPostError {}
