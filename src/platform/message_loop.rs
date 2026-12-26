//! The run loop and the safe `WindowEventHandler` the window procedure
//! dispatches to. A handler call is never nested: a message dispatched while one
//! runs is dropped, and system events noted meanwhile are delivered after it. The
//! app ends only through `request_exit`.

// -- Std Imports --
use std::cell::Cell;

// -- Windows Imports --
use windows::Win32::Foundation::{LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{
    DispatchMessageW, GetMessageW, MSG, PostMessageW, PostQuitMessage, TranslateMessage, WM_CHAR,
};

// -- Crate Imports --
use super::held_chord::plain_typing;
use super::input::{KeyEvent, MouseEvent, PhysicalPoint, PointerShape};
use super::system_event::{SystemEvent, deliver_pending_system_events};
use super::tray::trace_start;
use super::window::{PhysicalSize, TimerId, WindowHandle};
use super::window_roles::WindowRole;
use super::window_state::window_role;
use super::worker_wakeup::WorkerMessage;
use super::{Error, most_recent_error_code};

// ################
// # Close source #
// ################

/// Where a close request for a window came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CloseSource {
    /// The window's own close command (`SC_CLOSE`): Alt+F4 or the system menu's
    /// Close, given to the focused window by the person at the keyboard.
    User,
    /// A raw `WM_CLOSE` sent from outside, as `taskkill` without `/f` does. It
    /// reaches one top-level window of the process, whichever that is.
    External,
}

// #################
// # Event handler #
// #################

/// Implemented by the layer above (`AppState`). Every call arrives on the UI
/// thread, inside the loop. Routing is by `WindowHandle`, so a single handler
/// serves any number of windows.
pub trait WindowEventHandler {
    fn on_redraw(&mut self, window: WindowHandle);
    fn on_timer(&mut self, window: WindowHandle, timer: TimerId);
    fn on_worker_message(&mut self, window: WindowHandle, message: WorkerMessage);
    /// The window's client area changed size and/or DPI (resolution change,
    /// appbar reposition, or a DPI change via `WM_DPICHANGED`'s reposition).
    fn on_resize(&mut self, window: WindowHandle, physical_size: PhysicalSize, dpi: u32);
    /// The pointer moved, entered a button, left the client area, clicked, or
    /// turned the wheel. The position is physical pixels, client-space for every
    /// variant.
    fn on_mouse_input(&mut self, window: WindowHandle, event: MouseEvent);
    /// The shape the pointer takes at `position`, physical client pixels of
    /// `window`, as it moves over the client area with no capture held.
    fn pointer_shape(&mut self, window: WindowHandle, position: PhysicalPoint) -> PointerShape {
        let _ = (window, position);
        PointerShape::Arrow
    }
    /// A keyboard interaction reached `window`: a resolved character (from
    /// `WM_CHAR`) or a recognized command key going down or coming up (from
    /// `WM_KEYDOWN` and `WM_KEYUP`). Only the focused Start receives these; the
    /// no-activate bars never do.
    fn on_key_input(&mut self, window: WindowHandle, event: KeyEvent);
    /// Activation crossed into or out of `window`. `becoming_active` is true when
    /// this window is gaining activation, false when losing it. `other` is the
    /// window on the far side of the swap (the one deactivated when this window
    /// activates, or activated when it deactivates), if any (it can be a
    /// foreign-process window or none). Start reads `other` to tell an
    /// activation handed to one of its own bars from a genuine focus loss.
    fn on_activation_changed(
        &mut self,
        window: WindowHandle,
        becoming_active: bool,
        other: Option<WindowHandle>,
    );
    /// A close was requested for `window`, by its own close command or by a
    /// `WM_CLOSE` from outside (see `CloseSource`). The window is not destroyed;
    /// the handler hides it or calls `request_exit`.
    fn on_close_requested(&mut self, window: WindowHandle, source: CloseSource);
    /// A system-wide change reached the host. Delivered after a top-level handler
    /// call, never nested inside one, so a broadcast that arrives while a handler
    /// runs is delayed rather than lost.
    fn on_system_event(&mut self, event: SystemEvent);
    /// The run loop took its first message and answered it. Called once a loop.
    fn on_first_message_answered(&mut self) {}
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

/// Whether a handler call is on the stack, so a message dispatched now is
/// dropped by the guard in `with_current_handler`.
pub(super) fn handler_on_stack() -> bool {
    HANDLER_ON_STACK.with(Cell::get)
}

/// Invoke `action` with the current handler, if one is installed and not already
/// borrowed further down the stack, then deliver the pending system events. They
/// go after `action`, so work an event triggers is never overwritten by a stale
/// message that was already being answered.
pub(super) fn with_current_handler(action: impl FnOnce(&mut dyn WindowEventHandler)) {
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
        deliver_pending_system_events(|event| handler.on_system_event(event));
        HANDLER_ON_STACK.with(|on_stack| on_stack.set(false));
    }
}

// ############
// # Run loop #
// ############

/// Pump messages until `WM_QUIT`, dispatching to `handler`. Returns once
/// `request_exit` has posted `WM_QUIT` and the loop has drained; destroying a
/// window never ends it.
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
    let mut first_taken = false;
    let mut first_answered = false;
    let outcome = loop {
        // SAFETY: standard message retrieval into a valid `MSG`.
        let result = unsafe { GetMessageW(&mut message, None, 0, 0) };
        if result.0 == -1 {
            break Err(Error::MessageLoopFailed(most_recent_error_code()));
        }
        if result.0 == 0 {
            break Ok(()); // WM_QUIT
        }
        if !std::mem::replace(&mut first_taken, true) {
            trace_start("first message taken", String::new);
        }
        // A key typed through the hotkey's still-held modifiers arrives as its
        // plain characters in place of the keystroke.
        if window_role(message.hwnd) == Some(WindowRole::Popup) {
            let plain = plain_typing(message.message, message.wParam.0 as u16, message.lParam.0);
            if let Some(characters) = plain {
                for character in characters {
                    let code = WPARAM(character as usize);
                    // SAFETY: posts to one of this thread's own windows.
                    let _ = unsafe { PostMessageW(Some(message.hwnd), WM_CHAR, code, LPARAM(0)) };
                }
                continue;
            }
        }
        // SAFETY: `message` was just filled by `GetMessageW`.
        unsafe {
            let _ = TranslateMessage(&message);
            DispatchMessageW(&message);
        }
        if !std::mem::replace(&mut first_answered, true) {
            trace_start("first message answered", String::new);
            with_current_handler(|handler| handler.on_first_message_answered());
        }
    };

    CURRENT_HANDLER.with(|cell| cell.set(None));
    outcome
}

/// Ask the run loop to end: `run_message_loop` returns when it reaches the
/// posted `WM_QUIT`. UI thread only: `WM_QUIT` goes to the calling thread's
/// queue, so a call from a worker thread ends nothing.
pub fn request_exit() {
    // SAFETY: posts `WM_QUIT` to this thread's own queue; no handle is involved.
    unsafe {
        PostQuitMessage(0);
    }
}
