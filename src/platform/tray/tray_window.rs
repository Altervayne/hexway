//! The windows apps look for: a `Shell_TrayWnd`, topmost and never shown,
//! with a `TrayNotifyWnd` child, created on the tray thread. Elevated apps'
//! `WM_COPYDATA` and Explorer's `TaskbarCreated` are let through. Its window
//! procedure answers the tray's traffic and nothing else: a close sent by
//! another process never ends it, every other message is the default's, and
//! a message that panics the tray ends its loop, never the process. Both
//! windows tell the shell trace what they leave to the default. While the
//! trace is on, the tray window also names itself as the taskbar list's
//! target, so apps' overlay, progress and thumbnail calls reach the trace.

// -- Std Imports --
use std::sync::OnceLock;

// -- Windows Imports --
use windows::Win32::Foundation::{HANDLE, HINSTANCE, HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::DataExchange::COPYDATASTRUCT;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::{
    ChangeWindowMessageFilterEx, CreateWindowExW, DefWindowProcW, DestroyWindow, HWND_BOTTOM, MSGFLT_ALLOW,
    PostQuitMessage, RegisterClassExW, RemovePropW, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SetPropW, SetWindowPos,
    WINDOW_EX_STYLE, WM_CLOSE,
    WM_COPYDATA, WM_TIMER, WNDCLASSEXW, WS_CHILD, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};
use windows::core::{PCWSTR, w};

// -- Crate Imports --
use super::shell_trace::{shell_trace_enabled, trace_tray_copy, trace_tray_message};
use super::shell_trays::TRAY_CLASS;
use super::trace_lines::TraceWindow;
use super::tray_events::{explorer_broadcast, take_orders, timer_fired};
use super::tray_thread::receive_copy;
use crate::platform::callback_guard::caught;
use crate::platform::most_recent_error_code;
use crate::platform::reserved_messages::TRAY_ORDER_MESSAGE;
use crate::platform::system_event::{allow_taskbar_created, is_taskbar_created};

/// The child apps walk to for the tray's place.
const NOTIFY_CLASS: PCWSTR = w!("TrayNotifyWnd");
/// The property shell32's taskbar list reads on the first `Shell_TrayWnd` to
/// find the window its overlay, progress and thumbnail calls are sent to.
const TASKBAND_PROPERTY: PCWSTR = w!("TaskbandHWND");
/// The most bytes of one payload copied; a larger one is answered with
/// nothing and goes nowhere.
const MOST_COPIED: usize = 64 * 1024;

static CLASSES: OnceLock<Result<(), u32>> = OnceLock::new();

/// The tray window and its child, both owned by the tray thread.
#[derive(Clone, Copy)]
pub(super) struct TrayWindows {
    pub(super) tray: HWND,
}

/// Create the windows on the calling thread, which owns them from here on.
pub(super) fn create_tray_windows() -> Result<TrayWindows, u32> {
    (*CLASSES.get_or_init(register_classes))?;
    let instance = module_instance()?;
    // SAFETY: registered classes and this module; zero size, never shown.
    let tray = unsafe {
        CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
            TRAY_CLASS,
            PCWSTR::null(),
            WS_POPUP,
            0,
            0,
            0,
            0,
            None,
            None,
            Some(instance),
            None,
        )
    }
    .map_err(|_| most_recent_error_code())?;
    // SAFETY: as above, a child of the tray window just made.
    let notify = unsafe {
        CreateWindowExW(WINDOW_EX_STYLE(0), NOTIFY_CLASS, PCWSTR::null(), WS_CHILD, 0, 0, 0, 0, Some(tray), None, Some(instance), None)
    };
    if notify.is_err() {
        let code = most_recent_error_code();
        destroy_tray_windows(TrayWindows { tray });
        return Err(code);
    }
    // SAFETY: a window this thread owns; the filter struct is optional.
    unsafe {
        let _ = ChangeWindowMessageFilterEx(tray, WM_COPYDATA, MSGFLT_ALLOW, None);
    }
    allow_taskbar_created(tray);
    if shell_trace_enabled() {
        // SAFETY: a property on a window this thread owns, removed before
        // the window is destroyed.
        unsafe {
            let _ = SetPropW(tray, TASKBAND_PROPERTY, Some(HANDLE(tray.0)));
        }
    }
    Ok(TrayWindows { tray })
}

