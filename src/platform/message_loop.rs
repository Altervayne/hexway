//! The run loop, the window procedure that dispatches Win32 messages to the safe
//! `WindowEventHandler`, and the reserved `WM_APP`-range custom message
//! mechanism. Appbar callbacks and re-asserts, the appbar's move reports, DPI
//! changes, and per-window state teardown are handled internally and never
//! surface to the layers above. A close request never destroys a window: the
//! window's own close command and a `WM_CLOSE` from outside both surface as
//! `on_close_requested`, told apart by `CloseSource`, and the app ends only
//! through `request_exit`. System broadcasts surface only through the host
//! window, as `on_system_event`.

// -- Std Imports --
use std::cell::Cell;
use std::error::Error as StandardError;
use std::fmt::{self, Display, Formatter};

// -- Windows Imports --
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{BeginPaint, EndPaint, PAINTSTRUCT};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    VIRTUAL_KEY, VK_BACK, VK_DOWN, VK_ESCAPE, VK_RETURN, VK_UP,
};
use windows::Win32::UI::WindowsAndMessaging::{
    DefWindowProcW, DispatchMessageW, GWLP_USERDATA, GetMessageW, GetWindowLongPtrW, MSG,
    PostMessageW, PostQuitMessage, SC_CLOSE, SWP_NOACTIVATE, SWP_NOZORDER, SetWindowLongPtrW,
    SetWindowPos, TranslateMessage, WA_INACTIVE, WM_ACTIVATE, WM_APP, WM_CHAR, WM_CLOSE,
    WM_DISPLAYCHANGE, WM_DPICHANGED, WM_KEYDOWN, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MBUTTONDOWN,
    WM_MOUSEMOVE, WM_MOUSEWHEEL, WM_NCDESTROY, WM_PAINT, WM_RBUTTONDOWN, WM_SIZE, WM_SYSCOMMAND,
    WM_TIMER, WM_WINDOWPOSCHANGED,
};

// -- Crate Imports --
use super::appbar::{handle_appbar_callback, handle_appbar_reassert, report_appbar_moved};
use super::deferred_operation::run_deferred_operations;
use super::input::{Key, KeyEvent, MouseButton, MouseEvent, PhysicalPoint};
use super::system_event::{
    SystemEvent, is_taskbar_created, note_system_event, take_pending_system_events,
};
use super::window::{
    PhysicalSize, TimerId, WindowHandle, WindowState, arm_mouse_leave_tracking, capture_mouse,
    disarm_mouse_leave_tracking, is_host_window, release_mouse_capture,
};
use super::{Error, most_recent_error_code};

// ############################
// # Reserved custom messages #
// ############################
//
// The window procedure recognizes these private messages in the `WM_APP` range.
// Every id lives in this one block so no two collide.
// `APPBAR_CALLBACK_MESSAGE` is the appbar's own notification channel;
// `WORKER_MESSAGE` is the seam a background worker posts to;
// `APPBAR_REASSERT_MESSAGE` is the re-assert a layout change posts to a bar;
// `DEFERRED_OPERATION_MESSAGE` runs the operations queued outside the handler;
// `WATCH_SIGNAL_MESSAGE` is a worker's signal noted as a pending event.

pub(super) const APPBAR_CALLBACK_MESSAGE: u32 = WM_APP + 0x0001;
const WORKER_MESSAGE: u32 = WM_APP + 0x0002;
pub(super) const APPBAR_REASSERT_MESSAGE: u32 = WM_APP + 0x0003;
pub(super) const DEFERRED_OPERATION_MESSAGE: u32 = WM_APP + 0x0004;
const WATCH_SIGNAL_MESSAGE: u32 = WM_APP + 0x0005;

/// `WM_MOUSELEAVE`, defined locally. Its `windows` binding lives behind a
/// UI-controls feature this crate does not pull in, while the value itself is a
/// stable part of the Win32 message ABI the window procedure receives.
const WM_MOUSELEAVE: u32 = 0x02A3;

// ##################
// # Worker payload #
// ##################

