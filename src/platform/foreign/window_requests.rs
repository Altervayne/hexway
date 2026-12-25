//! Minimize and close of another process's window, posted and never waited on,
//! exactly as the window's own buttons ask. Windows lets a few messages below
//! `WM_USER` through to a window of higher integrity (one run as
//! administrator) and does not say which, so nothing can tell beforehand what
//! such a window takes: each act is a short chain of calls, the next tried
//! only when the one before was refused (`post_chain`). A call taken ends the
//! chain, so a close is never sent twice, which would raise a second prompt
//! under an open save prompt. A failure that is not a refusal ends a chain too:
//! it says nothing of what the window takes. `EndTask` is never used. With the
//! shell trace on, each call and its answer is a line, never a title.

// -- Windows Imports --
use windows::Win32::Foundation::{ERROR_INVALID_WINDOW_HANDLE, GetLastError, HWND, LPARAM, WIN32_ERROR, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{
    IsWindowVisible, PostMessageW, SC_CLOSE, SC_MINIMIZE, SW_MINIMIZE, ShowWindowAsync, WM_CLOSE,
    WM_SYSCOMMAND,
};

// -- Crate Imports --
use super::activation::is_refusal;
use super::foreign_window::{ForeignWindow, is_cloaked};
use super::window_dialogs::is_disabled;
use crate::platform::tray::trace_window_request;

// ############
// # Requests #
// ############

/// What a posted request did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PostedRequest {
    Posted,
    /// A window of higher integrity, such as one run as administrator, refuses
    /// Hexway's messages.
    Refused,
    /// The call failed for a reason that is not a refusal, with the window
    /// still there.
    Failed,
    /// The handle no longer names the window.
    Gone,
}

/// How a chain of calls ended: the last call's answer, and whether the
/// fallback was tried.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PostAnswer {
    pub request: PostedRequest,
    /// The fallback was tried: the first call was refused, or of no use.
    pub fallback: bool,
}

/// Run `first`; only when it was refused, run `fallback` too. A call taken, a
/// window gone, or a failure that is not a refusal ends the chain.
fn post_chain(
    first: impl FnOnce() -> PostedRequest,
    fallback: impl FnOnce() -> PostedRequest,
) -> PostAnswer {
    match first() {
        PostedRequest::Refused => PostAnswer { request: fallback(), fallback: true },
        request => PostAnswer { request, fallback: false },
    }
}

/// Ask `window` to minimize: a posted `SC_MINIMIZE`, as its own minimize button
/// does; when that is refused, a posted `ShowWindowAsync(SW_MINIMIZE)`, which
/// also goes first to a window a dialog holds, since such a window drops the
/// command.
pub fn request_minimize(window: ForeignWindow) -> PostAnswer {
    minimize_chain(
        is_disabled(window.handle()),
        || post_message(window, "PostMessage(WM_SYSCOMMAND, SC_MINIMIZE)", WM_SYSCOMMAND, SC_MINIMIZE),
        || minimize_async(window),
    )
}

/// The calls of a minimize: `command` then `show`, or `show` alone for a
/// window `held` by a dialog. Alone, a refusal is only a failure: not every
/// call was refused, so it says nothing of what the window takes.
fn minimize_chain(
    held: bool,
    command: impl FnOnce() -> PostedRequest,
    show: impl FnOnce() -> PostedRequest,
) -> PostAnswer {
    if held {
        let request = match show() {
            PostedRequest::Refused => PostedRequest::Failed,
            request => request,
        };
        return PostAnswer { request, fallback: true };
    }
    post_chain(command, show)
}

/// Ask `window` to close: a posted `SC_CLOSE`, as its own close button does;
/// when that is refused, a posted `WM_CLOSE`. The app's own save prompt is the
/// guard.
pub fn request_close(window: ForeignWindow) -> PostAnswer {
    post_chain(
        || post_message(window, "PostMessage(WM_SYSCOMMAND, SC_CLOSE)", WM_SYSCOMMAND, SC_CLOSE),
        || post_message(window, "PostMessage(WM_CLOSE)", WM_CLOSE, 0),
    )
}

/// Post a show-minimized to `window`'s own queue, skipping the app's own
/// minimize handling. Only a fallback; a window refusing it is `Refused`.
pub fn minimize_async(window: ForeignWindow) -> PostedRequest {
    if !window.is_alive() {
        return PostedRequest::Gone;
    }
    // SAFETY: posts to the window's own queue and returns at once.
    let shown = unsafe { ShowWindowAsync(window.handle(), SW_MINIMIZE).as_bool() };
    // SAFETY: reads this thread's last error right after the call.
    let code = if shown { WIN32_ERROR(0) } else { unsafe { GetLastError() } };
    let request = if shown { PostedRequest::Posted } else { PostedRequest::Refused };
    trace_call(window, "ShowWindowAsync(SW_MINIMIZE)", request, code);
    request
}

