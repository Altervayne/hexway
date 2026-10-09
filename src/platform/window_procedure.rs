//! The window procedure every Hexway window shares. Appbar callbacks and
//! re-asserts, the appbar's move reports, DPI changes, and per-window state
//! teardown are handled here and never surface to the layers above. A close
//! request never destroys a window: the window's own close command and a
//! `WM_CLOSE` from outside both surface as `on_close_requested`, told apart by
//! `CloseSource`. System broadcasts surface only through the host window, as
//! `on_system_event`.

// -- Windows Imports --
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{BeginPaint, EndPaint, PAINTSTRUCT};
use windows::Win32::UI::WindowsAndMessaging::{
    DefWindowProcW, GWLP_USERDATA, GetWindowLongPtrW, SC_CLOSE, SC_KEYMENU, SWP_NOACTIVATE,
    SWP_NOZORDER, SetWindowLongPtrW, SetWindowPos, WA_INACTIVE, WM_ACTIVATE, WM_CLOSE,
    WM_DISPLAYCHANGE, WM_DPICHANGED, WM_ENDSESSION, WM_HOTKEY, WM_NCDESTROY, WM_PAINT,
    WM_QUERYENDSESSION, WM_SETTINGCHANGE, WM_SIZE, WM_SYSCOMMAND, WM_TIMER, WM_WINDOWPOSCHANGED,
};

// -- Crate Imports --
use super::appbar::{handle_appbar_callback, handle_appbar_reassert, report_appbar_moved};
use super::deferred_operation::run_deferred_operations;
use super::foreign::{is_shell_hook, receive_shell_hook};
use super::held_chord::{forget_hotkey_chord, note_hotkey_chord};
use super::hotkey::{START_HOTKEY_ID, note_numbered_hotkey, numbered_hotkey};
use super::input_messages::handle_input_message;
use super::message_loop::{CloseSource, with_current_handler};
use super::motion_settings::is_animation_setting;
use super::reserved_messages::{
    APPBAR_CALLBACK_MESSAGE, APPBAR_REASSERT_MESSAGE, DEFERRED_OPERATION_MESSAGE,
    SHELL_CHANGE_MESSAGE, WATCH_SIGNAL_MESSAGE, WORKER_MESSAGE,
};
use super::session_end::run_session_end_action;
use super::shell_change::release_shell_change;
use super::system_event::{SystemEvent, is_taskbar_created, note_system_event};
use super::window::{PhysicalSize, TimerId, WindowHandle};
use super::window_roles::WindowRole;
use super::window_state::{WindowState, is_host_window, window_role};
use super::worker_wakeup::WorkerMessage;

// ####################
// # Window procedure #
// ####################

