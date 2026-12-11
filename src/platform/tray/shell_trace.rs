//! The shell trace, on only while `HEXWAY_TRACE_SHELL=1`: one stderr line
//! for each message the tray windows receive that the tray does not handle,
//! for each registered message a bar receives and leaves to the default, and
//! for each event and decision while the hidden icons' face waits on a menu,
//! for each app's jump list asked for (where its ID came from), each app's
//! own file read and each item run (its verb and HRESULT), and for each press
//! and release on a bar or the status window, with the activation and focus
//! around them and what came of each, and for 2 s after the notification
//! center is asked for, each window coming to the front; each of the press
//! and foreground lines carries its time in milliseconds since the trace's
//! first line. Each overlay or progress call has its lines too (received,
//! taken or refused with its reason), and each ask of the windows for
//! `TaskbarButtonCreated` (the windows left unasked past the cap too), the
//! elevation probe falling back to `WM_NULL`, and each call that minimizes,
//! closes or restores a window run as administrator, with how it ended and
//! what the look at the result found, and the Windows key hook dropping a
//! stale hold or reinstalling after a silent removal, and each grant of the
//! foreground to a process, with whether Windows took it. A known copy kind is
//! said once. It reads and writes nothing but stderr, and never changes how
//! a message is answered. The tray thread and the UI thread share one
//! limiter, so the trace stays within 50 lines a second across both.

// -- Std Imports --
use std::io::Write;
use std::sync::{Mutex, MutexGuard, OnceLock};
use std::time::{Duration, Instant};

// -- Windows Imports --
use windows::Win32::Foundation::{LPARAM, WPARAM};
use windows::Win32::System::DataExchange::{COPYDATASTRUCT, GetClipboardFormatNameW};

// -- Crate Imports --
use super::trace_lines::{
    CopyHeader, SHOWN_BYTES, TraceLimiter, TraceWindow, TracedMessage, held_back_line, is_registered_message,
    known_kind_line, message_line,
};
use crate::tray::payload_kind;

/// The environment variable that turns the trace on.
const TRACE_VARIABLE: &str = "HEXWAY_TRACE_SHELL";
/// The longest registered name read; atom names stop at 255 characters.
const LONGEST_NAME: usize = 256;

/// How long the foreground is watched after the notification center is asked
/// for.
const FOREGROUND_WATCH: Duration = Duration::from_secs(2);

static ENABLED: OnceLock<bool> = OnceLock::new();
static TRACE: OnceLock<Mutex<TraceState>> = OnceLock::new();
/// Until when the foreground's changes are traced.
static FOREGROUND_UNTIL: Mutex<Option<Instant>> = Mutex::new(None);

pub(super) struct TraceState {
    origin: Instant,
    limiter: TraceLimiter,
    /// The known copy kinds already said, per window.
    said_kinds: Vec<(TraceWindow, usize)>,
}

/// Whether the trace is on, read once.
pub(super) fn shell_trace_enabled() -> bool {
    *ENABLED.get_or_init(|| std::env::var_os(TRACE_VARIABLE).is_some_and(|value| value == "1"))
}

/// Trace one line about the hidden icons' face waiting on an app's menu:
/// what an event showed of a window, or what the hold made of it. A line
/// never carries a title.
pub fn trace_menu_hold(line: impl FnOnce() -> String) {
    if !shell_trace_enabled() {
        return;
    }
    if let Some(mut state) = trace_state() {
        write_admitted(&mut state, || format!("hexway: trace: menu hold: {}", line()));
    }
}

/// Trace one badge line, already complete (see `trace_lines`): a call
/// received, taken or refused, or the windows asked for `TaskbarButtonCreated`.
/// A line never carries a title, a tip or an icon's contents.
pub(super) fn trace_badge(line: impl FnOnce() -> String) {
    if !shell_trace_enabled() {
        return;
    }
    if let Some(mut state) = trace_state() {
        write_admitted(&mut state, line);
    }
}

