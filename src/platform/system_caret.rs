//! The system caret, kept hidden at the caret of the field being typed in.
//! Hexway draws its own caret; this one is never shown, but the input
//! method's composition and candidate windows place themselves by it, and the
//! Magnifier follows it. A thread has one caret: it belongs to one window at
//! a time and goes before that window does.

// -- Std Imports --
use std::cell::Cell;

// -- Windows Imports --
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::{CreateCaret, DestroyCaret, SetCaretPos};

// -- Crate Imports --
use super::monitor::ScreenRectangle;
use super::window::WindowHandle;

thread_local! {
    /// The window that owns the caret, while one does.
    static CARET_OWNER: Cell<Option<isize>> = const { Cell::new(None) };
}

impl WindowHandle {
    /// Keep the hidden system caret at `caret` (physical client pixels), or
    /// take it away with `None`.
    pub fn place_system_caret(self, caret: Option<ScreenRectangle>) {
        let own = self.hwnd().0 as isize;
        let owner = CARET_OWNER.with(Cell::get);
        let Some(caret) = caret else {
            if owner == Some(own) {
                // SAFETY: destroys this thread's caret, which this window owns.
                unsafe {
                    let _ = DestroyCaret();
                }
                CARET_OWNER.with(|cell| cell.set(None));
            }
            return;
        };
        if owner != Some(own) {
            // SAFETY: a valid window of this thread; no bitmap, so a solid
            // caret, never shown.
            let created = unsafe {
                CreateCaret(
                    HWND(self.hwnd().0),
                    None,
                    caret.width().max(1),
                    caret.height().max(1),
                )
            };
            if created.is_err() {
                return;
            }
            CARET_OWNER.with(|cell| cell.set(Some(own)));
        }
        // SAFETY: moves this thread's caret within its owner's client area.
        unsafe {
            let _ = SetCaretPos(caret.left, caret.top);
        }
    }
}
