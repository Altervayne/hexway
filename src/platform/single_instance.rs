//! One Hexway at a time, decided without the clock. A launch creates its
//! host first, then looks for the hosts of other Hexways; a host carries a
//! mark once its Hexway has finished starting. A Hexway that has started
//! always wins: a launch that finds one lets it take the foreground, asks it
//! for the settings, and ends before it docks anything. Of two still
//! starting, the lower process id stays, and the other ends itself, at its
//! launch or, when it looked before the other's host existed, right after it
//! starts. A Hexway only ever ends itself, never another, and nothing here
//! waits on the other process, so a hung Hexway cannot hang a launch. Every
//! name read or written here is this process's `ProgramIdentity`'s, so a
//! program only ever meets launches of itself.

// -- Std Imports --
use std::sync::OnceLock;

// -- Windows Imports --
use windows::Win32::Foundation::{HANDLE, HWND, LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{
    AllowSetForegroundWindow, ChangeWindowMessageFilterEx, FindWindowExW, GetPropW,
    GetWindowThreadProcessId, MSGFLT_ALLOW, PostMessageW, RegisterWindowMessageW, RemovePropW,
    SetPropW,
};
use windows::core::{HSTRING, PCWSTR};

// -- Crate Imports --
use super::module_hand_off::{advertise_modules, withdraw_modules};
use super::program_identity::{ProgramIdentity, program_identity};
use super::window::WindowHandle;
use super::window_class::HEXWAY_WINDOW_CLASS_NAME;

// ######################
// # The posted request #
// ######################

// Registered under this process's identity, which never changes once read.
static SHOW_SETTINGS_MESSAGE: OnceLock<u32> = OnceLock::new();

/// The message a second launch of `identity` posts, registered by its name.
fn second_launch_message(identity: &ProgramIdentity) -> u32 {
    let name = HSTRING::from(identity.second_launch_message);
    // SAFETY: registers (or looks up) a named message; the name outlives the
    // call.
    unsafe { RegisterWindowMessageW(PCWSTR(name.as_ptr())) }
}

fn show_settings_message() -> u32 {
    *SHOW_SETTINGS_MESSAGE.get_or_init(|| second_launch_message(&program_identity()))
}

/// Whether `message` is another launch asking for the settings. A failed
/// registration (zero) matches nothing.
pub(super) fn is_show_settings(message: u32) -> bool {
    let registered = show_settings_message();
    registered != 0 && message == registered
}

/// Let the request of `identity` reach its `host` even when the program runs
/// elevated and the later launch does not.
pub(super) fn allow_show_settings(host: HWND, identity: &ProgramIdentity) {
    let message = second_launch_message(identity);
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

// A host carries its identity's started mark once its program has finished
// starting, and its busy mark while the program is busy with something a
// quit would end: what it holds, bit by bit, as the layer above names them.

/// Every host of a program of `identity`, this process's own included, with
/// its process id. Only reads.
pub(super) fn hosts_of(identity: &ProgramIdentity) -> Vec<(HWND, u32)> {
    let title = HSTRING::from(identity.host_title);
    let mut hosts = Vec::new();
    let mut after: Option<HWND> = None;
    // SAFETY: a search of top-level windows by class and title; the class is
    // static and the title outlives the calls. Reads each window's owning
    // process; never sends to it.
    unsafe {
        while let Ok(host) =
            FindWindowExW(None, after, HEXWAY_WINDOW_CLASS_NAME, PCWSTR(title.as_ptr()))
        {
            after = Some(host);
            let mut process_id = 0;
            GetWindowThreadProcessId(host, Some(&mut process_id));
            hosts.push((host, process_id));
        }
    }
    hosts
}

/// The host of every other launch of this program, with its process id.
/// Only reads.
pub(super) fn other_hosts(own_host: HWND) -> Vec<(HWND, u32)> {
    let own_id = std::process::id();
    hosts_of(&program_identity())
        .into_iter()
        .filter(|(host, process_id)| {
            *host != own_host && *process_id != 0 && *process_id != own_id
        })
        .collect()
}

pub(super) fn phase_of(identity: &ProgramIdentity, host: HWND) -> OtherPhase {
    let started = HSTRING::from(identity.started_mark);
    // SAFETY: reads a property of another window; never sends to it.
    let mark = unsafe { GetPropW(host, PCWSTR(started.as_ptr())) };
    if mark.is_invalid() {
        OtherPhase::Starting
    } else {
        OtherPhase::Started
    }
}

/// What a launch that ends in favor of a running Hexway asks it for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum HandOverAsk {
    /// Open its settings: someone started Hexway by hand and expects to see
    /// it answer.
    Settings,
    /// Nothing: a start at sign-in that finds Hexway running ends unseen.
    Nothing,
}

/// A launch by hand asks for the settings; a launch from sign-in asks for
/// nothing.
pub(super) fn hand_over_ask(sign_in: bool) -> HandOverAsk {
    if sign_in { HandOverAsk::Nothing } else { HandOverAsk::Settings }
}

/// Hand this launch over to a Hexway that wins it: that one is asked to open
/// its settings and may take the foreground. Returns whether this launch
/// should end now, before it reads, docks or registers anything. `own_host`
/// is this launch's host, already created, so a launch in the same instant
/// sees it.
pub fn hand_over_to_running_hexway(own_host: WindowHandle) -> bool {
    hand_over_launch(own_host, false)
}

/// As `hand_over_to_running_hexway`, for a launch that `sign_in` marks as
/// coming from sign-in: it ends without asking the winner for anything.
pub fn hand_over_launch(own_host: WindowHandle, sign_in: bool) -> bool {
    hand_over_among(&program_identity(), other_hosts(own_host.hwnd()), sign_in)
}

/// Hand this launch over to the first of `others` (hosts of `identity`, with
/// their process ids) that wins it.
fn hand_over_among(identity: &ProgramIdentity, others: Vec<(HWND, u32)>, sign_in: bool) -> bool {
    let own_id = std::process::id();
    let winner = others.into_iter().find(|(host, id)| {
        meet_at_launch(own_id, *id, phase_of(identity, *host)) == Meeting::EndSelf
    });
    let Some((host, id)) = winner else {
        return false;
    };
    if hand_over_ask(sign_in) == HandOverAsk::Settings {
        // SAFETY: both calls only post or grant; neither waits on the other
        // process.
        unsafe {
            let _ = AllowSetForegroundWindow(id);
            let _ = PostMessageW(Some(host), show_settings_message(), WPARAM(0), LPARAM(0));
        }
    }
    true
}

/// Mark this Hexway as started, taking the verbs of the programs in
/// `hosted`, then look once more for one that started
/// alongside it unseen. Returns whether this one should end itself now.
pub fn finish_starting(own_host: WindowHandle, hosted: &[ProgramIdentity]) -> bool {
    mark_started(&program_identity(), own_host.hwnd(), hosted);
    let own_id = std::process::id();
    other_hosts(own_host.hwnd())
        .into_iter()
        .any(|(_, id)| meet_once_started(own_id, id) == Meeting::EndSelf)
}

fn mark_started(identity: &ProgramIdentity, host: HWND, hosted: &[ProgramIdentity]) {
    // What it hosts is there before the mark that says it can be handed it.
    advertise_modules(host, hosted);
    let started = HSTRING::from(identity.started_mark);
    // SAFETY: a property on this thread's own window, removed as it goes.
    unsafe {
        let _ = SetPropW(host, PCWSTR(started.as_ptr()), Some(HANDLE(1 as _)));
    }
}

/// Take the host's marks off a window as it is destroyed.
pub(super) fn remove_started_mark(window: HWND) {
    remove_marks(&program_identity(), window);
}

fn remove_marks(identity: &ProgramIdentity, window: HWND) {
    let (started, busy) = (HSTRING::from(identity.started_mark), HSTRING::from(identity.busy_mark));
    // SAFETY: removes properties from this thread's own window; absent is fine.
    unsafe {
        let _ = RemovePropW(window, PCWSTR(started.as_ptr()));
        let _ = RemovePropW(window, PCWSTR(busy.as_ptr()));
    }
    withdraw_modules(window);
}

/// Put `marks` on this Hexway's own `host`, or take them off when there
/// are none.
pub(super) fn set_busy_mark(host: HWND, marks: u32) {
    let busy = HSTRING::from(program_identity().busy_mark);
    // SAFETY: a property on this thread's own window, removed as it goes.
    unsafe {
        if marks == 0 {
            let _ = RemovePropW(host, PCWSTR(busy.as_ptr()));
        } else {
            let _ = SetPropW(host, PCWSTR(busy.as_ptr()), Some(HANDLE(marks as usize as _)));
        }
    }
}

/// The marks another program's `host`, of `identity`, carries; none when it
/// carries none.
pub(super) fn busy_mark(identity: &ProgramIdentity, host: HWND) -> u32 {
    let busy = HSTRING::from(identity.busy_mark);
    // SAFETY: reads a property of another window; never sends to it.
    unsafe { GetPropW(host, PCWSTR(busy.as_ptr())) }.0 as usize as u32
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{
        HandOverAsk, Meeting, OtherPhase, finish_starting, hand_over_among, hand_over_ask, hosts_of, mark_started,
        meet_at_launch, meet_once_started, phase_of, remove_marks, remove_started_mark, show_settings_message,
    };
    use windows::Win32::UI::WindowsAndMessaging::{MSG, PM_REMOVE, PeekMessageW};
    use crate::platform::program_identity::{HEXPICK, HEXWAY};
    use crate::platform::window_roles::{create_host_window, host_window_of};
    use windows::Win32::UI::WindowsAndMessaging::FindWindowExW;
    use windows::core::w;

    #[test]
    fn finishing_marks_the_host_started_for_every_later_launch_to_see() {
        let host = create_host_window().expect("a host window");
        let window = host.handle().hwnd();
        assert_eq!(phase_of(&HEXWAY, window), OtherPhase::Starting);
        let _ = finish_starting(host.handle(), &[]);
        assert_eq!(phase_of(&HEXWAY, window), OtherPhase::Started);
        remove_started_mark(window);
        assert_eq!(phase_of(&HEXWAY, window), OtherPhase::Starting);
    }

    #[test]
    fn the_host_answers_the_exact_search_an_installed_hexway_makes() {
        let host = create_host_window().expect("a host window");
        let own = host.handle().hwnd();
        let mut after = None;
        let mut found = false;
        // SAFETY: the same search of top-level windows an installed Hexway
        // makes, by its class and title literals; only reads.
        unsafe {
            while let Ok(window) = FindWindowExW(None, after, w!("HexwayBarWindow"), w!("Hexway Host")) {
                after = Some(window);
                found |= window == own;
            }
        }
        assert!(found, "a launch of an installed Hexway would miss this host");
    }

    #[test]
    fn two_identities_never_find_each_other_s_host_or_read_each_other_s_marks() {
        let hexway = host_window_of(&HEXWAY).expect("a Hexway host");
        let hexpick = host_window_of(&HEXPICK).expect("a Hexpick host");
        let (hexway, hexpick) = (hexway.handle().hwnd(), hexpick.handle().hwnd());
        let found = |identity| -> Vec<_> {
            hosts_of(identity).into_iter().map(|(host, _)| host).collect()
        };
        let (found_hexway, found_hexpick) = (found(&HEXWAY), found(&HEXPICK));
        assert!(found_hexway.contains(&hexway) && !found_hexway.contains(&hexpick));
        assert!(found_hexpick.contains(&hexpick) && !found_hexpick.contains(&hexway));

        mark_started(&HEXPICK, hexpick, &[HEXPICK]);
        assert_eq!(phase_of(&HEXPICK, hexpick), OtherPhase::Started);
        assert_eq!(phase_of(&HEXWAY, hexpick), OtherPhase::Starting, "another program's mark");
        mark_started(&HEXWAY, hexway, &[]);
        assert_eq!(phase_of(&HEXPICK, hexway), OtherPhase::Starting, "another program's mark");
        remove_marks(&HEXPICK, hexpick);
        remove_marks(&HEXWAY, hexway);
        assert_eq!(phase_of(&HEXPICK, hexpick), OtherPhase::Starting);
    }

    #[test]
    fn of_two_hexpicks_one_stays_by_hexpick_s_own_marks() {
        let first = host_window_of(&HEXPICK).expect("a Hexpick host");
        let second = host_window_of(&HEXPICK).expect("another Hexpick host");
        let (first, second) = (first.handle().hwnd(), second.handle().hwnd());
        let found: Vec<_> = hosts_of(&HEXPICK).into_iter().map(|(host, _)| host).collect();
        assert!(found.contains(&first) && found.contains(&second), "each finds the other");
        // The first has started, as its own mark says: a later Hexpick ends.
        mark_started(&HEXPICK, first, &[HEXPICK]);
        let phase = phase_of(&HEXPICK, first);
        assert_eq!(phase, OtherPhase::Started);
        assert_eq!(meet_at_launch(9, 5, phase), Meeting::EndSelf, "the later launch hands over");
        assert_eq!(phase_of(&HEXPICK, second), OtherPhase::Starting);
        assert_eq!(meet_at_launch(5, 9, phase_of(&HEXPICK, second)), Meeting::Stay, "the started one stays");
        remove_marks(&HEXPICK, first);
    }

    #[test]
    fn a_launch_from_sign_in_hands_over_silently_and_one_by_hand_asks_for_the_settings() {
        assert_eq!(hand_over_ask(true), HandOverAsk::Nothing);
        assert_eq!(hand_over_ask(false), HandOverAsk::Settings);
    }

    #[test]
    fn a_launch_from_sign_in_posts_nothing_to_the_started_winner_and_one_by_hand_asks_it_for_the_settings() {
        let winner = create_host_window().expect("a host window");
        let window = winner.handle().hwnd();
        mark_started(&HEXWAY, window, &[]);
        let others = vec![(window, std::process::id())];
        let message = show_settings_message();
        let posted = || {
            let mut taken = MSG::default();
            // SAFETY: takes one message of this thread's own window from its
            // own queue.
            unsafe { PeekMessageW(&mut taken, Some(window), message, message, PM_REMOVE) }.as_bool()
        };
        assert!(hand_over_among(&HEXWAY, others.clone(), true), "the launch still ends");
        assert!(!posted(), "a launch from sign-in asks for nothing");
        assert!(hand_over_among(&HEXWAY, others, false));
        assert!(posted(), "a launch by hand asks for the settings");
        remove_marks(&HEXWAY, window);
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
