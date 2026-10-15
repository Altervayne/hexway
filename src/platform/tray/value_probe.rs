//! A trace-only watch on File Explorer's copy progress, on only while the
//! shell trace is and the role is held: an out-of-context hook on value
//! changes, on a small thread of its own, since asking a window for its
//! accessible object is a call into another process that can block and
//! must never hold the tray thread. Only windows under an
//! `OperationStatusWindow` root are looked at; each change prints the
//! window, the object and child ids, the window's class, and the value and
//! name its accessible object gives. Nothing is kept. The thread stops when
//! the watch is dropped, waited for at most 1 s and otherwise left to end
//! on its own.

// -- Std Imports --
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc::{Receiver, channel};
use std::thread::JoinHandle;
use std::time::Duration;

// -- Windows Imports --
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::System::Variant::{VARIANT, VariantClear};
use windows::Win32::UI::Accessibility::{AccessibleObjectFromEvent, HWINEVENTHOOK, IAccessible, SetWinEventHook, UnhookWinEvent};
use windows::Win32::UI::WindowsAndMessaging::{
    DispatchMessageW, EVENT_OBJECT_VALUECHANGE, GA_ROOT, GetAncestor, GetClassNameW, GetMessageW, MSG, PM_NOREMOVE,
    PeekMessageW, PostThreadMessageW, TranslateMessage, WINEVENT_OUTOFCONTEXT, WINEVENT_SKIPOWNPROCESS, WM_QUIT,
};

// -- Crate Imports --
use super::shell_trace::{shell_trace_enabled, trace_line};
use crate::platform::callback_guard::caught;
use crate::platform::com::ComApartment;

/// The class of File Explorer's copy dialog.
const OPERATION_STATUS_CLASS: &str = "OperationStatusWindow";
/// How long dropping the watch waits for its thread.
const STOP_WAIT: Duration = Duration::from_secs(1);

/// How the watch is told to stop: the flag, and the thread's id once its
/// queue exists. Each side writes its own and then reads the other's, so
/// either the thread sees the flag before it waits or the quit message
/// reaches its queue.
#[derive(Default)]
struct StopSignal {
    stop: AtomicBool,
    thread_id: AtomicU32,
}

/// The running watch: its thread, told to stop when dropped.
pub(super) struct ValueProbe {
    signal: Arc<StopSignal>,
    done: Receiver<()>,
    thread: Option<JoinHandle<()>>,
}

/// Start the watch while the shell trace is on; `None` otherwise, or when
/// its thread does not start.
pub(super) fn start_value_probe() -> Option<ValueProbe> {
    if !shell_trace_enabled() {
        return None;
    }
    let signal = Arc::new(StopSignal::default());
    let thread_signal = Arc::clone(&signal);
    let (done_sender, done) = channel();
    let thread = std::thread::Builder::new()
        .name("tray-value-trace".to_owned())
        .spawn(move || {
            watch(&thread_signal);
            let _ = done_sender.send(());
        })
        .ok()?;
    Some(ValueProbe { signal, done, thread: Some(thread) })
}

impl Drop for ValueProbe {
    fn drop(&mut self) {
        self.signal.stop.store(true, Ordering::SeqCst);
        let thread_id = self.signal.thread_id.load(Ordering::SeqCst);
        if thread_id != 0 {
            // SAFETY: posts a quit message to the watch thread's queue.
            unsafe {
                let _ = PostThreadMessageW(thread_id, WM_QUIT, WPARAM(0), LPARAM(0));
            }
        }
        // A thread held inside another process's call sees the flag when it
        // returns, and ends on its own.
        if self.done.recv_timeout(STOP_WAIT).is_ok() {
            if let Some(thread) = self.thread.take() {
                let _ = thread.join();
            }
        }
    }
}

fn watch(signal: &StopSignal) {
    let _apartment = ComApartment::enter_single_threaded();
    let mut message = MSG::default();
    // SAFETY: makes this thread's queue, so the quit message has somewhere
    // to land, then reads this thread's id.
    let thread_id = unsafe {
        let _ = PeekMessageW(&mut message, None, 0, 0, PM_NOREMOVE);
        GetCurrentThreadId()
    };
    signal.thread_id.store(thread_id, Ordering::SeqCst);
    if signal.stop.load(Ordering::SeqCst) {
        return;
    }
    // SAFETY: an out-of-context hook on this thread, which pumps for it until
    // it is unhooked below.
    let hook = unsafe {
        SetWinEventHook(
            EVENT_OBJECT_VALUECHANGE,
            EVENT_OBJECT_VALUECHANGE,
            None,
            Some(value_changed),
            0,
            0,
            WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS,
        )
    };
    if hook.is_invalid() {
        trace_line(|| "hexway: trace: value watch did not start".to_owned());
    } else {
        // SAFETY: the standard loop on this thread's queue; it ends on
        // `WM_QUIT`, a failure, or the flag seen after a message.
        unsafe {
            while !signal.stop.load(Ordering::SeqCst) && GetMessageW(&mut message, None, 0, 0).0 > 0 {
                let _ = TranslateMessage(&message);
                DispatchMessageW(&message);
            }
        }
    }
    if !hook.is_invalid() {
        // SAFETY: the hook this thread set, removed once.
        unsafe {
            let _ = UnhookWinEvent(hook);
        }
    }
}

unsafe extern "system" fn value_changed(
    _hook: HWINEVENTHOOK,
    _event: u32,
    window: HWND,
    object: i32,
    child: i32,
    _thread: u32,
    _time: u32,
) {
    let _ = caught(|| say_value(window, object, child));
}

/// Print a value change of `window` when its root is a copy dialog.
fn say_value(window: HWND, object: i32, child: i32) {
    if window.0.is_null() {
        return;
    }
    // SAFETY: reads the window's own root locally; any handle is safe.
    let root = unsafe { GetAncestor(window, GA_ROOT) };
    if class_of(root) != OPERATION_STATUS_CLASS {
        return;
    }
    let mut accessible: Option<IAccessible> = None;
    let mut variant = VARIANT::default();
    // SAFETY: both out-parameters outlive the call; the child variant is
    // cleared below. The call may block on the dialog's process, which only
    // holds this thread.
    let found = unsafe { AccessibleObjectFromEvent(window, object as u32, child as u32, &mut accessible, &mut variant) };
    let (value, name) = match (found, &accessible) {
        // SAFETY: calls on the object just returned, with its own child variant.
        (Ok(()), Some(accessible)) => unsafe {
            (accessible.get_accValue(&variant).map(|text| text.to_string()), accessible.get_accName(&variant).map(|text| text.to_string()))
        },
        _ => (Err(windows::core::Error::empty()), Err(windows::core::Error::empty())),
    };
    // SAFETY: the variant the call above filled, cleared once.
    let _ = unsafe { VariantClear(&mut variant) };
    let shown = |text: windows::core::Result<String>| text.map_or_else(|_| "none".to_owned(), |text| format!("{text:?}"));
    trace_line(|| {
        format!(
            "hexway: trace: value window 0x{:X} object {object} child {child} class {:?} value {} name {}",
            window.0 as usize,
            class_of(window),
            shown(value),
            shown(name)
        )
    });
}

fn class_of(window: HWND) -> String {
    let mut buffer = [0u16; 256];
    // SAFETY: the buffer outlives the call, which writes within its length.
    let length = unsafe { GetClassNameW(window, &mut buffer) }.max(0) as usize;
    String::from_utf16_lossy(&buffer[..length.min(buffer.len())])
}
