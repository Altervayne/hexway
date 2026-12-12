//! A guardian's look at the two threads of the Hexway it watches, which
//! never wakes them: the UI thread through Hexway's host, the tray thread
//! through Hexway's `Shell_TrayWnd`, each window found by its class and its
//! process, never by a message. Windows reads a thread hung only when it has
//! taken no message for a while and is not waiting for one, so a thread
//! idle in its message wait never reads hung.

// -- Windows Imports --
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::{FindWindowExW, GetWindowThreadProcessId, IsHungAppWindow};
use windows::core::{PCWSTR, w};

// -- Crate Imports --
use crate::platform::program_identity::HEXWAY;
use crate::platform::single_instance::hosts_of;

/// Whether each thread of a Hexway reads hung, `None` when its window was
/// not found: no tray window before a take has the tray, for one.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct HexwayThreads {
    pub ui: Option<bool>,
    pub tray: Option<bool>,
}

/// Look at the threads of the Hexway process `process_id`. Only reads.
pub fn look_at_threads(process_id: u32) -> HexwayThreads {
    let host = hosts_of(&HEXWAY).into_iter().find(|(_, owner)| *owner == process_id).map(|(host, _)| host);
    HexwayThreads { ui: host.map(reads_hung), tray: tray_window_of(process_id).map(reads_hung) }
}

/// Whether the thread of `window` reads hung now.
fn reads_hung(window: HWND) -> bool {
    // SAFETY: reads what Windows keeps of the window's thread; never sends
    // to it, and a window gone meanwhile reads as not hung.
    unsafe { IsHungAppWindow(window) }.as_bool()
}

/// The first `Shell_TrayWnd` the process `process_id` owns.
fn tray_window_of(process_id: u32) -> Option<HWND> {
    let mut after: Option<HWND> = None;
    loop {
        // SAFETY: a static class name; top-level windows only, in z-order.
        let found = unsafe { FindWindowExW(None, after, w!("Shell_TrayWnd"), PCWSTR::null()) }.ok()?;
        after = Some(found);
        let mut owner = 0;
        // SAFETY: a window the system just named, and an out process id.
        unsafe { GetWindowThreadProcessId(found, Some(&mut owner)) };
        if owner == process_id {
            return Some(found);
        }
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{HexwayThreads, look_at_threads, reads_hung};
    use crate::platform::window_roles::create_host_window;

    #[test]
    fn a_host_whose_thread_takes_its_messages_never_reads_hung_and_a_missing_window_reads_unknown() {
        let host = create_host_window().expect("a Hexway host");
        assert!(!reads_hung(host.handle().hwnd()), "this thread is not hung");
        assert!(look_at_threads(std::process::id()).ui.is_some(), "the host is found by its process");
        assert_eq!(look_at_threads(u32::MAX - 7), HexwayThreads::default(), "no such process");
    }
}