fn post_message(window: ForeignWindow, call: &str, message: u32, wparam: u32) -> PostedRequest {
    if !window.is_alive() {
        return PostedRequest::Gone;
    }
    // SAFETY: posts to the window's queue and returns at once.
    let posted = unsafe {
        PostMessageW(Some(window.handle()), message, WPARAM(wparam as usize), LPARAM(0))
    };
    // SAFETY: reads this thread's last error right after a failed post.
    let posted = posted.map_err(|_| unsafe { GetLastError() });
    let request = classify(posted);
    trace_call(window, call, request, posted.err().unwrap_or(WIN32_ERROR(0)));
    request
}

/// What a post that went (`Ok`), or failed with the error, did: access denied
/// is a refusal, an invalid window handle a window gone, and anything else a
/// failure that says nothing of the window.
fn classify(posted: Result<(), WIN32_ERROR>) -> PostedRequest {
    match posted {
        Ok(()) => PostedRequest::Posted,
        Err(error) if is_refusal(false, error) => PostedRequest::Refused,
        Err(error) if error == ERROR_INVALID_WINDOW_HANDLE => PostedRequest::Gone,
        Err(_) => PostedRequest::Failed,
    }
}

// ###########
// # Reading #
// ###########

/// Whether `window` is not visible. A local read; nothing is sent to it.
pub fn window_hidden(window: ForeignWindow) -> bool {
    handle_hidden(window.handle())
}

/// Whether the window with handle bits `bits` is not visible, or names no
/// window. A local read; nothing is sent to it.
pub fn window_hidden_bits(bits: isize) -> bool {
    handle_hidden(HWND(bits as *mut core::ffi::c_void))
}

fn handle_hidden(window: HWND) -> bool {
    // SAFETY: reads the window's visibility on any handle.
    !unsafe { IsWindowVisible(window) }.as_bool()
}

/// Whether DWM cloaks `window`. A local read; nothing is sent to it.
pub fn window_cloaked(window: ForeignWindow) -> bool {
    is_cloaked(window.handle())
}

// #########
// # Trace #
// #########

/// Trace one call made on `window` and its answer.
pub(super) fn trace_call(window: ForeignWindow, call: &str, request: PostedRequest, code: WIN32_ERROR) {
    trace_window_request(|| call_line(window.bits(), call, request, code.0));
}

/// Trace what a look at `window` some time after a call found (`found` is the
/// step the look led to).
pub fn trace_look(window: ForeignWindow, found: impl std::fmt::Debug) {
    trace_window_request(|| look_line(window.bits(), &format!("{found:?}")));
}

/// A look's trace line: the window's handle, and the step the look found.
fn look_line(bits: isize, found: &str) -> String {
    format!("window 0x{bits:X}: look found {found}")
}

