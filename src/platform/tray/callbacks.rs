//! Telling an app what the person did to its icon: its callback message,
//! posted to its owner window once per event, never sent, so a hung app
//! never holds the bar. The window must still be the process the icon was
//! added by, so a click never lands in a recycled window; a click lets the
//! app take the foreground first, from the input Hexway just received, so
//! its menu holds the keyboard and closes on a click elsewhere. A click on a
//! window's thumbnail toolbar button goes to that window the same way.

// -- Windows Imports --
use windows::Win32::Foundation::{ERROR_ACCESS_DENIED, GetLastError, HWND, LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_COMMAND};

// -- Crate Imports --
use super::tray_facts::handle_bits;
use crate::platform::foreign::{allow_foreground, grant_foreground, window_owner, window_process};
use crate::platform::{ForeignWindow, PostedRequest};
use crate::tray::{CallbackPost, ProcessStamp};

/// The notice a toolbar button's click carries in `WM_COMMAND`'s high word.
const THUMB_BUTTON_CLICKED: usize = 0x1800;

/// Post `posts` under `callback` to the icon's owner window `owner`, which
/// `process` must still own; `grant` lets the app take the foreground first.
pub(crate) fn deliver_tray_gesture(
    owner: u32,
    process: ProcessStamp,
    callback: u32,
    posts: &[CallbackPost],
    grant: bool,
) -> PostedRequest {
    let bits = handle_bits(owner);
    let still_owned = window_owner(bits)
        .is_some_and(|now| now.process_id == process.id && now.process_start == process.started);
    if !still_owned {
        return PostedRequest::Gone;
    }
    if grant {
        allow_foreground(process.id);
    }
    let window = HWND(bits as *mut core::ffi::c_void);
    for post in posts {
        // SAFETY: only enqueues; a window that went meanwhile fails the post.
        let posted = unsafe { PostMessageW(Some(window), callback, WPARAM(post.wparam), LPARAM(post.lparam)) };
        if posted.is_err() {
            // SAFETY: reads this thread's last error, set by the failed post.
            let refused = unsafe { GetLastError() } == ERROR_ACCESS_DENIED;
            return if refused { PostedRequest::Refused } else { PostedRequest::Gone };
        }
    }
    PostedRequest::Posted
}

/// Let the app that owns an icon take the foreground, before a launch of its
/// program is posted, so it may bring its running window forward. Granted only
/// while `process` still owns the window `owner`, so a reused process id is
/// never granted; `program` is the file it runs, for the trace. Returns
/// whether the grant was made.
pub(crate) fn grant_icon_owner(owner: u32, process: ProcessStamp, program: &str) -> bool {
    let still_owned = window_owner(handle_bits(owner))
        .is_some_and(|now| now.process_id == process.id && now.process_start == process.started);
    still_owned && grant_foreground(process.id, "tray owner", program)
}

/// Tell `window`'s app the person clicked its toolbar button `id`, as the
/// taskbar does: a `WM_COMMAND` with `THBN_CLICKED` and the id, posted after
/// its process may take the foreground. A window gone, or now another
/// process's, hears nothing; an app running as administrator may drop it,
/// as it may Explorer's.
pub(crate) fn press_thumb_button(window: ForeignWindow, id: u32) {
    let bits = window.bits();
    if window_process(bits) != Some(window.process_id()) {
        return;
    }
    allow_foreground(window.process_id());
    let command = (THUMB_BUTTON_CLICKED << 16) | (id as usize & 0xFFFF);
    // SAFETY: only enqueues; a window that went meanwhile fails the post.
    unsafe {
        let _ = PostMessageW(Some(HWND(bits as *mut core::ffi::c_void)), WM_COMMAND, WPARAM(command), LPARAM(0));
    }
}