/// Trace one line about the elevation probe: a fact about how it runs, never a
/// window's title.
pub(in crate::platform) fn trace_elevation_probe(line: impl FnOnce() -> String) {
    if !shell_trace_enabled() {
        return;
    }
    if let Some(mut state) = trace_state() {
        write_admitted(&mut state, || format!("hexway: trace: elevation probe: {}", line()));
    }
}

/// Trace one line about the Windows key hook: a stale hold dropped or a
/// reinstall after a silent removal, never a typed key.
pub(in crate::platform) fn trace_win_key(line: impl FnOnce() -> String) {
    if !shell_trace_enabled() {
        return;
    }
    if let Some(mut state) = trace_state() {
        write_admitted(&mut state, || format!("hexway: trace: win key: {}", line()));
    }
}

/// Trace one line about a grant of the foreground to a process: whose it is,
/// the file it runs, and whether Windows took the grant.
pub(in crate::platform) fn trace_foreground_grant(line: impl FnOnce() -> String) {
    if !shell_trace_enabled() {
        return;
    }
    if let Some(mut state) = trace_state() {
        write_admitted(&mut state, || format!("hexway: trace: foreground grant: {}", line()));
    }
}

/// Trace one line about a request to another process's window (a call made
/// and how it ended, a look at the result), never a window's title.
pub(in crate::platform) fn trace_window_request(line: impl FnOnce() -> String) {
    if !shell_trace_enabled() {
        return;
    }
    if let Some(mut state) = trace_state() {
        write_admitted(&mut state, || format!("hexway: trace: window request: {}", line()));
    }
}

/// Trace one line about an app's jump list as a worker read it: its ID, the
/// hash naming its file, and what the file held, never an item's title or
/// path.
pub fn trace_jump_list(line: impl FnOnce() -> String) {
    if !shell_trace_enabled() {
        return;
    }
    if let Some(mut state) = trace_state() {
        write_admitted(&mut state, || format!("hexway: trace: jump list: {}", line()));
    }
}

/// Trace one line about a press or a release on a bar or the status window,
/// or what came of it: window roles, element kinds and tray icon ids, never
/// a title or a tip.
pub fn trace_click(line: impl FnOnce() -> String) {
    if !shell_trace_enabled() {
        return;
    }
    if let Some(mut state) = trace_state() {
        let at = state.origin.elapsed().as_millis();
        write_admitted(&mut state, || format!("hexway: trace: click: {at} ms: {}", line()));
    }
}

/// Watch the foreground in the click trace for 2 s from now: the notification
/// center was asked for, and its host is learned from what comes forward.
pub(in crate::platform) fn watch_foreground_in_trace() {
    if !shell_trace_enabled() {
        return;
    }
    if let Ok(mut until) = FOREGROUND_UNTIL.lock() {
        *until = Some(Instant::now() + FOREGROUND_WATCH);
    }
}

/// Trace the foreground changing to the window `describe` says, while the
/// foreground is watched.
pub(in crate::platform) fn trace_foreground_change(describe: impl FnOnce() -> String) {
    if !shell_trace_enabled() {
        return;
    }
    let watched = FOREGROUND_UNTIL.lock().ok().and_then(|until| *until).is_some_and(|until| Instant::now() <= until);
    if watched {
        trace_click(|| format!("foreground changed to {}", describe()));
    }
}

/// Trace a message a tray window leaves to the default.
pub(super) fn trace_tray_message(window: TraceWindow, message: u32, wparam: WPARAM, lparam: LPARAM) {
    if shell_trace_enabled() {
        write_message(window, message, wparam, lparam, None);
    }
}

/// Trace a registered message a window leaves to the default, when
/// `is_bar` says it is a bar; asked only while the trace is on.
pub(in crate::platform) fn trace_bar_message(
    is_bar: impl FnOnce() -> bool,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) {
    if shell_trace_enabled() && is_registered_message(message) && is_bar() {
        write_message(TraceWindow::Bar, message, wparam, lparam, None);
    }
}

