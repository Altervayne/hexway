//! The window procedure every Hexway window shares. Appbar callbacks and
//! re-asserts, the appbar's move reports, DPI changes, and per-window state
//! teardown are handled here and never surface to the layers above. A close
//! request never destroys a window: the window's own close command and a
//! `WM_CLOSE` from outside both surface as `on_close_requested`, told apart by
//! `CloseSource`. System broadcasts surface only through the host window, as
//! `on_system_event` (`system_messages`).

// -- Windows Imports --
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{BeginPaint, EndPaint, PAINTSTRUCT};
use windows::Win32::UI::WindowsAndMessaging::{
    DefWindowProcW, HTTRANSPARENT, SC_CLOSE, SC_KEYMENU, SIZE_MINIMIZED, SWP_NOACTIVATE, SWP_NOZORDER, SetWindowPos,
    WM_ACTIVATE, WM_CLOSE, WM_DPICHANGED, WM_MOUSEACTIVATE, WM_NCDESTROY, WM_NCHITTEST, WM_PAINT, WM_SIZE, WM_SYSCOMMAND,
    WM_TIMER, WM_WINDOWPOSCHANGED,
};

// -- Crate Imports --
use super::activation_messages::handle_activation;
use super::appbar::{handle_appbar_callback, handle_appbar_reassert, report_appbar_moved};
use super::deferred_operation::run_deferred_operations;
use super::input::messages::handle_input_message;
use super::message_loop::{CloseSource, with_current_handler};
use super::mouse_activation::answer_mouse_activate;
use super::reserved_messages::{
    APPBAR_CALLBACK_MESSAGE, APPBAR_REASSERT_MESSAGE, DEFERRED_OPERATION_MESSAGE, SHELL_CHANGE_MESSAGE,
    WATCH_SIGNAL_MESSAGE, WORKER_MESSAGE,
};
use super::shell_change::release_shell_change;
use super::single_instance::remove_started_mark;
use super::system_event::SystemEvent;
use super::system_messages::{handle_system_message, receive_system_broadcast};
use super::tray::trace_bar_message;
use super::window::{PhysicalSize, TimerId, WindowHandle};
use super::window_frame::handle_settings_message;
use super::window_roles::WindowRole;
use super::window_state::{free_window_state, window_role};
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
    if window_role(window) == Some(WindowRole::Settings) {
        if let Some(result) = handle_settings_message(window, message, wparam, lparam) {
            return result;
        }
    }
    if message == WM_MOUSEACTIVATE {
        if let Some(result) = answer_mouse_activate(window) {
            return result;
        }
    }
    if let Some(result) = handle_input_message(window, message, wparam, lparam) {
        return result;
    }
    match message {
        // A recording's mark refuses every hit, beside its click-through style.
        WM_NCHITTEST if window_role(window).is_some_and(WindowRole::passes_hit_tests) => {
            LRESULT(HTTRANSPARENT as isize)
        }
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
        // A minimized window reports an empty client: nothing to resize to. The
        // restore's own `WM_SIZE` brings the real size back.
        WM_SIZE if wparam.0 as u32 == SIZE_MINIMIZED => LRESULT(0),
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
            handle_activation(window, wparam, lparam);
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
            handle_appbar_callback(window, wparam);
            LRESULT(0)
        }
        APPBAR_REASSERT_MESSAGE => {
            handle_appbar_reassert(window);
            LRESULT(0)
        }
        WATCH_SIGNAL_MESSAGE => match SystemEvent::from_bit(wparam.0 as u64) {
            Some(event) => receive_system_broadcast(window, event, message, wparam, lparam),
            None => LRESULT(0),
        },
        SHELL_CHANGE_MESSAGE => {
            // Unlocked here, in the arm, whatever the handler does: the shell's
            // report sits in memory it shares until it is unlocked.
            release_shell_change(wparam, lparam);
            receive_system_broadcast(window, SystemEvent::AppsFolderChanged, message, wparam, lparam)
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
            remove_started_mark(window);
            free_window_state(window);
            // SAFETY: default processing for the final lifetime message.
            unsafe { DefWindowProcW(window, message, wparam, lparam) }
        }
        _ => handle_system_message(window, message, wparam, lparam).unwrap_or_else(|| {
            trace_bar_message(|| window_role(window) == Some(WindowRole::Bar), message, wparam, lparam);
            // SAFETY: default processing for every unhandled message.
            unsafe { DefWindowProcW(window, message, wparam, lparam) }
        }),
    }
}