/// Move the tray window below every other, so apps find Explorer's first.
pub(super) fn lower_tray_window(windows: TrayWindows) {
    // SAFETY: a window this thread owns; no move, no size, no activation.
    unsafe {
        let _ = SetWindowPos(windows.tray, Some(HWND_BOTTOM), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
    }
}

/// Destroy the windows; the child goes with its parent.
pub(super) fn destroy_tray_windows(windows: TrayWindows) {
    // SAFETY: a window this thread created, destroyed once; its property is
    // removed first, absent or not.
    unsafe {
        let _ = RemovePropW(windows.tray, TASKBAND_PROPERTY);
        let _ = DestroyWindow(windows.tray);
    }
}

fn register_classes() -> Result<(), u32> {
    let instance = module_instance()?;
    for (name, procedure) in [
        (TRAY_CLASS, tray_window_procedure as unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM) -> LRESULT),
        (NOTIFY_CLASS, notify_window_procedure),
    ] {
        let class = WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(procedure),
            hInstance: instance,
            lpszClassName: name,
            ..Default::default()
        };
        // SAFETY: a fully initialized class with a static name.
        if unsafe { RegisterClassExW(&class) } == 0 {
            return Err(most_recent_error_code());
        }
    }
    Ok(())
}

fn module_instance() -> Result<HINSTANCE, u32> {
    // SAFETY: null asks for this process's module.
    let module = unsafe { GetModuleHandleW(None) }.map_err(|_| most_recent_error_code())?;
    Ok(HINSTANCE(module.0))
}

unsafe extern "system" fn notify_window_procedure(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let _ = caught(|| match message {
        WM_COPYDATA => trace_tray_copy(TraceWindow::Notify, message, wparam, lparam),
        _ => trace_tray_message(TraceWindow::Notify, message, wparam, lparam),
    });
    // SAFETY: the default processing for a window that does nothing itself.
    unsafe { DefWindowProcW(window, message, wparam, lparam) }
}

unsafe extern "system" fn tray_window_procedure(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    // An app's message that panics the tray answers nothing and ends the
    // tray's loop: the role is given back and the taskbar with it.
    caught(|| answer_message(window, message, wparam, lparam)).unwrap_or_else(|| {
        // SAFETY: ends this thread's own loop.
        unsafe { PostQuitMessage(0) };
        LRESULT(0)
    })
}

fn answer_message(window: HWND, message: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match message {
        WM_COPYDATA => {
            trace_tray_copy(TraceWindow::Tray, message, wparam, lparam);
            match copied(lparam) {
                Some((kind, bytes)) => LRESULT(receive_copy(kind, wparam.0, bytes)),
                None => LRESULT(0),
            }
        }
        TRAY_ORDER_MESSAGE => {
            take_orders();
            LRESULT(0)
        }
        WM_TIMER => {
            timer_fired(wparam.0);
            LRESULT(0)
        }
        WM_CLOSE => LRESULT(0),
        message if is_taskbar_created(message) => {
            explorer_broadcast();
            LRESULT(0)
        }
        _ => {
            trace_tray_message(TraceWindow::Tray, message, wparam, lparam);
            // SAFETY: the default processing for everything the tray leaves.
            unsafe { DefWindowProcW(window, message, wparam, lparam) }
        }
    }
}

/// The payload a `WM_COPYDATA` carries, copied out: its kind and its bytes.
fn copied(lparam: LPARAM) -> Option<(usize, Vec<u8>)> {
    let data = lparam.0 as *const COPYDATASTRUCT;
    if data.is_null() {
        return None;
    }
    // SAFETY: the system keeps the structure valid while the message is
    // handled; it is read once here and never kept.
    let data = unsafe { &*data };
    let length = data.cbData as usize;
    if length > MOST_COPIED || (length > 0 && data.lpData.is_null()) {
        return None;
    }
    let bytes = if length == 0 {
        Vec::new()
    } else {
        // SAFETY: `cbData` bytes at `lpData`, valid for the message, copied
        // before it is answered.
        unsafe { std::slice::from_raw_parts(data.lpData as *const u8, length) }.to_vec()
    };
    Some((data.dwData, bytes))
}
