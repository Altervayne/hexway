//! The click trace's window lines (`trace_click`, on only while
//! `HEXWAY_TRACE_SHELL=1`): each button going down or up on a Hexway
//! window, heard by the handler or dropped by its re-entry guard, the
//! capture taken, released or lost, the answer to `WM_MOUSEACTIVATE` with the
//! window in front, the bars armed and disarmed and why, a bar's activation
//! explained or not, and the activation and the focus moving between windows.
//! A window is named by its role and handle when it is Hexway's, any other by
//! its class and program file name, never by its title.

// -- Windows Imports --
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{
    GetForegroundWindow, WA_INACTIVE, WM_ACTIVATE, WM_CAPTURECHANGED, WM_KILLFOCUS, WM_LBUTTONDOWN, WM_LBUTTONUP,
    WM_MBUTTONDOWN, WM_MBUTTONUP, WM_RBUTTONDOWN, WM_RBUTTONUP,
};

// -- Crate Imports --
use super::super::foreign::{ShellSurfaceKind, traced_foreground, traced_window};
use super::super::message_loop::handler_on_stack;
use super::super::mouse_activation::{ArmCause, ClickAnswer};
use super::super::trace_click;
use super::super::window_state::hexway_role;

/// `window` as a line names it: Hexway's own by role and handle, any other
/// by its class and program file name.
fn named(window: HWND) -> String {
    match hexway_role(window) {
        Some(role) => format!("{role:?} {:#x}", window.0 as usize),
        None => traced_window(window),
    }
}

/// A button going down or up on `window`, or its capture changing; any
/// other message says nothing. `releases` says the capture goes after it.
pub(super) fn trace_mouse_message(window: HWND, message: u32, lparam: LPARAM, releases: bool) {
    let button = match message {
        WM_LBUTTONDOWN => "left down",
        WM_LBUTTONUP => "left up",
        WM_RBUTTONDOWN => "right down",
        WM_RBUTTONUP => "right up",
        WM_MBUTTONDOWN => "middle down",
        WM_MBUTTONUP => "middle up",
        WM_CAPTURECHANGED => {
            let gaining = HWND(lparam.0 as *mut core::ffi::c_void);
            if gaining != window {
                trace_click(|| format!("{} lost the capture to {}", named(window), named(gaining)));
            }
            return;
        }
        _ => return,
    };
    trace_click(|| {
        let heard = if handler_on_stack() { "dropped by the re-entry guard" } else { "delivered" };
        let capture = match message {
            WM_LBUTTONDOWN | WM_RBUTTONDOWN | WM_MBUTTONDOWN => ", capture taken",
            _ if releases => ", capture released",
            _ => ", capture kept",
        };
        format!("{} {button}: {heard}{capture}", named(window))
    });
}

/// The activation or the focus leaving or reaching `window`, with the
/// window on the far side; any other message says nothing.
pub(super) fn trace_focus_message(window: HWND, message: u32, wparam: WPARAM, lparam: LPARAM) {
    match message {
        WM_ACTIVATE => trace_click(|| {
            let state = if (wparam.0 & 0xFFFF) as u32 == WA_INACTIVE { "deactivated" } else { "activated" };
            let other = HWND(lparam.0 as *mut core::ffi::c_void);
            format!("{} {state}, the other side {}", named(window), named(other))
        }),
        WM_KILLFOCUS => {
            let gaining = HWND(wparam.0 as *mut core::ffi::c_void);
            trace_click(|| format!("{} lost the focus to {}", named(window), named(gaining)));
        }
        _ => {}
    }
}

/// The answer `window` gave a `WM_MOUSEACTIVATE`, with the window in front
/// and the surface the bars are armed for.
pub(in crate::platform) fn trace_mouse_activate(window: HWND, answer: ClickAnswer, armed: Option<ShellSurfaceKind>) {
    trace_click(|| format!("{} mouse activate over {}, armed {armed:?}: {answer:?}", named(window), traced_foreground()));
}

/// The bars armed for a surface, or disarmed, and what did it.
pub(in crate::platform) fn trace_arm(armed: Option<ShellSurfaceKind>, cause: ArmCause) {
    trace_click(|| match armed {
        Some(kind) => format!("bars armed for {kind:?} by {cause:?}, over {}", traced_foreground()),
        None => format!("bars disarmed by {cause:?}, over {}", traced_foreground()),
    });
}

/// A bar became active: whether its own click or a held button explains it.
pub(in crate::platform) fn trace_bar_activated(window: HWND, explained: bool) {
    trace_click(|| format!("{} active, explained {explained}, over {}", named(window), traced_foreground()));
}

/// A button went down on `window`: whether it holds the foreground, and the
/// surface the press hands up.
pub(super) fn trace_press_activation(window: HWND, front: Option<ShellSurfaceKind>) {
    trace_click(|| {
        // SAFETY: a parameterless query.
        let foreground = unsafe { GetForegroundWindow() } == window;
        format!("{} press: foreground {foreground}, front {front:?}", named(window))
    });
}
