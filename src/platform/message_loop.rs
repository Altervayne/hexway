//! The run loop, the window procedure that dispatches Win32 messages to the safe
//! `WindowEventHandler`, and the reserved `WM_APP`-range custom message
//! mechanism. Appbar callbacks, DPI changes, and lifetime messages are handled
//! internally and never surface to the layers above.

// -- Std Imports --
use std::cell::Cell;

// -- Windows Imports --
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{BeginPaint, EndPaint, PAINTSTRUCT};
use windows::Win32::UI::WindowsAndMessaging::{
    DefWindowProcW, DispatchMessageW, GWLP_USERDATA, GetMessageW, GetWindowLongPtrW, MSG,
    PostQuitMessage, SWP_NOACTIVATE, SWP_NOZORDER, SetWindowLongPtrW, SetWindowPos,
    TranslateMessage, WM_APP, WM_DESTROY, WM_DPICHANGED, WM_LBUTTONDOWN, WM_LBUTTONUP,
    WM_MOUSEMOVE, WM_NCDESTROY, WM_PAINT, WM_SIZE, WM_TIMER,
};

// -- Crate Imports --
use super::appbar::reposition_appbar;
use super::input::{MouseButton, MouseEvent, PhysicalPoint};
use super::window::{
    PhysicalSize, TimerId, WindowHandle, WindowState, arm_mouse_leave_tracking, capture_mouse,
    disarm_mouse_leave_tracking, release_mouse_capture, window_state_mut,
};
use super::{Error, most_recent_error_code};

// #########################
// # Reserved custom messages #
// #########################
//
// The window procedure recognizes the `WM_APP` range so M3 workers plug in
// without reshaping the loop. `APPBAR_CALLBACK_MESSAGE` is the appbar's own
// notification channel; `WORKER_MESSAGE` is the seam a future worker posts to.

pub(super) const APPBAR_CALLBACK_MESSAGE: u32 = WM_APP + 0x0001;
const WORKER_MESSAGE: u32 = WM_APP + 0x0002;

/// `WM_MOUSELEAVE`, defined locally. Its `windows` binding lives behind a
/// UI-controls feature this crate does not pull in, while the value itself is a
/// stable part of the Win32 message ABI the window procedure receives.
const WM_MOUSELEAVE: u32 = 0x02A3;

/// The `ABN_POSCHANGED` appbar notification value.
const ABN_POSCHANGED: usize = 0x0000_0001;

// #################
// # Worker payload #
// #################

/// A message posted from a background worker to wake the UI thread, delivered to
/// `WindowEventHandler::on_worker_message`. The payload contract is defined in
/// M3; M0 reserves the type and the `WM_APP`-range plumbing.
#[derive(Clone, Copy, Debug)]
#[expect(
    dead_code,
    reason = "the worker-wake payload contract is defined in M3; M0 only reserves it"
)]
pub struct WorkerMessage {
    pub code: u32,
    pub payload: usize,
}

// #################
// # Event handler #
// #################

/// Implemented by the layer above (`AppState` in M0 Task 5). Every call arrives
/// on the UI thread, inside the loop. Routing is by `WindowHandle`, so a single
/// handler serves any number of windows.
pub trait WindowEventHandler {
    fn on_redraw(&mut self, window: WindowHandle);
    fn on_timer(&mut self, window: WindowHandle, timer: TimerId);
    fn on_worker_message(&mut self, window: WindowHandle, message: WorkerMessage);
    /// The window's client area changed size and/or DPI (resolution change,
    /// appbar reposition, or a DPI change via `WM_DPICHANGED`'s reposition).
    fn on_resize(&mut self, window: WindowHandle, physical_size: PhysicalSize, dpi: u32);
    /// The pointer moved, entered a button, left the client area, or clicked.
    /// The position is physical client pixels; the layer above converts to DIPs.
    fn on_mouse_input(&mut self, window: WindowHandle, event: MouseEvent);
}

