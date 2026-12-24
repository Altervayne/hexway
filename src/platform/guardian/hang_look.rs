//! A guardian's look at the two threads of the Hexway it watches, which
//! never wakes them: the UI thread through Hexway's host, the tray thread
//! through Hexway's `Shell_TrayWnd`, each window found by its class and its
//! process, never by a message. Windows reads a thread hung only when it has
//! taken no message for a while and is not waiting for one, so a thread
//! idle in its message wait never reads hung. It also reads the mark the
//! host carries while Hexway starts, takes the taskbar or gives it back.

// -- Std Imports --
use std::time::Duration;

// -- Windows Imports --
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::{FindWindowExW, GetWindowThreadProcessId, IsHungAppWindow};
use windows::core::{PCWSTR, w};

// -- Crate Imports --
use super::shell_work_mark::shell_work_age;
use crate::platform::program_identity::HEXWAY;
use crate::platform::single_instance::hosts_of;

/// Whether each thread of a Hexway reads hung, `None` when its window was
/// not found: no tray window before a take has the tray, for one.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct HexwayThreads {
    pub ui: Option<bool>,
    pub tray: Option<bool>,
    /// How long ago the work its host is marked with began, `None` with no
    /// mark.
    pub work_age: Option<Duration>,
}

/// Look at the threads of the Hexway process `process_id`. Only reads.
pub fn look_at_threads(process_id: u32) -> HexwayThreads {
    let host = hosts_of(&HEXWAY).into_iter().find(|(_, owner)| *owner == process_id).map(|(host, _)| host);
    threads_of(host, process_id)
}

/// The threads and the mark of the Hexway process `process_id`, whose host is
/// `host`.
fn threads_of(host: Option<HWND>, process_id: u32) -> HexwayThreads {
    HexwayThreads {
        ui: host.map(reads_hung),
        tray: tray_window_of(process_id).map(reads_hung),
        work_age: host.and_then(shell_work_age),
    }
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
    use super::{HexwayThreads, look_at_threads, reads_hung, threads_of};
    use crate::platform::guardian::shell_work_mark::put_mark;
    use crate::platform::milliseconds_since_boot;
    use crate::platform::window_roles::create_host_window;
    use std::time::Duration;

    #[test]
    fn a_look_brings_the_age_of_the_mark_the_host_carries() {
        let host = create_host_window().expect("a Hexway host");
        let window = host.handle().hwnd();
        let own = std::process::id();
        assert_eq!(threads_of(Some(window), own).work_age, None, "no mark");
        put_mark(window, milliseconds_since_boot().saturating_sub(7_000).max(1));
        let age = threads_of(Some(window), own).work_age.expect("marked");
        // A PC on for under 7 s cannot run this suite.
        assert!(age >= Duration::from_secs(7) && age < Duration::from_secs(60), "{age:?}");
        assert_eq!(threads_of(None, own).work_age, None, "no host found");
    }

    #[test]
    fn a_host_whose_thread_takes_its_messages_never_reads_hung_and_a_missing_window_reads_unknown() {
        let host = create_host_window().expect("a Hexway host");
        assert!(!reads_hung(host.handle().hwnd()), "this thread is not hung");
        assert!(look_at_threads(std::process::id()).ui.is_some(), "the host is found by its process");
        assert_eq!(look_at_threads(u32::MAX - 7), HexwayThreads::default(), "no such process");
    }
}
