//! An app of the person's: an ordinary window in a process of its own, which
//! says every key and button that reaches it, and when it gets or loses the
//! front. `HEXWAY_RING_PLACE` puts it on the left or on the right.

// -- Windows Imports --
use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::Graphics::Gdi::{COLOR_WINDOW, HBRUSH};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DispatchMessageW, GetMessageW, IDC_ARROW, LoadCursorW, MSG, RegisterClassExW,
    WINDOW_EX_STYLE, WINDOW_STYLE, WM_KEYDOWN, WM_KEYUP, WM_KILLFOCUS, WM_LBUTTONDOWN, WM_SETFOCUS, WM_SYSKEYDOWN,
    WM_SYSKEYUP, WM_XBUTTONDOWN, WM_XBUTTONUP, WNDCLASSEXW, WNDPROC, WS_OVERLAPPEDWINDOW, WS_VISIBLE,
};
use windows::core::w;

// -- Crate Imports --
use super::part::{say, say_ready, setting, settles};
use crate::platform::ScreenRectangle;

pub(super) fn run() {
    let left = if setting("HEXWAY_RING_PLACE") == "right" { 620 } else { 80 };
    let place = ScreenRectangle { left, top: 80, right: left + 460, bottom: 480 };
    let window = make_window(WS_OVERLAPPEDWINDOW | WS_VISIBLE, WINDOW_EX_STYLE(0), place, Some(app_procedure));
    say_ready(window);
    pump();
}

/// A window of this process, on this thread, answered by `procedure`.
pub(super) fn make_window(style: WINDOW_STYLE, extended: WINDOW_EX_STYLE, place: ScreenRectangle, procedure: WNDPROC) -> HWND {
    let class_name = w!("HexwayRingProbe");
    // SAFETY: the module handle of this process and the system's own cursor.
    let (instance, cursor) = unsafe { (GetModuleHandleW(None), LoadCursorW(None, IDC_ARROW)) };
    let instance = HINSTANCE::from(instance.expect("this process's module"));
    let class = WNDCLASSEXW {
        cbSize: size_of::<WNDCLASSEXW>() as u32,
        lpfnWndProc: procedure,
        hInstance: instance,
        hCursor: cursor.unwrap_or_default(),
        // A system colour plus one stands for its brush.
        hbrBackground: HBRUSH((COLOR_WINDOW.0 as usize + 1) as *mut core::ffi::c_void),
        lpszClassName: class_name,
        ..Default::default()
    };
    // SAFETY: a fully set class, registered once per process.
    unsafe { RegisterClassExW(&class) };
    let (width, height) = (place.right - place.left, place.bottom - place.top);
    // SAFETY: a registered class and valid bounds; this thread pumps the
    // window until its process ends.
    unsafe {
        CreateWindowExW(
            extended,
            class_name,
            w!("Hexway ring probe"),
            style,
            place.left,
            place.top,
            width,
            height,
            None,
            None,
            Some(instance),
            None,
        )
    }
    .expect("a window")
}

/// Dispatch this thread's messages until the process ends.
pub(super) fn pump() {
    let mut message = MSG::default();
    // SAFETY: the standard loop over this thread's own queue.
    while unsafe { GetMessageW(&mut message, None, 0, 0) }.0 > 0 {
        // SAFETY: a message just read from this thread's queue.
        unsafe { DispatchMessageW(&message) };
    }
}

extern "system" fn app_procedure(window: HWND, message: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    let key = wparam.0;
    let button = (wparam.0 >> 16) & 0xFFFF;
    if settles(window, message, wparam) {
        return LRESULT(0);
    }
    match message {
        WM_KEYDOWN | WM_SYSKEYDOWN => say(&format!("keydown {key}")),
        WM_KEYUP | WM_SYSKEYUP => say(&format!("keyup {key}")),
        WM_XBUTTONDOWN => say(&format!("sidedown {button}")),
        WM_XBUTTONUP => say(&format!("sideup {button}")),
        WM_LBUTTONDOWN => say("leftdown"),
        WM_SETFOCUS => say("has the keys"),
        WM_KILLFOCUS => say("lost the keys"),
        // SAFETY: the default handling of a message this window received.
        _ => return unsafe { DefWindowProcW(window, message, wparam, lparam) },
    }
    LRESULT(0)
}
