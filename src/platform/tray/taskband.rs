//! The taskbar list's calls on the tray thread. Hexway's tray window names
//! itself in its own `TaskbandHWND` property, so shell32 sends it every
//! app's `ITaskbarList3` call as a plain message with the app's window in
//! `wParam`. The overlay icon and the two progress calls go into the badge
//! book and on to Explorer; the overlay's description is never kept. All of
//! it is done inside the call, since shell32 frees what it sent when the
//! call returns, and answered 0. Nothing here waits on another process or
//! can panic: an overlay icon is checked for its size, then copied at once,
//! and one that cannot be read or is larger than 256 pixels a side is taken
//! as a clear. Every call for a window of another process goes on to
//! Explorer; only the book asks that it be a top-level window the window
//! list tracks. The windows that add thumbnail buttons are only
//! noted, so they can be asked to add them again once the role goes back.

// -- Std Imports --
use std::sync::Arc;

// -- Windows Imports --
use windows::Win32::Foundation::{LPARAM, LRESULT, WPARAM};
use windows::Win32::Graphics::Gdi::{BITMAP, DeleteObject, GetObjectW, HBITMAP, HGDIOBJ};
use windows::Win32::UI::WindowsAndMessaging::{GetIconInfo, HICON, ICONINFO};
use windows::core::{PCWSTR, w};

// -- Crate Imports --
use super::badge_events::pace_badges;
use super::description_probe::probe_description;
use super::forwarder::{ForwardLane, Outgoing};
use super::shell_trace::trace_tray_message;
use super::taskband_forward::TaskbandOutgoing;
use super::trace_lines::TraceWindow;
use super::tray_facts::{SystemFacts, TrayIconCopy, handle_bits};
use super::tray_thread::with_thread;
use crate::platform::foreign::{is_hexway_window, is_tracked_top_level, window_process};
use crate::tray::{BadgeMessage, OVERLAY_DESCRIPTION_MESSAGE, PaceStep, Refusal, TrayFacts, decode_badge_message};

/// The property shell32's taskbar list reads on the first `Shell_TrayWnd` to
/// find the window its overlay, progress and thumbnail calls are sent to.
pub(super) const TASKBAND_PROPERTY: PCWSTR = w!("TaskbandHWND");
/// The largest overlay icon taken, in pixels a side.
const LARGEST_OVERLAY: i32 = 256;

/// An overlay, overlay description or progress call arrived: take it.
pub(super) fn receive_taskband(message: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    trace_tray_message(TraceWindow::Tray, message, wparam, lparam);
    if message == OVERLAY_DESCRIPTION_MESSAGE {
        probe_description(wparam.0, lparam.0);
        return LRESULT(0);
    }
    let Some(decoded) = decode_badge_message(message, wparam.0, lparam.0) else {
        return LRESULT(0);
    };
    let taken = with_thread(|state| {
        let call = match decoded {
            Ok(call) if is_other_process_window(call.window()) => call,
            Ok(_) => {
                state.badges.book.note_refusal(Refusal::BadgeWindow);
                return None;
            }
            Err(refusal) => {
                state.badges.book.note_refusal(refusal);
                return None;
            }
        };
        let mut icon = None;
        let mut copy = |value: u32| {
            icon = checked_copy(value).map(Arc::new);
            icon.clone()
        };
        if is_tracked_top_level(call.window()) {
            let facts = SystemFacts::default();
            let owner_of = |window: isize| facts.owner_of(window as u32);
            let _ = state.badges.book.receive(call, &owner_of, &mut copy);
        } else {
            // Explorer still hears it: only the book needs a window it tracks.
            state.badges.book.note_refusal(Refusal::BadgeWindow);
            if let BadgeMessage::Overlay { icon: value @ 1.., .. } = call {
                copy(value);
            }
        }
        let now = state.now();
        let step = state.badges.book.take_change().map(|change| state.badges.pacer.note(change, now));
        Some((call.window(), icon, step, Arc::clone(&state.lane)))
    });
    if let Some((window, icon, step, lane)) = taken.flatten() {
        forward(&lane, TaskbandOutgoing { message, window, lparam: lparam.0, icon });
        pace_badges(step.unwrap_or(PaceStep::Idle));
    }
    LRESULT(0)
}

/// Whether `bits` name a window of a process other than Hexway's.
fn is_other_process_window(bits: isize) -> bool {
    window_process(bits).is_some() && !is_hexway_window(bits)
}

/// A `ThumbBarAddButtons` arrived from `wparam`'s window: remember it.
pub(super) fn note_thumb_bar(wparam: WPARAM) {
    let window = handle_bits(wparam.0 as u32);
    with_thread(|state| state.badges.note_thumb_bar(window));
}

/// Queue `call` for Explorer, replacing the one still waiting for its window
/// and message; a lane that takes nothing more leaves it missed.
fn forward(lane: &ForwardLane, call: TaskbandOutgoing) {
    let (key, window) = ((call.window, call.message), call.window);
    let pushed = lane.with_queue(|queue| queue.push_keyed_notice(key, Outgoing::Taskband(call)));
    if !pushed.as_ref().is_some_and(|pushed| pushed.taken) {
        lane.badge_misses.note(window);
    }
    lane.badge_misses.note_lost(pushed.and_then(|pushed| pushed.evicted));
}

/// The tray's own copy of the overlay icon an app sent as `value`, when it
/// reads and is no larger than `LARGEST_OVERLAY` a side.
fn checked_copy(value: u32) -> Option<TrayIconCopy> {
    let mut info = ICONINFO::default();
    // SAFETY: the system checks the handle; the bitmaps it makes for the
    // answer are this process's and deleted below.
    unsafe { GetIconInfo(HICON(handle_bits(value) as *mut core::ffi::c_void), &mut info) }.ok()?;
    let color = bitmap_size(info.hbmColor);
    // A monochrome icon's mask holds its AND and XOR halves one above the other.
    let size = color.or_else(|| bitmap_size(info.hbmMask).map(|(width, height)| (width, height / 2)));
    for bitmap in [info.hbmColor, info.hbmMask] {
        if !bitmap.is_invalid() {
            // SAFETY: a bitmap `GetIconInfo` made for this call, deleted once.
            let _ = unsafe { DeleteObject(HGDIOBJ(bitmap.0)) };
        }
    }
    let (width, height) = size?;
    let fits = |side: i32| (1..=LARGEST_OVERLAY).contains(&side);
    if !fits(width) || !fits(height) {
        return None;
    }
    TrayIconCopy::copy_of(value)
}

/// The width and height of `bitmap`, when it is one.
fn bitmap_size(bitmap: HBITMAP) -> Option<(i32, i32)> {
    if bitmap.is_invalid() {
        return None;
    }
    let mut header = BITMAP::default();
    // SAFETY: a `BITMAP` sized for the call, written at most.
    let read = unsafe { GetObjectW(HGDIOBJ(bitmap.0), size_of::<BITMAP>() as i32, Some((&mut header as *mut BITMAP).cast())) };
    (read != 0).then_some((header.bmWidth, header.bmHeight))
}