/// One call's trace line: the window's handle, the call, and how it ended.
fn call_line(bits: isize, call: &str, request: PostedRequest, code: u32) -> String {
    match request {
        PostedRequest::Posted => format!("window 0x{bits:X}: {call} accepted"),
        PostedRequest::Refused => format!("window 0x{bits:X}: {call} refused (win32 error 0x{code:08X})"),
        PostedRequest::Failed => format!("window 0x{bits:X}: {call} failed (win32 error 0x{code:08X})"),
        PostedRequest::Gone => format!("window 0x{bits:X}: {call} found the window gone (win32 error 0x{code:08X})"),
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{PostAnswer, PostedRequest, call_line, classify, look_line, minimize_chain, post_chain};
    use std::cell::Cell;
    use windows::Win32::Foundation::{
        ERROR_ACCESS_DENIED, ERROR_INVALID_WINDOW_HANDLE, ERROR_NOT_ENOUGH_QUOTA, WIN32_ERROR,
    };

    /// A chain whose calls answer `first` then `second`, with how many ran and
    /// how many were taken.
    fn run(first: PostedRequest, second: PostedRequest) -> (PostAnswer, u32, u32) {
        let calls = Cell::new(0);
        let taken = Cell::new(0);
        let call = |answer: PostedRequest| {
            calls.set(calls.get() + 1);
            if answer == PostedRequest::Posted {
                taken.set(taken.get() + 1);
            }
            answer
        };
        let answer = post_chain(|| call(first), || call(second));
        (answer, calls.get(), taken.get())
    }

    #[test]
    fn a_first_call_taken_ends_the_chain_with_no_second_send() {
        let (answer, calls, taken) = run(PostedRequest::Posted, PostedRequest::Posted);
        assert_eq!(answer, PostAnswer { request: PostedRequest::Posted, fallback: false });
        assert_eq!((calls, taken), (1, 1), "a close taken is never sent again");
    }

    #[test]
    fn a_refused_first_call_falls_back_once_and_the_fallback_answers() {
        let (answer, calls, taken) = run(PostedRequest::Refused, PostedRequest::Posted);
        assert_eq!(answer, PostAnswer { request: PostedRequest::Posted, fallback: true });
        assert_eq!((calls, taken), (2, 1), "only one of the two is taken");
    }

    #[test]
    fn both_calls_refused_end_refused_with_the_fallback_tried() {
        let (answer, calls, taken) = run(PostedRequest::Refused, PostedRequest::Refused);
        assert_eq!(answer, PostAnswer { request: PostedRequest::Refused, fallback: true });
        assert_eq!((calls, taken), (2, 0));
    }

    #[test]
    fn a_window_held_by_a_dialog_is_minimized_without_the_command_it_drops() {
        let answer = minimize_chain(true, || panic!("dropped by the window"), || PostedRequest::Posted);
        assert_eq!(answer, PostAnswer { request: PostedRequest::Posted, fallback: true });
        let denied = minimize_chain(true, || panic!("dropped by the window"), || PostedRequest::Refused);
        assert_eq!(denied, PostAnswer { request: PostedRequest::Failed, fallback: true }, "one call is not every call");
        let both = minimize_chain(false, || PostedRequest::Refused, || PostedRequest::Refused);
        assert_eq!(both.request, PostedRequest::Refused);
        let answer = minimize_chain(false, || PostedRequest::Posted, || panic!("the command was taken"));
        assert_eq!(answer, PostAnswer { request: PostedRequest::Posted, fallback: false });
    }

    #[test]
    fn a_window_gone_is_never_tried_again() {
        let (answer, calls, _) = run(PostedRequest::Gone, PostedRequest::Posted);
        assert_eq!(answer, PostAnswer { request: PostedRequest::Gone, fallback: false });
        assert_eq!(calls, 1);
        let (answer, calls, _) = run(PostedRequest::Refused, PostedRequest::Gone);
        assert_eq!(answer.request, PostedRequest::Gone);
        assert_eq!(calls, 2);
    }

    #[test]
    fn a_failure_that_is_not_a_refusal_ends_the_chain_and_is_not_a_window_gone() {
        let (answer, calls, taken) = run(PostedRequest::Failed, PostedRequest::Posted);
        assert_eq!(answer, PostAnswer { request: PostedRequest::Failed, fallback: false });
        assert_eq!((calls, taken), (1, 0));
    }

    #[test]
    fn a_post_is_refused_only_by_access_denied_gone_only_by_an_invalid_handle_and_failed_otherwise() {
        assert_eq!(classify(Ok(())), PostedRequest::Posted);
        assert_eq!(classify(Err(ERROR_ACCESS_DENIED)), PostedRequest::Refused);
        assert_eq!(classify(Err(ERROR_INVALID_WINDOW_HANDLE)), PostedRequest::Gone);
        assert_eq!(classify(Err(ERROR_NOT_ENOUGH_QUOTA)), PostedRequest::Failed);
        assert_eq!(classify(Err(WIN32_ERROR(0))), PostedRequest::Failed);
    }

    #[test]
    fn a_trace_line_names_the_window_by_handle_and_the_call_by_its_answer() {
        assert_eq!(
            call_line(0x1A2B, "PostMessage(WM_CLOSE)", PostedRequest::Posted, 0),
            "window 0x1A2B: PostMessage(WM_CLOSE) accepted"
        );
        assert_eq!(
            call_line(0x1A2B, "ShowWindowAsync(SW_MINIMIZE)", PostedRequest::Refused, 5),
            "window 0x1A2B: ShowWindowAsync(SW_MINIMIZE) refused (win32 error 0x00000005)"
        );
        assert_eq!(
            call_line(0x1A2B, "PostMessage(WM_CLOSE)", PostedRequest::Gone, 1400),
            "window 0x1A2B: PostMessage(WM_CLOSE) found the window gone (win32 error 0x00000578)"
        );
        assert_eq!(
            call_line(0x1A2B, "PostMessage(WM_CLOSE)", PostedRequest::Failed, 1816),
            "window 0x1A2B: PostMessage(WM_CLOSE) failed (win32 error 0x00000718)"
        );
        assert_eq!(look_line(0x1A2B, "Minimize(Stuck)"), "window 0x1A2B: look found Minimize(Stuck)");
    }
}
