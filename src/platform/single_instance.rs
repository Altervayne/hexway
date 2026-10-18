//! One Hexway at a time, decided without the clock. A launch creates its
//! host first, then looks for the hosts of other Hexways; a host carries a
//! mark once its Hexway has finished starting. A Hexway that has started
//! always wins: a launch that finds one lets it take the foreground, asks it
//! for the settings, and ends before it docks anything. Of two still
//! starting, the lower process id stays, and the other ends itself, at its
//! launch or, when it looked before the other's host existed, right after it
//! starts. A Hexway only ever ends itself, never another, and nothing here
//! waits on the other process, so a hung Hexway cannot hang a launch.

// -- Std Imports --
use std::sync::OnceLock;

// -- Windows Imports --
use windows::Win32::Foundation::{HANDLE, HWND, LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{
    AllowSetForegroundWindow, ChangeWindowMessageFilterEx, FindWindowExW, GetPropW,
    GetWindowThreadProcessId, MSGFLT_ALLOW, PostMessageW, RegisterWindowMessageW, RemovePropW,
    SetPropW,
};
use windows::core::{PCWSTR, w};

// -- Crate Imports --
use super::window::WindowHandle;
use super::window_class::HEXWAY_WINDOW_CLASS_NAME;

// ######################
// # The posted request #
// ######################

static SHOW_SETTINGS_MESSAGE: OnceLock<u32> = OnceLock::new();

fn show_settings_message() -> u32 {
    // SAFETY: registers (or looks up) a named message; the string is static.
    *SHOW_SETTINGS_MESSAGE
        .get_or_init(|| unsafe { RegisterWindowMessageW(w!("Hexway.ShowSettings")) })
}

/// Whether `message` is another launch asking for the settings. A failed
/// registration (zero) matches nothing.
pub(super) fn is_show_settings(message: u32) -> bool {
    let registered = show_settings_message();
    registered != 0 && message == registered
}

/// Let the request reach `host` even when Hexway runs elevated and the later
/// launch does not.
pub(super) fn allow_show_settings(host: HWND) {
    let message = show_settings_message();
    if message == 0 {
        return;
    }
    // SAFETY: a valid window owned by this thread; no change-filter struct.
    unsafe {
        let _ = ChangeWindowMessageFilterEx(host, message, MSGFLT_ALLOW, None);
    }
}

// ###################
// # Who stays, pure #
// ###################

/// How far another Hexway has come, as its host says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum OtherPhase {
    /// It finished starting: it is the Hexway someone uses.
    Started,
    Starting,
}

/// What this Hexway does about another. There is nothing to do to the other
/// one: each Hexway only ever ends itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Meeting {
    Stay,
    /// End this one: before it docks anything at its launch, or as soon as
    /// it has started.
    EndSelf,
}

/// At its launch, before anything docks: a started Hexway always wins, and
/// of two still starting the lower process id stays.
pub(super) fn meet_at_launch(own_id: u32, other_id: u32, other: OtherPhase) -> Meeting {
    match other {
        OtherPhase::Started => Meeting::EndSelf,
        OtherPhase::Starting if other_id < own_id => Meeting::EndSelf,
        OtherPhase::Starting => Meeting::Stay,
    }
}

/// Right after this one started, for a Hexway it did not see at its launch:
/// the lower process id stays, however far the other has come. The other
/// one, looking now or later, reaches the same answer.
pub(super) fn meet_once_started(own_id: u32, other_id: u32) -> Meeting {
    if other_id < own_id {
        Meeting::EndSelf
    } else {
        Meeting::Stay
    }
}

// ##################
// # The host marks #
// ##################

/// The property a host carries once its Hexway has finished starting.
const STARTED_MARK: PCWSTR = w!("Hexway.Started");

/// The property a host carries while its Hexway is busy with something a
/// quit would end: what it holds, bit by bit, as the layer above names them.
const BUSY_MARK: PCWSTR = w!("Hexway.Busy");

/// The host of every Hexway but this one, with its process id. Only reads.
pub(super) fn other_hosts(own_host: HWND) -> Vec<(HWND, u32)> {
    let own_id = std::process::id();
    let mut hosts = Vec::new();
    let mut after: Option<HWND> = None;
    // SAFETY: a search of top-level windows by class and title; both strings
    // are static. Reads each window's owning process; never sends to it.
    unsafe {
        while let Ok(host) = FindWindowExW(None, after, HEXWAY_WINDOW_CLASS_NAME, w!("Hexway Host"))
        {
            after = Some(host);
            let mut process_id = 0;
            GetWindowThreadProcessId(host, Some(&mut process_id));
            if host != own_host && process_id != 0 && process_id != own_id {
                hosts.push((host, process_id));
            }
        }
    }
    hosts
}

fn phase_of(host: HWND) -> OtherPhase {
    // SAFETY: reads a property of another window; never sends to it.
    let mark = unsafe { GetPropW(host, STARTED_MARK) };
    if mark.is_invalid() {
        OtherPhase::Starting
    } else {
        OtherPhase::Started
    }
}