/// A message posted from a background worker to wake the UI thread, delivered to
/// `WindowEventHandler::on_worker_message`. The meaning of `code` and `payload`
/// belongs to the layer above; `platform` only carries them.
#[derive(Clone, Copy, Debug)]
pub struct WorkerMessage {
    pub code: u32,
    pub payload: usize,
}

// ###########################
// # UI-thread wakeup poster #
// ###########################
//
// A worker runs off the UI thread, so it can hold neither an `HWND` (a `!Send`
// raw-pointer newtype) nor any other windows-rs type; the boundary keeps those
// inside `platform`. `WorkerPoster` therefore carries the target window as raw
// integer bits and turns them back into an `HWND` only inside `post`, on this
// side of the boundary. The `post` packing here is the exact inverse of the
// `WORKER_MESSAGE` unpack arm in `window_procedure` below; the two live in this
// one file so the wire contract cannot drift.

/// A `Send` handle a background worker holds to wake a specific window's UI
/// thread. Minted on the UI thread via `WindowHandle::worker_poster`, then moved
/// into the worker, which calls `post` to deliver a `WorkerMessage`.
#[derive(Clone, Copy)]
pub struct WorkerPoster {
    /// The target window's raw bits, deliberately an `isize` rather than an
    /// `HWND`: an integer is `Send`, so the poster crosses to a worker thread
    /// without an `unsafe impl Send` on a handle wrapper, and the boundary
    /// invariant (no windows-rs above `platform`) stays literally true. The
    /// bits are an opaque token we never dereference, reconstructed into an
    /// `HWND` only inside `post`; a stale one merely fails the post, never UB.
    target_window: isize,
}

impl WorkerPoster {
    /// Post a `WorkerMessage` to the target window's queue, waking its UI thread.
    /// Uses `PostMessageW`, which is asynchronous and thread-safe: it enqueues
    /// and returns at once without waiting on the UI thread, so a post racing
    /// shutdown never blocks the worker (a synchronous `SendMessage` would
    /// instead deadlock the join that runs after the pump has stopped). A
    /// destroyed or otherwise invalid target makes `PostMessageW` return `FALSE`,
    /// surfaced here as `WakeupPostError`: defined and harmless (a single lost
    /// sample), and distinct enough for the caller to tell a transiently full
    /// queue from a terminally gone window.
    pub fn post(&self, message: WorkerMessage) -> Result<(), WakeupPostError> {
        // Rebuild the handle from the stored bits only here, inside the boundary.
        let window = HWND(self.target_window as *mut core::ffi::c_void);
        // The exact inverse of the `WORKER_MESSAGE` unpack arm below, which reads
        // `code: wparam.0 as u32` and `payload: lparam.0 as usize`.
        let wparam = WPARAM(message.code as usize);
        let lparam = LPARAM(message.payload as isize);
        // SAFETY: `PostMessageW` only enqueues the message onto the target's
        // queue; it neither dereferences the window nor blocks the caller. An
        // invalid `window` returns an error instead of causing undefined
        // behaviour, so reconstructing the handle from bits is sound.
        let posted = unsafe { PostMessageW(Some(window), WORKER_MESSAGE, wparam, lparam) };
        posted.map_err(|_| WakeupPostError)
    }

    /// Signal the target window with an event it delivers as a pending system
    /// event: after the handler call in progress, never inside one, so the
    /// re-entrancy guard can never drop it the way it drops a nested
    /// `WORKER_MESSAGE`. Signals of one event not yet delivered coalesce. Only
    /// the host acts on a signal.
    pub fn post_signal(&self, event: SystemEvent) -> Result<(), WakeupPostError> {
        let window = HWND(self.target_window as *mut core::ffi::c_void);
        let wparam = WPARAM(usize::from(event.bit()));
        // SAFETY: as in `post`, the call only enqueues; an invalid window fails
        // the post.
        let posted = unsafe { PostMessageW(Some(window), WATCH_SIGNAL_MESSAGE, wparam, LPARAM(0)) };
        posted.map_err(|_| WakeupPostError)
    }
}

