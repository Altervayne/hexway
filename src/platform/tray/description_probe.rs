//! A trace-only look at the overlay description's `lParam`, on only while
//! the shell trace is: inside the call, while shell32 still holds what it
//! names, it is read as a global atom, as a shared section through
//! Hexway's own process, and as one through the process of the app's
//! window, and every result is printed with whether the call was sent from
//! another thread. A section is read no further than its mapped region.
//! Nothing read is kept, forwarded or shown.

// -- Windows Imports --
use windows::Win32::Foundation::HANDLE;
use windows::Win32::System::DataExchange::GlobalGetAtomNameW;
use windows::Win32::System::Memory::{MEMORY_BASIC_INFORMATION, VirtualQuery};
use windows::Win32::System::Threading::GetCurrentProcessId;
use windows::Win32::UI::Shell::{SHLockShared, SHUnlockShared};
use windows::Win32::UI::WindowsAndMessaging::InSendMessageEx;

// -- Crate Imports --
use super::shell_trace::{shell_trace_enabled, trace_line};
use super::tray_facts::handle_bits;
use crate::platform::foreign::window_process;

/// The most characters of what was read that a line shows, and the most
/// looked through for the end of a string.
const SHOWN_CHARACTERS: usize = 64;
const SCANNED_CHARACTERS: usize = 4096;

/// Look at the description call that came with `wparam` and `lparam`.
pub(super) fn probe_description(wparam: usize, lparam: isize) {
    if !shell_trace_enabled() {
        return;
    }
    // SAFETY: a query of the message this thread is handling.
    let sent = unsafe { InSendMessageEx(None) };
    let mut atom = [0u16; 256];
    // SAFETY: a writable buffer whose length the call is given.
    let length = unsafe { GlobalGetAtomNameW(lparam as u16, &mut atom) } as usize;
    let atom_text = (length > 0).then(|| shown(&atom[..length.min(atom.len())]));
    trace_line(|| format!("hexway: trace: description lparam 0x{lparam:X} sent 0x{sent:X} atom {}", reading(length, atom_text.as_deref())));
    // SAFETY: a parameterless query.
    let own = unsafe { GetCurrentProcessId() };
    let app = window_process(handle_bits(wparam as u32));
    for (label, process) in [("own", Some(own)), ("app", app)] {
        let line = match process {
            Some(process) => section_reading(lparam, process),
            None => "no process".to_owned(),
        };
        trace_line(|| format!("hexway: trace: description section {label} {line}"));
    }
}

/// The section `lparam` names in `process`, mapped, read up to its first
/// NUL within the mapped region, and unmapped.
fn section_reading(lparam: isize, process: u32) -> String {
    // SAFETY: maps the section the handle names in `process`, or fails with
    // null; the view is unmapped below.
    let view = unsafe { SHLockShared(HANDLE(lparam as *mut core::ffi::c_void), process) };
    if view.is_null() {
        return "not mapped".to_owned();
    }
    let mut region = MEMORY_BASIC_INFORMATION::default();
    // SAFETY: describes the region holding the view into a struct of its size.
    let described = unsafe { VirtualQuery(Some(view), &mut region, size_of::<MEMORY_BASIC_INFORMATION>()) };
    let available = if described == 0 { 0 } else { (region.BaseAddress as usize + region.RegionSize).saturating_sub(view as usize) };
    let characters = (available / 2).min(SCANNED_CHARACTERS);
    // SAFETY: `characters` UTF-16 units lie inside the mapped region.
    let units = unsafe { std::slice::from_raw_parts(view as *const u16, characters) };
    let length = units.iter().position(|unit| *unit == 0).unwrap_or(characters);
    let text = shown(&units[..length]);
    // SAFETY: the view mapped above, unmapped once.
    let _ = unsafe { SHUnlockShared(view) };
    format!("mapped {available} bytes {}", reading(length, Some(&text)))
}

/// The first `SHOWN_CHARACTERS` of `units`, with control characters escaped.
fn shown(units: &[u16]) -> String {
    let text = String::from_utf16_lossy(&units[..units.len().min(SHOWN_CHARACTERS)]);
    format!("{text:?}")
}

fn reading(length: usize, text: Option<&str>) -> String {
    match text {
        Some(text) => format!("length {length} text {text}"),
        None => "length 0".to_owned(),
    }
}
