//! A small bright window for tests that record the screen: a magenta swatch
//! with a label, top-most and never activated, on a thread of its own that
//! pumps its messages so Windows never takes it for hung. It can be left out
//! of screen captures, to see whether a recording honours that.

// -- Std Imports --
use std::sync::mpsc::channel;
use std::thread::{self, JoinHandle};

// -- Windows Imports --
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, CreateSolidBrush, DT_CENTER, DT_SINGLELINE, DT_VCENTER, DrawTextW, EndPaint, PAINTSTRUCT, SetBkMode,
    TRANSPARENT,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DispatchMessageW, GetClientRect, GetMessageW, GetWindowTextW, MSG, PostMessageW,
    PostQuitMessage, RegisterClassExW, SetWindowDisplayAffinity, TranslateMessage, WDA_EXCLUDEFROMCAPTURE, WM_CLOSE,
    WM_DESTROY, WM_PAINT, WNDCLASSEXW, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP, WS_VISIBLE,
};
use windows::core::{HSTRING, PCWSTR, w};

// -- Crate Imports --
use super::monitor::ScreenRectangle;

/// Bright magenta, as a `COLORREF` (blue, green, red).
const MAGENTA: COLORREF = COLORREF(0x00FF_00FF);

/// A shown swatch; dropping it closes the window and ends its thread.
pub struct Swatch {
    /// The window's handle bits, so the value is `Send`.
    window: isize,
    thread: Option<JoinHandle<()>>,
}

/// Show a swatch labelled `label` at `place` (physical pixels), left out of
/// screen captures when `excluded` and Windows takes that. None when the
/// window could not be made.
pub fn show_swatch(label: &str, place: ScreenRectangle, excluded: bool) -> Option<Swatch> {
    let label = HSTRING::from(label);
    let (sender, receiver) = channel::<isize>();
    let thread = thread::Builder::new()
        .name("swatch".to_owned())
        .spawn(move || {
            let window = make_window(&label, place, excluded);
            let _ = sender.send(window.map_or(0, |window| window.0 as isize));
            if window.is_some() {
                pump();
            }
        })
        .ok()?;
    match receiver.recv() {
        Ok(window) if window != 0 => Some(Swatch { window, thread: Some(thread) }),
        _ => {
            let _ = thread.join();
            None
        }
    }
}

impl Drop for Swatch {
    fn drop(&mut self) {
        // SAFETY: posts to a window of this process; a window already gone
        // refuses it harmlessly.
        let _ = unsafe { PostMessageW(Some(HWND(self.window as *mut core::ffi::c_void)), WM_CLOSE, WPARAM(0), LPARAM(0)) };
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

/// Register the class, create the visible window and set its affinity.
fn make_window(label: &HSTRING, place: ScreenRectangle, excluded: bool) -> Option<HWND> {
    let class_name = w!("HexwayTestSwatch");
    // SAFETY: the module handle of this process, and a solid brush the
    // class keeps for good.
    let (instance, brush) = unsafe { (GetModuleHandleW(None).ok()?, CreateSolidBrush(MAGENTA)) };
    let class = WNDCLASSEXW {
        cbSize: size_of::<WNDCLASSEXW>() as u32,
        lpfnWndProc: Some(swatch_procedure),
        hInstance: instance.into(),
        hbrBackground: brush,
        lpszClassName: class_name,
        ..Default::default()
    };
    // SAFETY: a fully set class; a second swatch finds it registered, which
    // the creation below does not mind.
    let _ = unsafe { RegisterClassExW(&class) };
    // SAFETY: a valid class, title and bounds; the window belongs to this
    // thread, which pumps it.
    let window = unsafe {
        CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            class_name,
            PCWSTR(label.as_ptr()),
            WS_POPUP | WS_VISIBLE,
            place.left,
            place.top,
            place.right - place.left,
            place.bottom - place.top,
            None,
            None,
            Some(instance.into()),
            None,
        )
    }
    .ok()?;
    if excluded {
        // SAFETY: a window this thread just created; the affinity is a flag.
        let _ = unsafe { SetWindowDisplayAffinity(window, WDA_EXCLUDEFROMCAPTURE) };
    }
    Some(window)
}

/// Dispatch this thread's messages until the window's destruction quits.
fn pump() {
    let mut message = MSG::default();
    // SAFETY: the standard loop over this thread's own queue.
    while unsafe { GetMessageW(&mut message, None, 0, 0) }.0 > 0 {
        // SAFETY: a message just read from this thread's queue.
        unsafe {
            let _ = TranslateMessage(&message);
            DispatchMessageW(&message);
        }
    }
}

/// Draw the label over the class's magenta; quit the loop on destruction.
extern "system" fn swatch_procedure(window: HWND, message: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match message {
        WM_PAINT => {
            let mut paint = PAINTSTRUCT::default();
            let mut text = [0u16; 128];
            let mut bounds = RECT::default();
            // SAFETY: the paint cycle of this window on its own thread, with
            // locals that outlive each call.
            unsafe {
                let context = BeginPaint(window, &mut paint);
                let length = GetWindowTextW(window, &mut text).max(0) as usize;
                let _ = GetClientRect(window, &mut bounds);
                SetBkMode(context, TRANSPARENT);
                DrawTextW(context, &mut text[..length], &mut bounds, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
                let _ = EndPaint(window, &paint);
            }
            LRESULT(0)
        }
        WM_DESTROY => {
            // SAFETY: ends the loop of the thread that runs this procedure.
            unsafe { PostQuitMessage(0) };
            LRESULT(0)
        }
        // SAFETY: the default handling of a message this window received.
        _ => unsafe { DefWindowProcW(window, message, wparam, lparam) },
    }
}
