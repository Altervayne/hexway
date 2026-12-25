//! Programs that copy and paste on the tests' own clipboard: one that answers
//! for what it promised, and one that hangs.

// -- Std Imports --
use std::cell::Cell;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

// -- Windows Imports --
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, EnumClipboardFormats, GetClipboardData, OpenClipboard, RegisterClipboardFormatW, SetClipboardData,
};
use windows::Win32::System::Ole::{CF_DIB, CF_HDROP, CF_UNICODETEXT};
use windows::Win32::UI::WindowsAndMessaging::{
    DefWindowProcW, DispatchMessageW, GWLP_WNDPROC, IsHungAppWindow, MSG, PM_REMOVE, PeekMessageW, SetWindowLongPtrW,
    WM_RENDERALLFORMATS, WM_RENDERFORMAT,
};
use windows::core::PCWSTR;

// -- Crate Imports --
use super::owner::{Owner, clipboard_owner};
use super::private_station::{assert_private, enter_thread};
use super::source::{registered, with_block};
use super::watch_thread::MessageWindow;
use crate::platform::clipboard::put_bytes;

/// Longer than anything here takes on a busy PC.
pub(super) const PATIENCE: Duration = Duration::from_secs(60);
const TEXT: u32 = CF_UNICODETEXT.0 as u32;
const DIB: u32 = CF_DIB.0 as u32;
const FILES: u32 = CF_HDROP.0 as u32;

/// What a program does with what it promised as its window closes.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(super) enum Closing {
    #[default]
    RendersAll,
    /// Windows takes the others off the clipboard.
    RendersOne,
    EmptiesFirst,
}

thread_local! {
    /// What this thread's program promised last.
    static PROMISED: Cell<(Vec<u32>, Closing)> = const { Cell::new((Vec::new(), Closing::RendersAll)) };
}

/// Replace what the clipboard holds with what `fill` puts there.
pub(super) fn copy(owner: HWND, fill: impl FnOnce()) {
    open(owner);
    // SAFETY: the clipboard is open on this thread and closed here.
    unsafe {
        EmptyClipboard().expect("the clipboard empties");
        fill();
        CloseClipboard().expect("the clipboard closes");
    }
}

