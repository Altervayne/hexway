//! `WM_ACTIVATE`: activation crossing into or out of a Hexway window, handed
//! to the event handler with the window on the far side of the swap. A loss
//! on Start or the window list surface, and any change on the settings
//! window, is also kept as a pending event: it can land while a handler is on
//! the stack, where the guard drops the direct call. A bar becoming active
//! with no click of its own to explain it is a pending event too.

// -- Windows Imports --
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::WA_INACTIVE;

// -- Crate Imports --
use super::held_chord::forget_hotkey_chord;
use super::input::click_trace::trace_bar_activated;
use super::message_loop::with_current_handler;
use super::mouse_activation::bar_activated;
use super::system_event::{SystemEvent, note_system_event};
use super::window::WindowHandle;
use super::window_roles::WindowRole;
use super::window_state::window_role;

/// Deliver a `WM_ACTIVATE`.
pub(super) fn handle_activation(window: HWND, wparam: WPARAM, lparam: LPARAM) {
    // The low word of `wparam` is the activation state: WA_INACTIVE means this
    // window is losing activation, WA_ACTIVE/WA_CLICKACTIVE that it is gaining
    // it. The high word (a minimize flag) is irrelevant here.
    let becoming_active = (wparam.0 & 0xFFFF) as u32 != WA_INACTIVE;
    // `lparam` carries the *other* window in the swap: the one being
    // deactivated when we activate, or activated when we deactivate. It is
    // null when activation crosses to no window (or none we can name), so a
    // null handle surfaces as `None` rather than a bogus zero handle.
    let other_window = HWND(lparam.0 as *mut core::ffi::c_void);
    let other = if other_window.0.is_null() {
        None
    } else {
        Some(WindowHandle::from_raw(other_window))
    };
    match window_role(window) {
        Some(WindowRole::Popup) if !becoming_active => {
            forget_hotkey_chord();
            note_system_event(SystemEvent::PopupDeactivated);
        }
        Some(WindowRole::Flyout) if !becoming_active => {
            note_system_event(SystemEvent::FlyoutDeactivated);
        }
        Some(WindowRole::Settings) => {
            note_system_event(SystemEvent::SettingsActivationChanged);
        }
        Some(WindowRole::Bar) if becoming_active => {
            let explained = bar_activated();
            trace_bar_activated(window, explained);
            if !explained {
                note_system_event(SystemEvent::BarActivatedUnasked);
            }
        }
        _ => {}
    }
    with_current_handler(|handler| {
        handler.on_activation_changed(WindowHandle::from_raw(window), becoming_active, other);
    });
}
