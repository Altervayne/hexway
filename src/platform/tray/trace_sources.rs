//! What the badge trace reads about who sent a call and how it arrived: the
//! image file name of a process (never its path), and whether the message the
//! tray thread is handling was sent or posted. Asked only from inside a
//! trace line, so nothing here runs while the trace is off.

// -- Windows Imports --
use windows::Win32::UI::WindowsAndMessaging::InSendMessageEx;

// -- Crate Imports --
use super::trace_lines::{delivery_word, image_file_name};
use crate::platform::foreign::{process_facts, window_process};

/// How the message this thread is handling reached it; read before the
/// handler does anything that could dispatch another message.
pub(super) fn delivery_of_current_call() -> &'static str {
    // SAFETY: reads the state of the message this thread is handling; no
    // pointer is passed.
    delivery_word(unsafe { InSendMessageEx(None) })
}

/// The image file name of process `id`, when it can be read.
pub(super) fn image_of_process(id: u32) -> Option<String> {
    image_file_name(&process_facts(id).image_path).map(str::to_owned)
}

/// The image file name of the process of each of `windows`, in order, each
/// process read once.
pub(super) fn images_of_windows(windows: &[isize]) -> Vec<Option<String>> {
    let mut read: Vec<(u32, Option<String>)> = Vec::new();
    windows
        .iter()
        .map(|window| {
            let id = window_process(*window)?;
            if let Some((_, image)) = read.iter().find(|(known, _)| *known == id) {
                return image.clone();
            }
            let image = image_of_process(id);
            read.push((id, image.clone()));
            image
        })
        .collect()
}
