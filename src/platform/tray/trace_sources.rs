//! What the badge trace reads about who sent a call and how it arrived: the
//! image file name of a process (never its path) and when it started relative
//! to Hexway's own process, and whether the message the tray thread is
//! handling was sent or posted. Asked only from inside a trace line, so
//! nothing here runs while the trace is off.

// -- Windows Imports --
use windows::Win32::UI::WindowsAndMessaging::InSendMessageEx;

// -- Crate Imports --
use super::start_trace::{offset_ms, own_start};
use super::trace_lines::{AskedProcess, delivery_word, image_file_name};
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

/// The process of each of `windows`, in order, each process read once: its
/// image file name and when it started relative to Hexway's process.
pub(super) fn processes_of_windows(windows: &[isize]) -> Vec<AskedProcess> {
    let own = own_start();
    let mut read: Vec<(u32, AskedProcess)> = Vec::new();
    windows
        .iter()
        .map(|window| {
            let Some(id) = window_process(*window) else {
                return AskedProcess::default();
            };
            if let Some((_, process)) = read.iter().find(|(known, _)| *known == id) {
                return process.clone();
            }
            let facts = process_facts(id);
            let process = AskedProcess {
                image: image_file_name(&facts.image_path).map(str::to_owned),
                started_ms: offset_ms(own, facts.start_time),
            };
            read.push((id, process.clone()));
            process
        })
        .collect()
}