/// Hand this launch over to a Hexway that wins it: that one is asked to open
/// its settings and may take the foreground. Returns whether this launch
/// should end now, before it reads, docks or registers anything. `own_host`
/// is this launch's host, already created, so a launch in the same instant
/// sees it.
pub fn hand_over_to_running_hexway(own_host: WindowHandle) -> bool {
    let own_id = std::process::id();
    let winner = other_hosts(own_host.hwnd())
        .into_iter()
        .find(|(host, id)| meet_at_launch(own_id, *id, phase_of(*host)) == Meeting::EndSelf);
    let Some((host, id)) = winner else {
        return false;
    };
    // SAFETY: both calls only post or grant; neither waits on the other
    // process.
    unsafe {
        let _ = AllowSetForegroundWindow(id);
        let _ = PostMessageW(Some(host), show_settings_message(), WPARAM(0), LPARAM(0));
    }
    true
}

/// Mark this Hexway as started, then look once more for one that started
/// alongside it unseen. Returns whether this one should end itself now.
pub fn finish_starting(own_host: WindowHandle) -> bool {
    // SAFETY: a property on this thread's own window, removed as it goes.
    unsafe {
        let _ = SetPropW(own_host.hwnd(), STARTED_MARK, Some(HANDLE(1 as _)));
    }
    let own_id = std::process::id();
    other_hosts(own_host.hwnd())
        .into_iter()
        .any(|(_, id)| meet_once_started(own_id, id) == Meeting::EndSelf)
}

/// Take the host's marks off a window as it is destroyed.
pub(super) fn remove_started_mark(window: HWND) {
    // SAFETY: removes properties from this thread's own window; absent is fine.
    unsafe {
        let _ = RemovePropW(window, STARTED_MARK);
        let _ = RemovePropW(window, BUSY_MARK);
    }
}

/// Put `marks` on this Hexway's own `host`, or take them off when there
/// are none.
pub(super) fn set_busy_mark(host: HWND, marks: u32) {
    // SAFETY: a property on this thread's own window, removed as it goes.
    unsafe {
        if marks == 0 {
            let _ = RemovePropW(host, BUSY_MARK);
        } else {
            let _ = SetPropW(host, BUSY_MARK, Some(HANDLE(marks as usize as _)));
        }
    }
}

/// The marks another Hexway's `host` carries; none when it carries none.
pub(super) fn busy_mark(host: HWND) -> u32 {
    // SAFETY: reads a property of another window; never sends to it.
    unsafe { GetPropW(host, BUSY_MARK) }.0 as usize as u32
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{
        Meeting, OtherPhase, finish_starting, meet_at_launch, meet_once_started, phase_of,
        remove_started_mark,
    };
    use crate::platform::window_roles::create_host_window;

    #[test]
    fn finishing_marks_the_host_started_for_every_later_launch_to_see() {
        let host = create_host_window().expect("a host window");
        let window = host.handle().hwnd();
        assert_eq!(phase_of(window), OtherPhase::Starting);
        let _ = finish_starting(host.handle());
        assert_eq!(phase_of(window), OtherPhase::Started);
        remove_started_mark(window);
        assert_eq!(phase_of(window), OtherPhase::Starting);
    }

    #[test]
    fn a_started_hexway_always_wins_a_launch_whatever_the_ids() {
        assert_eq!(meet_at_launch(5, 9, OtherPhase::Started), Meeting::EndSelf);
        assert_eq!(meet_at_launch(9, 5, OtherPhase::Started), Meeting::EndSelf);
    }

    #[test]
    fn of_two_still_starting_the_lower_id_stays_and_both_agree() {
        assert_eq!(meet_at_launch(9, 5, OtherPhase::Starting), Meeting::EndSelf);
        assert_eq!(meet_at_launch(5, 9, OtherPhase::Starting), Meeting::Stay);
        assert_eq!(meet_once_started(9, 5), Meeting::EndSelf);
        assert_eq!(meet_once_started(5, 9), Meeting::Stay);
    }

    #[test]
    fn exactly_one_of_any_two_stays_however_they_meet() {
        for (low, high) in [(5, 9), (100, 101)] {
            for phase in [OtherPhase::Started, OtherPhase::Starting] {
                // The high one finds the low one at its launch.
                let high_stays = meet_at_launch(high, low, phase) == Meeting::Stay;
                assert!(!high_stays, "{phase:?}");
            }
            // The low one finds the high one still starting and stays; the
            // high one, having missed it, ends itself once started.
            assert_eq!(
                meet_at_launch(low, high, OtherPhase::Starting),
                Meeting::Stay
            );
            assert_eq!(meet_once_started(high, low), Meeting::EndSelf);
        }
    }

    #[test]
    fn no_decision_ever_ends_another_hexway() {
        let every = [
            meet_at_launch(1, 2, OtherPhase::Started),
            meet_at_launch(1, 2, OtherPhase::Starting),
            meet_at_launch(2, 1, OtherPhase::Starting),
            meet_once_started(1, 2),
            meet_once_started(2, 1),
        ];
        assert!(
            every
                .iter()
                .all(|meeting| matches!(meeting, Meeting::Stay | Meeting::EndSelf))
        );
        let source = include_str!("single_instance.rs");
        let close = ["WM_", "CLOSE"].concat();
        assert!(
            !source.contains(&close),
            "a Hexway never posts a close to another"
        );
    }
}