pub(super) extern "system" fn window_procedure(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if let Some(result) = handle_input_message(window, message, wparam, lparam) {
        return result;
    }
    match message {
        WM_PAINT => {
            let mut paint = PAINTSTRUCT::default();
            // SAFETY: a valid window. With no redirection surface the class brush
            // paints nothing visible; the pair still validates the region, without
            // which `WM_PAINT` would repeat forever.
            unsafe {
                let _ = BeginPaint(window, &mut paint);
            }
            with_current_handler(|handler| handler.on_redraw(WindowHandle::from_raw(window)));
            // SAFETY: `paint` was filled by the matching BeginPaint.
            unsafe {
                let _ = EndPaint(window, &paint);
            }
            LRESULT(0)
        }
        WM_TIMER => {
            with_current_handler(|handler| {
                handler.on_timer(WindowHandle::from_raw(window), TimerId(wparam.0));
            });
            LRESULT(0)
        }
        WM_SIZE => {
            // `lparam` low/high words carry the new client width/height (physical).
            let physical_size = PhysicalSize {
                width: (lparam.0 & 0xFFFF) as u32,
                height: ((lparam.0 >> 16) & 0xFFFF) as u32,
            };
            let handle = WindowHandle::from_raw(window);
            let dpi = handle.dpi();
            with_current_handler(|handler| handler.on_resize(handle, physical_size, dpi));
            LRESULT(0)
        }
        WM_ACTIVATE => {
            // The low word of `wparam` is the activation state: WA_INACTIVE means
            // this window is losing activation, WA_ACTIVE/WA_CLICKACTIVE that it is
            // gaining it. The high word (a minimize flag) is irrelevant here.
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
            // A loss that arrives while a handler call is on the stack would be
            // dropped with the call below; the pending event outlives it.
            if !becoming_active && window_role(window) == Some(WindowRole::Popup) {
                forget_hotkey_chord();
                note_system_event(SystemEvent::PopupDeactivated);
            }
            if !becoming_active && window_role(window) == Some(WindowRole::Flyout) {
                note_system_event(SystemEvent::FlyoutDeactivated);
            }
            with_current_handler(|handler| {
                handler.on_activation_changed(
                    WindowHandle::from_raw(window),
                    becoming_active,
                    other,
                );
            });
            LRESULT(0)
        }
        WORKER_MESSAGE => {
            with_current_handler(|handler| {
                let payload = WorkerMessage {
                    code: wparam.0 as u32,
                    payload: lparam.0 as usize,
                };
                handler.on_worker_message(WindowHandle::from_raw(window), payload);
            });
            LRESULT(0)
        }
        APPBAR_CALLBACK_MESSAGE => {
            handle_appbar_callback(window, wparam, lparam);
            LRESULT(0)
        }
        APPBAR_REASSERT_MESSAGE => {
            handle_appbar_reassert(window);
            LRESULT(0)
        }
        WATCH_SIGNAL_MESSAGE => match SystemEvent::from_bit(wparam.0 as u16) {
            Some(event) => receive_system_broadcast(window, event, message, wparam, lparam),
            None => LRESULT(0),
        },
        SHELL_CHANGE_MESSAGE => {
            // Unlocked here, in the arm, whatever the handler does: the shell's
            // report sits in memory it shares until it is unlocked.
            release_shell_change(wparam, lparam);
            receive_system_broadcast(
                window,
                SystemEvent::AppsFolderChanged,
                message,
                wparam,
                lparam,
            )
        }
        DEFERRED_OPERATION_MESSAGE => {
            // Deliberately not inside `with_current_handler`: the operations run
            // with no handler on the stack, so what they pump is handled.
            run_deferred_operations();
            LRESULT(0)
        }
        WM_WINDOWPOSCHANGED => {
            report_appbar_moved(window);
            // Default processing must still run: it is what turns this message
            // into the `WM_SIZE` that `on_resize` depends on.
            // SAFETY: default processing for a message this arm only observes.
            unsafe { DefWindowProcW(window, message, wparam, lparam) }
        }
        WM_DPICHANGED => {
            if window_role(window).is_some_and(WindowRole::ignores_dpi_suggestion) {
                return LRESULT(0);
            }
            // SAFETY: for WM_DPICHANGED, `lparam` points to the suggested RECT.
            let suggested = unsafe { &*(lparam.0 as *const RECT) };
            // SAFETY: a valid window; reposition to the system's suggestion.
            unsafe {
                let _ = SetWindowPos(
                    window,
                    None,
                    suggested.left,
                    suggested.top,
                    suggested.right - suggested.left,
                    suggested.bottom - suggested.top,
                    SWP_NOACTIVATE | SWP_NOZORDER,
                );
            }
            LRESULT(0)
        }
        WM_SYSCOMMAND if (wparam.0 & 0xFFF0) as u32 == SC_CLOSE => {
            // The low four bits of `wparam` are reserved by the system, hence the
            // mask. Answered here instead of by `DefWindowProcW`, which would
            // follow with a `WM_CLOSE` indistinguishable from an external one.
            // Every other system command still takes the default path.
            with_current_handler(|handler| {
                handler.on_close_requested(WindowHandle::from_raw(window), CloseSource::User);
            });
            LRESULT(0)
        }
        // Hexway windows have no menu: without this, releasing the hotkey's Alt
        // enters menu mode and the next key is swallowed.
        WM_SYSCOMMAND if (wparam.0 & 0xFFF0) as u32 == SC_KEYMENU => LRESULT(0),
        WM_CLOSE => {
            // Answer without `DefWindowProcW`, which would destroy the window. A
            // destroyed popup would leave a dead handle behind its `Window`, and a
            // destroyed bar would leave the app running without it.
            with_current_handler(|handler| {
                handler.on_close_requested(WindowHandle::from_raw(window), CloseSource::External);
            });
            LRESULT(0)
        }
        WM_NCDESTROY => {
            free_window_state(window);
            // SAFETY: default processing for the final lifetime message.
            unsafe { DefWindowProcW(window, message, wparam, lparam) }
        }
        WM_DISPLAYCHANGE => {
            receive_system_broadcast(window, SystemEvent::DisplayChanged, message, wparam, lparam)
        }
        WM_HOTKEY if wparam.0 == START_HOTKEY_ID as usize => {
            // The low word of `lparam` names the chord's modifiers.
            note_hotkey_chord((lparam.0 & 0xFFFF) as u32);
            receive_system_broadcast(
                window,
                SystemEvent::StartHotkeyPressed,
                message,
                wparam,
                lparam,
            )
        }
        WM_HOTKEY if is_host_window(window) => {
            if let Some(number) = numbered_hotkey(wparam.0) {
                note_numbered_hotkey(number);
            }
            receive_system_broadcast(window, SystemEvent::HotkeyPressed, message, wparam, lparam)
        }
        WM_SETTINGCHANGE if is_animation_setting(wparam.0) => receive_system_broadcast(
            window,
            SystemEvent::MotionSettingChanged,
            message,
            wparam,
            lparam,
        ),
        // Hexway never blocks a sign-out.
        WM_QUERYENDSESSION => LRESULT(1),
        WM_ENDSESSION => {
            if wparam.0 != 0 && is_host_window(window) {
                run_session_end_action();
            }
            LRESULT(0)
        }
        // Registered messages have no compile-time id, so they are matched by
        // guard. The shell hook marks its window before any guard can drop it.
        message if is_shell_hook(message) && is_host_window(window) => {
            receive_shell_hook(wparam.0, lparam);
            LRESULT(0)
        }
        message if is_taskbar_created(message) => {
            receive_system_broadcast(window, SystemEvent::ShellRestarted, message, wparam, lparam)
        }
        _ => {
            // SAFETY: default processing for every unhandled message.
            unsafe { DefWindowProcW(window, message, wparam, lparam) }
        }
    }
}

/// Note a system broadcast or worker signal received by the host and deliver it
/// now when no handler is on the stack. Every other window hears the same
/// broadcast and leaves it to the default processing.
fn receive_system_broadcast(
    window: HWND,
    event: SystemEvent,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if !is_host_window(window) {
        // SAFETY: default processing for a broadcast only the host acts on.
        return unsafe { DefWindowProcW(window, message, wparam, lparam) };
    }
    note_system_event(event);
    with_current_handler(|_| {});
    LRESULT(0)
}

/// Reclaim the per-window state box installed at creation.
fn free_window_state(window: HWND) {
    // SAFETY: `GWLP_USERDATA` holds the `Box<WindowState>` pointer set in
    // `attach_window_state`; reclaim it exactly once, here at end of life.
    let pointer = unsafe { GetWindowLongPtrW(window, GWLP_USERDATA) } as *mut WindowState;
    if !pointer.is_null() {
        unsafe {
            drop(Box::from_raw(pointer));
            SetWindowLongPtrW(window, GWLP_USERDATA, 0);
        }
    }
}
