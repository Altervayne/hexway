//! Telling an app what the person did to its icon: its callback message,
//! posted to its owner window once per event, never sent, so a hung app
//! never holds the bar. The window must still be the process the icon was
//! added by, so a click never lands in a recycled window; a click lets the
//! app take the foreground first, from the input Hexway just received, so
//! its menu holds the keyboard and closes on a click elsewhere.

// -- Windows Imports --
use windows::Win32::Foundation::{ERROR_ACCESS_DENIED, GetLastError, HWND, LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::PostMessageW;

// -- Crate Imports --
use super::tray_facts::handle_bits;
use crate::platform::PostedRequest;
use crate::platform::foreign::{allow_foreground, window_owner};
use crate::tray::{CallbackPost, ProcessStamp};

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