impl WindowHandle {
    /// Mint a `Send` poster for this window, to hand to a background worker so it
    /// can wake this UI thread. Called on the UI thread, where the handle lives.
    pub fn worker_poster(self) -> WorkerPoster {
        WorkerPoster {
            target_window: self.hwnd().0 as isize,
        }
    }
}

// ################
// # Wakeup error #
// ################

/// Posting a wakeup to a window failed: `PostMessageW` returned `FALSE`. In
/// practice the target window is gone (destroyed during shutdown) or, far less
/// likely, its message queue is full. It is defined and harmless (a single
/// sample is lost, never more), and `post` returns it so a worker can tell a
/// transiently full queue from a terminally gone window and stop accordingly.
#[derive(Debug)]
pub struct WakeupPostError;

impl Display for WakeupPostError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "failed to post a wakeup message to the target window"
        )
    }
}

impl StandardError for WakeupPostError {}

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
    /// turned the wheel. The position is physical pixels: client-space for every
    /// variant except `Wheel`, whose position is screen-space; the layer above
    /// converts as needed.
    fn on_mouse_input(&mut self, window: WindowHandle, event: MouseEvent);
    /// A keyboard interaction reached `window`: a resolved character (from
    /// `WM_CHAR`) or a recognized command key (from `WM_KEYDOWN`). Only the
    /// focused hub receives these; the no-activate bars never do.
    fn on_key_input(&mut self, window: WindowHandle, event: KeyEvent);
    /// Activation crossed into or out of `window`. `becoming_active` is true when
    /// this window is gaining activation, false when losing it. `other` is the
    /// window on the far side of the swap (the one deactivated when this window
    /// activates, or activated when it deactivates), if any (it can be a
    /// foreign-process window or none). The hub reads `other` to tell an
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
/// borrowed further down the stack, then deliver the pending system events. They
/// go after `action`, so work an event triggers is never overwritten by a stale
/// message that was already being answered.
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
        for event in take_pending_system_events().events() {
            handler.on_system_event(event);
        }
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

/// Ask the run loop to end: `run_message_loop` returns when it reaches the
/// posted `WM_QUIT`. UI thread only: `WM_QUIT` goes to the calling thread's
/// queue, so a call from a worker thread ends nothing.
pub fn request_exit() {
    // SAFETY: posts `WM_QUIT` to this thread's own queue; no handle is involved.
    unsafe {
        PostQuitMessage(0);
    }
}

// ####################
// # Window procedure #
// ####################