type HandlerPointer = *mut (dyn WindowEventHandler + 'static);

thread_local! {
    static CURRENT_HANDLER: Cell<Option<HandlerPointer>> = const { Cell::new(None) };
    /// True while a handler call is on the stack, so a synchronously dispatched
    /// nested message (e.g. the `WM_SIZE` that `SetWindowPos` sends while
    /// re-asserting the appbar inside `on_resize`) is dropped rather than
    /// re-borrowing the handler.
    static HANDLER_ON_STACK: Cell<bool> = const { Cell::new(false) };
}

/// Invoke `action` with the current handler, if one is installed and not already
/// borrowed further down the stack.
fn with_current_handler(action: impl FnOnce(&mut dyn WindowEventHandler)) {
    if HANDLER_ON_STACK.with(|on_stack| on_stack.get()) {
        // Re-entrant dispatch: drop it to avoid aliasing the `&mut` handler.
        return;
    }
    let pointer = CURRENT_HANDLER.with(|cell| cell.get());
    if let Some(pointer) = pointer {
        HANDLER_ON_STACK.with(|on_stack| on_stack.set(true));
        // SAFETY: the pointer is installed by `run_message_loop` for the loop's
        // duration and cleared before it returns; the re-entrancy guard above
        // ensures no other live `&mut` to the handler exists, and the UI thread
        // is single-threaded.
        let handler = unsafe { &mut *pointer };
        action(handler);
        HANDLER_ON_STACK.with(|on_stack| on_stack.set(false));
    }
}

// #############
// # Run loop #
// #############

/// Pump messages until `WM_QUIT`, dispatching to `handler`. Returns once the
/// window has been destroyed and the loop has drained.
pub fn run_message_loop(handler: &mut dyn WindowEventHandler) -> Result<(), Error> {
    // Erase the borrow's lifetime into the thread-local. Sound because the
    // pointer is only read while this call is on the stack and is cleared before
    // returning, so it never outlives `handler`.
    let pointer: HandlerPointer = unsafe {
        core::mem::transmute::<*mut dyn WindowEventHandler, HandlerPointer>(
            handler as *mut dyn WindowEventHandler,
        )
    };
    CURRENT_HANDLER.with(|cell| cell.set(Some(pointer)));

    let mut message = MSG::default();
    let outcome = loop {
        // SAFETY: standard message retrieval into a valid `MSG`.
        let result = unsafe { GetMessageW(&mut message, None, 0, 0) };
        if result.0 == -1 {
            break Err(Error::MessageLoopFailed(most_recent_error_code()));
        }
        if result.0 == 0 {
            break Ok(()); // WM_QUIT
        }
        // SAFETY: `message` was just filled by `GetMessageW`.
        unsafe {
            let _ = TranslateMessage(&message);
            DispatchMessageW(&message);
        }
    };

    CURRENT_HANDLER.with(|cell| cell.set(None));
    outcome
}

// ###################
// # Window procedure #
// ###################

pub(super) extern "system" fn window_procedure(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match message {
        WM_PAINT => {
            let mut paint = PAINTSTRUCT::default();
            // SAFETY: a valid window; BeginPaint/EndPaint bracket the cycle and
            // the class background brush erases to the blank bar.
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
        WM_MOUSEMOVE => {
            // Re-arm the one-shot leave notification (no-op if already armed) so a
            // later exit is reported, then surface the move.
            arm_mouse_leave_tracking(window);
            let position = mouse_position_from(lparam);
            with_current_handler(|handler| {
                handler.on_mouse_input(
                    WindowHandle::from_raw(window),
                    MouseEvent::Moved { position },
                );
            });
            LRESULT(0)
        }
        WM_LBUTTONDOWN => {
            // Capture first, so the release is delivered here even off the bar.
            capture_mouse(window);
            let position = mouse_position_from(lparam);
            with_current_handler(|handler| {
                handler.on_mouse_input(
                    WindowHandle::from_raw(window),
                    MouseEvent::Pressed {
                        button: MouseButton::Left,
                        position,
                    },
                );
            });
            LRESULT(0)
        }
        WM_LBUTTONUP => {
            release_mouse_capture();
            let position = mouse_position_from(lparam);
            with_current_handler(|handler| {
                handler.on_mouse_input(
                    WindowHandle::from_raw(window),
                    MouseEvent::Released {
                        button: MouseButton::Left,
                        position,
                    },
                );
            });
            LRESULT(0)
        }
        WM_MOUSELEAVE => {
            // The one-shot notification fired; clear the flag so the next move
            // re-arms it, then surface the exit.
            disarm_mouse_leave_tracking(window);
            with_current_handler(|handler| {
                handler.on_mouse_input(WindowHandle::from_raw(window), MouseEvent::Exited);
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
            handle_appbar_callback(window, wparam);
            LRESULT(0)
        }
        WM_DPICHANGED => {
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
        WM_DESTROY => {
            // SAFETY: ends the run loop for this thread.
            unsafe {
                PostQuitMessage(0);
            }
            LRESULT(0)
        }
        WM_NCDESTROY => {
            free_window_state(window);
            // SAFETY: default processing for the final lifetime message.
            unsafe { DefWindowProcW(window, message, wparam, lparam) }
        }
        _ => {
            // SAFETY: default processing for every unhandled message.
            unsafe { DefWindowProcW(window, message, wparam, lparam) }
        }
    }
}

/// Decode a mouse message's client-space position from `lparam`. The coordinates
/// are signed 16-bit and go negative under a capture-drag or across a
/// multi-monitor virtual desktop, so each is sign-extended — unlike the unsigned
/// dimensions carried by `WM_SIZE`.
fn mouse_position_from(lparam: LPARAM) -> PhysicalPoint {
    PhysicalPoint {
        x: (lparam.0 & 0xFFFF) as i16 as i32,
        y: ((lparam.0 >> 16) & 0xFFFF) as i16 as i32,
    }
}

/// Re-assert the reserved position when the system reports an appbar change.
fn handle_appbar_callback(window: HWND, wparam: WPARAM) {
    if wparam.0 != ABN_POSCHANGED {
        return;
    }
    let placement = window_state_mut(window).and_then(|state| state.appbar);
    if let Some(placement) = placement {
        reposition_appbar(window, placement);
    }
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
