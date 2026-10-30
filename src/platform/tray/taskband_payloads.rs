//! The taskbar list's calls that carry more than a number, or name their
//! window in `lParam`, on the tray thread: the overlay's description and the
//! thumbnail toolbar's buttons and images, each read from its section
//! inside the call; and an app's requests to leave its window off the
//! taskbar or to treat it as fullscreen, from the shell hook's copies and
//! `MarkFullscreenWindow`. Each goes to the badge desk and out with the
//! badge book, for windows of other processes only. None is forwarded to
//! Explorer: its taskbar hears them again when those windows are asked at
//! give-back. Every call is answered 0, and a value that reads as nothing
//! is refused and counted.

// -- Std Imports --
use std::sync::Arc;

// -- Windows Imports --
use windows::Win32::Foundation::{LPARAM, LRESULT, WPARAM};

// -- Crate Imports --
use super::badge_events::{badge_owner, pace_badges};
use super::shared_section::{read_section, read_section_checked};
use super::shell_trace::{trace_badge, trace_tray_message};
use super::taskband::{checked_copy, is_other_process_window};
use super::trace_lines::{DescriptionFailure, TraceWindow, description_refused_line};
use super::trace_sources::delivery_of_current_call;
use super::tray_facts::handle_bits;
use super::tray_thread::{TrayThread, with_thread};
use crate::tray::{
    BadgeChange, ImageStrip, MarkRequest, PaceStep, Refusal, THUMB_BAR_ADD_MESSAGE, THUMB_BAR_UPDATE_MESSAGE, decode_buttons,
    decode_image_list, description_of, section_data,
};

/// A thumbnail toolbar call's contents.
enum ThumbPayload {
    Buttons(Vec<crate::tray::ButtonCall>),
    Images(ImageStrip),
}

/// The description of an overlay arrived: take it. `lParam` 0 clears it.
pub(super) fn receive_description(wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    trace_tray_message(TraceWindow::Tray, crate::tray::OVERLAY_DESCRIPTION_MESSAGE, wparam, lparam);
    let window = handle_bits(wparam.0 as u32);
    let mut failure = None;
    let text = match lparam.0 {
        0 => Ok(None),
        value => match read_section_checked(value, |region| (region.len(), description_of(region))) {
            Ok((region, Err(Refusal::Section))) => {
                failure = Some(DescriptionFailure::NoEnd(region));
                Err(Refusal::Section)
            }
            Ok((_, text)) => text,
            Err(step) => {
                failure = Some(DescriptionFailure::Section(step));
                Err(Refusal::Section)
            }
        },
    };
    if let Some(failure) = failure {
        let message = crate::tray::OVERLAY_DESCRIPTION_MESSAGE;
        trace_badge(|| description_refused_line(message, window, lparam.0, delivery_of_current_call(), failure));
    }
    take(|state| {
        match text {
            Ok(text) => {
                let _ = state.badges.book.describe(window, text, &badge_owner);
            }
            Err(refusal) => state.badges.book.note_refusal(refusal),
        }
        state.badges.book.take_change()
    });
    LRESULT(0)
}

/// A thumbnail toolbar's buttons or images arrived: take them.
pub(super) fn receive_thumb_bar(message: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    trace_tray_message(TraceWindow::Tray, message, wparam, lparam);
    let window = handle_bits(wparam.0 as u32);
    let payload = read_section(lparam.0, |region| {
        let data = section_data(region)?;
        match message {
            THUMB_BAR_ADD_MESSAGE | THUMB_BAR_UPDATE_MESSAGE => decode_buttons(data).map(ThumbPayload::Buttons),
            _ => decode_image_list(data).map(ThumbPayload::Images),
        }
    })
    .unwrap_or(Err(Refusal::Section));
    take(|state| {
        let taken = payload.and_then(|payload| {
            if !is_other_process_window(window) {
                return Err(Refusal::BadgeWindow);
            }
            let mut copy = |value: u32| checked_copy(value).map(Arc::new);
            let thumbs = &mut state.badges.thumbs;
            match payload {
                ThumbPayload::Buttons(calls) if message == THUMB_BAR_ADD_MESSAGE => thumbs.add(window, &calls, &badge_owner, &mut copy),
                ThumbPayload::Buttons(calls) => thumbs.update(window, &calls, &badge_owner, &mut copy),
                ThumbPayload::Images(strip) => thumbs.set_images(window, strip, &badge_owner),
            }
        });
        match taken {
            // Only a window of another process whose buttons were taken is
            // asked again at give-back.
            Ok(()) if message == THUMB_BAR_ADD_MESSAGE => state.badges.note_thumb_bar(window),
            Ok(()) => {}
            Err(refusal) => state.badges.book.note_refusal(refusal),
        }
        let first = message == THUMB_BAR_ADD_MESSAGE;
        state.badges.thumbs.take_changed().then_some(BadgeChange { born: first, overlay: !first })
    });
    LRESULT(0)
}

/// An app asked the taskbar to leave its window off, add it back, or treat
/// it as fullscreen: note it.
pub(super) fn receive_window_request(request: Option<(isize, MarkRequest)>) -> LRESULT {
    let Some((window, request)) = request else {
        return LRESULT(0);
    };
    take(|state| {
        let noted = if is_other_process_window(window) {
            state.badges.marks.note(window, request, &badge_owner)
        } else {
            Err(Refusal::BadgeWindow)
        };
        if let Err(refusal) = noted {
            state.badges.book.note_refusal(refusal);
        }
        state.badges.marks.take_changed().then_some(BadgeChange { born: true, overlay: false })
    });
    LRESULT(0)
}

/// Run `work` on the tray thread's state, and pace the book out when it
/// says what changed.
fn take(work: impl FnOnce(&mut TrayThread) -> Option<BadgeChange>) {
    let step = with_thread(|state| {
        let change = work(state)?;
        let now = state.now();
        Some(state.badges.pacer.note(change, now))
    });
    pace_badges(step.flatten().unwrap_or(PaceStep::Idle));
}
