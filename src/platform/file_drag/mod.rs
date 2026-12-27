//! Files dragged between Hexway and other programs by OLE: a window that takes
//! links to the files dropped on it (`incoming`), and a file of Hexway's shelf
//! dragged out of it (`outgoing`). What lies where its program deletes it later
//! is held open meanwhile (`held`). Nothing here writes, moves or deletes a
//! file.

// Submodules.
mod held;
mod incoming;
mod outgoing;

pub use held::{HeldFile, ZONE_STREAM, any_lies_in, hold_files_in, temporary_folders};
pub use incoming::{FileDrag, register_file_drop_target, take_dropped_files, take_file_drag, take_held_files};
pub use outgoing::{DragStop, drag_file_out, file_id_list};

// -- Std Imports --
use std::cell::Cell;
use std::time::Duration;

// -- Windows Imports --
use windows::Win32::Foundation::{HGLOBAL, HWND};
use windows::Win32::System::Com::{DVASPECT_CONTENT, FORMATETC, TYMED_HGLOBAL};
use windows::Win32::System::Memory::{GlobalLock, GlobalSize, GlobalUnlock};
use windows::Win32::UI::HiDpi::GetSystemMetricsForDpi;
use windows::Win32::UI::WindowsAndMessaging::{KillTimer, SM_CXDRAG, SM_CYDRAG, SetTimer};

thread_local! {
    /// A drag of Hexway's own runs on this thread.
    static OWN_DRAG: Cell<bool> = const { Cell::new(false) };
}

/// Marks a drag of Hexway's own for as long as it lives.
struct OwnDrag;

impl OwnDrag {
    fn begin() -> OwnDrag {
        OWN_DRAG.set(true);
        OwnDrag
    }

    fn runs() -> bool {
        OWN_DRAG.get()
    }
}

impl Drop for OwnDrag {
    fn drop(&mut self) {
        OWN_DRAG.set(false);
    }
}

/// A timer of this thread, of no window: any loop that dispatches messages, a
/// drag's own included, runs it. It stops when dropped.
struct ThreadTimer(usize);

impl ThreadTimer {
    /// Run `tick` every `wait`. `None` when Windows has no timer left.
    fn every(wait: Duration, tick: unsafe extern "system" fn(HWND, u32, usize, u32)) -> Option<ThreadTimer> {
        // SAFETY: a timer without a window; `tick` is a function of this
        // program, called on this thread.
        let timer = unsafe { SetTimer(None, 0, wait.as_millis() as u32, Some(tick)) };
        (timer != 0).then_some(ThreadTimer(timer))
    }
}

impl Drop for ThreadTimer {
    fn drop(&mut self) {
        // SAFETY: stops the timer this made, on the same thread.
        let _ = unsafe { KillTimer(None, self.0) };
    }
}

/// How a data object is asked for `format` as a block of memory.
fn in_memory(format: u16) -> FORMATETC {
    FORMATETC { cfFormat: format, ptd: std::ptr::null_mut(), dwAspect: DVASPECT_CONTENT.0, lindex: -1, tymed: TYMED_HGLOBAL.0 as u32 }
}

/// What the block of memory `block` holds.
///
/// # Safety
/// `block` is a live block that nothing frees meanwhile.
pub(super) unsafe fn block_bytes(block: HGLOBAL) -> Option<Vec<u8>> {
    // SAFETY: the caller's contract: it is read while locked, up to the size
    // it has, and never freed here.
    unsafe {
        let source = GlobalLock(block) as *const u8;
        if source.is_null() {
            return None;
        }
        let bytes = std::slice::from_raw_parts(source, GlobalSize(block)).to_vec();
        let _ = GlobalUnlock(block);
        Some(bytes)
    }
}

/// How far across and down the pointer moves with a button held before that
/// is a drag, in pixels at `dpi`.
pub fn drag_distance(dpi: u32) -> (i32, i32) {
    // SAFETY: two queries by value.
    let (across, down) = unsafe { (GetSystemMetricsForDpi(SM_CXDRAG, dpi), GetSystemMetricsForDpi(SM_CYDRAG, dpi)) };
    (across.max(1), down.max(1))
}