fn open(window: HWND) {
    assert_private();
    let deadline = Instant::now() + PATIENCE;
    // SAFETY: opened for a window of this thread, which closes it.
    while unsafe { OpenClipboard(Some(window)) }.is_err() {
        assert!(Instant::now() < deadline, "the clipboard stays held");
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// What the clipboard holds as the format named `name`, or as text.
pub(super) fn held(window: HWND, name: Option<PCWSTR>) -> Option<Vec<u8>> {
    let number = name.map_or(Ok(TEXT), registered).expect("the name is registered");
    open(window);
    let bytes = with_block(number, <[u8]>::to_vec);
    // SAFETY: closes the clipboard this thread opened.
    unsafe { CloseClipboard().expect("the clipboard closes") };
    bytes
}

/// Read every format the clipboard offers, those Windows makes of the others
/// included, as a clipboard manager does. Returns how many there were.
pub(super) fn read_all(window: HWND) -> usize {
    open(window);
    let (mut format, mut read) = (0, 0);
    // SAFETY: the clipboard is open on this thread and closed here; the handles
    // are only asked for.
    unsafe {
        loop {
            format = EnumClipboardFormats(format);
            if format == 0 {
                break;
            }
            read += usize::from(GetClipboardData(format).is_ok());
        }
        CloseClipboard().expect("the clipboard closes");
    }
    read
}

pub(super) fn text(words: &str) -> Vec<u8> {
    words.encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect()
}

pub(super) fn put_text(words: &str) {
    put_bytes(TEXT, &text(words)).expect("the text is put");
}

/// Promise `format` on the clipboard this thread has open.
fn promise(format: u32) {
    // SAFETY: hands over no memory; the owner window renders it later.
    let _ = unsafe { SetClipboardData(format, None) };
}

/// The window procedure of a program that renders what it promised.
unsafe extern "system" fn renders(window: HWND, message: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match message {
        // The asker has the clipboard open.
        WM_RENDERFORMAT => {
            let _ = put_bytes(wparam.0 as u32, &text("late"));
        }
        WM_RENDERALLFORMATS => {
            open(window);
            let (promised, closing) = PROMISED.take();
            if closing == Closing::EmptiesFirst {
                // SAFETY: opened just above.
                let _ = unsafe { EmptyClipboard() };
            }
            let rendered = if closing == Closing::RendersOne { 1 } else { promised.len() };
            for format in &promised[..rendered] {
                let _ = put_bytes(*format, &text("late"));
            }
            // SAFETY: opened just above.
            let _ = unsafe { CloseClipboard() };
        }
        // SAFETY: a message this procedure was handed, as it was.
        _ => return unsafe { DefWindowProcW(window, message, wparam, lparam) },
    }
    LRESULT(0)
}

/// A program that promises a text and an image.
pub(super) fn late_program() -> MessageWindow {
    program_promising(vec![TEXT, DIB], Closing::RendersAll)
}

/// A program that promises files and formats of its own, `count` in all.
pub(super) fn program_with_formats(count: u32, closing: Closing) -> MessageWindow {
    let own = (1..count).map(|number| {
        let name: Vec<u16> = format!("Hexway Test Format {number}\0").encode_utf16().collect();
        // SAFETY: a null-terminated name that outlives the call.
        unsafe { RegisterClipboardFormatW(PCWSTR(name.as_ptr())) }
    });
    program_promising([FILES].into_iter().chain(own).collect(), closing)
}

fn program_promising(formats: Vec<u32>, closing: Closing) -> MessageWindow {
    let window = MessageWindow::create().expect("a window");
    // SAFETY: a window of this thread and a procedure that lives forever.
    unsafe { SetWindowLongPtrW(window.0, GWLP_WNDPROC, renders as *const () as isize) };
    copy(window.0, || formats.iter().copied().for_each(promise));
    PROMISED.set((formats, closing));
    window
}

/// A program that copies and closes `times` times on a thread of its own: it
/// says who owns the clipboard, then closes that window once told to.
pub(super) fn closing_program(times: usize) -> (JoinHandle<()>, Receiver<Owner>, Sender<()>) {
    let (copied_sender, copied) = channel();
    let (close, told) = channel();
    let closing = std::thread::spawn(move || {
        enter_thread();
        for _ in 0..times {
            let window = late_program();
            copied_sender.send(clipboard_owner().expect("it owns its copy")).expect("the test listens");
            while told.try_recv().is_err() {
                pump(1);
            }
            drop(window);
        }
    });
    (closing, copied, close)
}

/// Handle this thread's messages for `milliseconds`.
pub(super) fn pump(milliseconds: u64) {
    let until = Instant::now() + Duration::from_millis(milliseconds);
    while Instant::now() < until {
        let mut message = MSG::default();
        // SAFETY: this thread's own messages, pulled into a local.
        while unsafe { PeekMessageW(&mut message, None, 0, 0, PM_REMOVE) }.as_bool() {
            // SAFETY: the message just pulled.
            unsafe { DispatchMessageW(&message) };
        }
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// Another program pastes the text; whether it got it.
pub(super) fn paste() -> bool {
    let pasted = std::thread::spawn(|| {
        enter_thread();
        let window = MessageWindow::create().expect("a window");
        open(window.0);
        // SAFETY: the clipboard is open here; the handle is only looked at.
        unsafe {
            let got = GetClipboardData(TEXT).is_ok();
            let _ = CloseClipboard();
            got
        }
    });
    while !pasted.is_finished() {
        pump(5);
    }
    pasted.join().unwrap()
}

/// A program that promises its text, handles no message before it copies
/// for `idle`, and none after it.
pub(super) fn hung_program(idle: Duration) -> (JoinHandle<()>, Receiver<bool>, Sender<()>) {
    let (copied_sender, copied) = channel();
    let (release, released) = channel::<()>();
    let hung = std::thread::spawn(move || {
        enter_thread();
        let window = MessageWindow::create().expect("a window");
        std::thread::sleep(idle);
        // SAFETY: reads the state of this thread's own window.
        let known = unsafe { IsHungAppWindow(window.0) }.as_bool();
        copy(window.0, || [TEXT, DIB].into_iter().for_each(promise));
        let _ = copied_sender.send(known);
        let _ = released.recv();
    });
    (hung, copied, release)
}