pub(super) extern "system" fn window_procedure(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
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
        WM_RBUTTONDOWN | WM_MBUTTONDOWN => {
            // No capture: nothing waits for these releases.
            let button = if message == WM_RBUTTONDOWN {
                MouseButton::Right
            } else {
                MouseButton::Middle
            };
            let position = mouse_position_from(lparam);
            with_current_handler(|handler| {
                handler.on_mouse_input(
                    WindowHandle::from_raw(window),
                    MouseEvent::Pressed { button, position },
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
        WM_MOUSEWHEEL => {
            // The signed wheel movement is the high word of `wparam` (a multiple
            // of 120 per detent, positive away from the user). Sign-extend it.
            let delta = (wparam.0 >> 16) as i16 as i32;
            // Unlike the move/click messages, WM_MOUSEWHEEL reports its position in
            // SCREEN coordinates, not client coordinates. The hub scrolls by
            // `delta` and ignores the position; it is decoded into the same
            // PhysicalPoint shape for a uniform event, and a caller that needs
            // client space must map it itself.
            let position = mouse_position_from(lparam);
            with_current_handler(|handler| {
                handler.on_mouse_input(
                    WindowHandle::from_raw(window),
                    MouseEvent::Wheel { delta, position },
                );
            });
            LRESULT(0)
        }
        WM_KEYDOWN => {
            // Recognize only the five command keys; every other key is left to
            // DefWindowProcW below so TranslateMessage still turns it into its text
            // WM_CHAR; mapping letters here would swallow the character.
            let command_key = match VIRTUAL_KEY(wparam.0 as u16) {
                VK_ESCAPE => Some(Key::Escape),
                VK_RETURN => Some(Key::Enter),
                VK_UP => Some(Key::ArrowUp),
                VK_DOWN => Some(Key::ArrowDown),
                VK_BACK => Some(Key::Backspace),
                _ => None,
            };
            match command_key {
                Some(key) => {
                    with_current_handler(|handler| {
                        handler
                            .on_key_input(WindowHandle::from_raw(window), KeyEvent::Pressed(key));
                    });
                    LRESULT(0)
                }
                // Not a command key: fall through so this keystroke still produces
                // its character on the following WM_CHAR.
                None => unsafe { DefWindowProcW(window, message, wparam, lparam) },
            }
        }
        WM_CHAR => {
            // Control-char trap: TranslateMessage also emits a WM_CHAR for Enter,
            // Esc, Backspace, and Tab, whose code units are C0 controls (< 0x20) or
            // DEL (0x7F). Those keys are commands handled on WM_KEYDOWN, so letting
            // them through would corrupt the query the moment one is pressed.
            // Reject every control unit here, the keyboard analogue of the
            // bar_origin trap `to_bar_local` guards against: a silent miss that
            // passes until exactly those keys are typed. Only a printable scalar
            // survives; a lone surrogate or otherwise invalid scalar decodes to
            // None and is dropped (surrogate-pair input is out of scope).
            let code_unit = wparam.0 as u32;
            if code_unit >= 0x20 && code_unit != 0x7F {
                if let Some(character) = char::from_u32(code_unit) {
                    with_current_handler(|handler| {
                        handler.on_key_input(
                            WindowHandle::from_raw(window),
                            KeyEvent::Character(character),
                        );
                    });
                }
            }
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
        WATCH_SIGNAL_MESSAGE => match SystemEvent::from_bit(wparam.0 as u8) {
            Some(event) => receive_system_broadcast(window, event, message, wparam, lparam),
            None => LRESULT(0),
        },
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
        WM_CLOSE => {
            // Answer without `DefWindowProcW`, which would destroy the window. A
            // destroyed hub would leave a dead handle behind its `Window`, and a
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
        // A registered message has no compile-time id, so it is matched by guard.
        message if is_taskbar_created(message) => {
            receive_system_broadcast(window, SystemEvent::ShellRestarted, message, wparam, lparam)
        }
        _ => {
            // SAFETY: default processing for every unhandled message.
            unsafe { DefWindowProcW(window, message, wparam, lparam) }
        }
    }
}

/// Decode a mouse message's client-space position from `lparam`. The coordinates
/// are signed 16-bit and go negative under a capture-drag or across a
/// multi-monitor virtual desktop, so each is sign-extended, unlike the unsigned
/// dimensions carried by `WM_SIZE`.
fn mouse_position_from(lparam: LPARAM) -> PhysicalPoint {
    PhysicalPoint {
        x: (lparam.0 & 0xFFFF) as i16 as i32,
        y: ((lparam.0 >> 16) & 0xFFFF) as i16 as i32,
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

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{
        APPBAR_CALLBACK_MESSAGE, APPBAR_REASSERT_MESSAGE, DEFERRED_OPERATION_MESSAGE,
        WATCH_SIGNAL_MESSAGE, WORKER_MESSAGE,
    };
    use windows::Win32::UI::WindowsAndMessaging::WM_APP;

    #[test]
    fn the_reserved_messages_are_distinct_and_private() {
        let reserved = [
            APPBAR_CALLBACK_MESSAGE,
            WORKER_MESSAGE,
            APPBAR_REASSERT_MESSAGE,
            DEFERRED_OPERATION_MESSAGE,
            WATCH_SIGNAL_MESSAGE,
        ];
        for (index, message) in reserved.iter().enumerate() {
            assert!(*message >= WM_APP && *message < 0xC000);
            assert!(!reserved[index + 1..].contains(message));
        }
    }
}