/// Trace a `WM_COPYDATA` a tray window received. A kind the tray window
/// handles is said the first time only; any other copy is said every time,
/// with its header and first bytes.
pub(super) fn trace_tray_copy(window: TraceWindow, message: u32, wparam: WPARAM, lparam: LPARAM) {
    if !shell_trace_enabled() {
        return;
    }
    let Some(copy) = copy_header(lparam) else {
        write_message(window, message, wparam, lparam, None);
        return;
    };
    if window != TraceWindow::Tray || payload_kind(copy.kind).is_none() {
        write_message(window, message, wparam, lparam, Some(&copy));
        return;
    }
    let Some(mut state) = trace_state() else {
        return;
    };
    if state.said_kinds.contains(&(window, copy.kind)) {
        return;
    }
    state.said_kinds.push((window, copy.kind));
    write_admitted(&mut state, || known_kind_line(window, copy.kind));
}

fn write_message(window: TraceWindow, message: u32, wparam: WPARAM, lparam: LPARAM, copy: Option<&CopyHeader>) {
    let Some(mut state) = trace_state() else {
        return;
    };
    write_admitted(&mut state, || {
        let name = is_registered_message(message).then(|| registered_name(message)).flatten();
        let name = name.as_deref();
        message_line(&TracedMessage { window, message, name, wparam: wparam.0, lparam: lparam.0, copy })
    });
}

pub(super) fn trace_state() -> Option<MutexGuard<'static, TraceState>> {
    let trace = TRACE.get_or_init(|| {
        Mutex::new(TraceState { origin: Instant::now(), limiter: TraceLimiter::default(), said_kinds: Vec::new() })
    });
    trace.lock().ok()
}

/// Write the line `line` makes when the limiter lets it through, after the
/// count the last second held back. Written under the lock, so lines from
/// both threads keep their order; a failed write is dropped.
pub(super) fn write_admitted(state: &mut TraceState, line: impl FnOnce() -> String) {
    let now = state.origin.elapsed().as_millis() as u64;
    let admission = state.limiter.admit(now);
    let mut stderr = std::io::stderr().lock();
    if let Some(count) = admission.held_back {
        let _ = writeln!(stderr, "{}", held_back_line(count));
    }
    if admission.write {
        let _ = writeln!(stderr, "{}", line());
    }
}

/// The name a registered message was registered under, read from the atom
/// table it shares with clipboard formats.
fn registered_name(message: u32) -> Option<String> {
    let mut buffer = [0u16; LONGEST_NAME];
    // SAFETY: a writable buffer whose length the call is given.
    let length = unsafe { GetClipboardFormatNameW(message, &mut buffer) };
    let length = usize::try_from(length).ok().filter(|length| *length > 0)?;
    Some(String::from_utf16_lossy(&buffer[..length.min(LONGEST_NAME)]))
}

/// A copy's kind, its length and its first bytes, read without keeping any.
fn copy_header(lparam: LPARAM) -> Option<CopyHeader> {
    let data = lparam.0 as *const COPYDATASTRUCT;
    if data.is_null() {
        return None;
    }
    // SAFETY: the system keeps the structure valid while the message is
    // handled; it is read here, before the message is answered.
    let data = unsafe { &*data };
    let shown = (data.cbData as usize).min(SHOWN_BYTES);
    let first_bytes = if shown == 0 || data.lpData.is_null() {
        Vec::new()
    } else {
        // SAFETY: at most `cbData` bytes at `lpData`, valid for the message.
        unsafe { std::slice::from_raw_parts(data.lpData as *const u8, shown) }.to_vec()
    };
    Some(CopyHeader { kind: data.dwData, length: data.cbData, first_bytes })
}
