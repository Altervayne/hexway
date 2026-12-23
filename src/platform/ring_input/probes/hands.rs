//! The person's hands: injected keys, buttons and moves, unmarked, so the
//! hooks take them for a person's.

// -- Windows Imports --
use windows::Win32::Foundation::{HWND, POINT, RECT};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, INPUT, INPUT_0, INPUT_KEYBOARD, INPUT_MOUSE, KEYBDINPUT, KEYEVENTF_KEYUP, MOUSE_EVENT_FLAGS,
    MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP, MOUSEEVENTF_MOVE, MOUSEEVENTF_XDOWN, MOUSEEVENTF_XUP, MOUSEINPUT,
    SendInput, VIRTUAL_KEY,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GA_ROOT, GetAncestor, GetCursorPos, GetForegroundWindow, GetWindowRect, HWND_NOTOPMOST, HWND_TOPMOST, SWP_NOACTIVATE,
    SWP_NOMOVE, SWP_NOSIZE, SetWindowPos, WindowFromPoint,
};

// -- Crate Imports --
use super::pause;
use crate::platform::input::PhysicalPoint;
use crate::platform::{accepts_messages, foreign_window, process_facts, set_cursor_position};

pub(super) const CONTROL: u16 = 0xA2;
pub(super) const ALT: u16 = 0xA4;
pub(super) const WINDOWS: u16 = 0x5B;
pub(super) const F9: u16 = 0x78;
pub(super) const ENTER: u16 = 0x0D;
pub(super) const THREE: u16 = 0x33;
pub(super) const LETTER: u16 = 0x48;
pub(super) const BACK: u32 = 1;
pub(super) const FORWARD: u32 = 2;

fn send(input: INPUT) {
    // SAFETY: one whole event; the call copies it.
    let sent = unsafe { SendInput(&[input], size_of::<INPUT>() as i32) };
    assert_eq!(sent, 1, "Windows refused injected input: no interactive desktop, or a window with more rights in front");
}

fn key(key: u16, down: bool) {
    let flags = if down { Default::default() } else { KEYEVENTF_KEYUP };
    let ki = KEYBDINPUT { wVk: VIRTUAL_KEY(key), dwFlags: flags, ..Default::default() };
    send(INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki } });
}

fn mouse(flags: MOUSE_EVENT_FLAGS, data: u32, dx: i32) {
    let mi = MOUSEINPUT { dx, mouseData: data, dwFlags: flags, ..Default::default() };
    send(INPUT { r#type: INPUT_MOUSE, Anonymous: INPUT_0 { mi } });
}

pub(super) fn press(keys: &[u16]) {
    keys.iter().for_each(|down| key(*down, true));
}

/// Release `keys`, the last pressed first.
pub(super) fn release(keys: &[u16]) {
    keys.iter().rev().for_each(|up| key(*up, false));
}

/// Press `keys` together for `milliseconds`.
pub(super) fn hold(keys: &[u16], milliseconds: u64) {
    press(keys);
    pause(milliseconds);
    release(keys);
}

pub(super) fn side_button(button: u32, down: bool) {
    mouse(if down { MOUSEEVENTF_XDOWN } else { MOUSEEVENTF_XUP }, button, 0);
}

pub(super) fn click() {
    mouse(MOUSEEVENTF_LEFTDOWN, 0, 0);
    pause(40);
    mouse(MOUSEEVENTF_LEFTUP, 0, 0);
}

/// Move the pointer sideways by `dx` as a mouse does.
pub(super) fn nudge(dx: i32) {
    mouse(MOUSEEVENTF_MOVE, 0, dx);
}

pub(super) fn move_to(x: i32, y: i32) {
    set_cursor_position(PhysicalPoint { x, y });
}

pub(super) fn in_front() -> isize {
    // SAFETY: reads which window is in front.
    unsafe { GetForegroundWindow() }.0 as isize
}

/// Raise `window` over every ordinary one without giving it the focus.
fn raise(window: isize) {
    for band in [HWND_TOPMOST, HWND_NOTOPMOST] {
        // SAFETY: changes the order of a window of the probe's own, and
        // nothing else of it.
        let _ = unsafe {
            SetWindowPos(HWND(window as *mut core::ffi::c_void), Some(band), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE)
        };
    }
}

/// What a window is, to say what stands in the way: its class, title and
/// program, and whether it has more rights than this process, which keeps
/// keys from every hook of this one.
pub(super) fn describe(window: isize) -> String {
    let Some(known) = foreign_window(window) else {
        return format!("no window to name ({window})");
    };
    let path = process_facts(known.process_id()).image_path;
    let program = path.rsplit('\\').next().unwrap_or(&path);
    let rights = if accepts_messages(known) { "" } else { ", with more rights" };
    format!("{} \"{}\" of {program}{rights} ({window})", known.class_name(), known.title())
}

fn under_the_pointer() -> isize {
    let mut point = POINT::default();
    // SAFETY: reads the pointer into a local, then the window there.
    unsafe {
        let _ = GetCursorPos(&mut point);
        GetAncestor(WindowFromPoint(point), GA_ROOT).0 as isize
    }
}

/// Bring `window` to the front as a person does, by clicking it.
pub(super) fn click_into(window: isize) {
    raise(window);
    for _ in 0..10 {
        let mut place = RECT::default();
        // SAFETY: reads a window's bounds into a local.
        let _ = unsafe { GetWindowRect(HWND(window as *mut core::ffi::c_void), &mut place) };
        move_to((place.left + place.right) / 2, (place.top + place.bottom) / 2);
        pause(50);
        click();
        pause(250);
        if in_front() == window {
            return;
        }
    }
    panic!(
        "a click did not bring the probe's window {window} to the front: under the pointer is {}, in front is {}",
        describe(under_the_pointer()),
        describe(in_front()),
    );
}

/// Release whatever of the probe's own keys Windows still reports down.
pub(super) fn let_go_of_everything() {
    for held in [CONTROL, ALT, WINDOWS, F9, ENTER, THREE, LETTER] {
        // SAFETY: reads the system's key state; no pointers.
        if unsafe { GetAsyncKeyState(i32::from(held)) } < 0 {
            key(held, false);
        }
    }
}
