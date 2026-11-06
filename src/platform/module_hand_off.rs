//! The hand-off from a module's own program to a running Hexway. Hexway's
//! host carries `Hexway.Modules`, a bit per module this build hosts, from
//! the moment it has started. A module's program that finds a started
//! Hexway hosting it lets that one take the foreground, posts it
//! `Hexway.Module.Open` with the verb, and ends; with none, it runs alone.
//! Hexway takes the verb as it takes a numbered hotkey: queued, then
//! delivered as a pending event, so one that lands inside a nested pump is
//! delayed, never dropped. Nothing here waits on the other process.

// -- Std Imports --
use std::cell::RefCell;
use std::sync::OnceLock;

// -- Windows Imports --
use windows::Win32::Foundation::{HANDLE, HWND, LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{
    AllowSetForegroundWindow, ChangeWindowMessageFilterEx, GetPropW, MSGFLT_ALLOW, PostMessageW,
    RegisterWindowMessageW, RemovePropW, SetPropW,
};
use windows::core::w;

// -- Crate Imports --
use super::program_identity::{HEXPICK, HEXSNAP, HEXWAY, ProgramIdentity};
use super::single_instance::{OtherPhase, hosts_of, phase_of};
use super::taskbar_created::matches_registered_message;

// ############
// # The verb #
// ############

/// What a module's program asks Hexway to open.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ModuleVerb {
    /// Hexpick's frozen loupe.
    Pick,
    /// Hexspan, the screen ruler.
    Measure,
}

impl ModuleVerb {
    /// Every verb, each carried as its position plus one.
    const ALL: [ModuleVerb; 2] = [ModuleVerb::Pick, ModuleVerb::Measure];

    /// The scalar the message carries; never zero.
    fn code(self) -> usize {
        Self::ALL.iter().position(|verb| *verb == self).map_or(0, |index| index + 1)
    }

    /// The verb `code` carries; none for a code this build does not know.
    fn from_code(code: usize) -> Option<ModuleVerb> {
        code.checked_sub(1).and_then(|index| Self::ALL.get(index).copied())
    }

    /// The module whose program asks it.
    fn module(self) -> ProgramIdentity {
        match self {
            ModuleVerb::Pick | ModuleVerb::Measure => HEXPICK,
        }
    }
}

// ###########
// # Modules #
// ###########

/// The modules, each `Hexway.Modules`'s bit at its position.
const MODULES: [ProgramIdentity; 2] = [HEXPICK, HEXSNAP];

/// The bit `module` holds in `Hexway.Modules`; none for a program that is
/// no module.
fn module_bit(module: &ProgramIdentity) -> u32 {
    MODULES.iter().position(|known| known == module).map_or(0, |index| 1 << index)
}

/// The modules this build of Hexway hosts: those its verbs open.
fn hosted_modules() -> u32 {
    ModuleVerb::ALL.iter().fold(0, |bits, verb| bits | module_bit(&verb.module()))
}

/// The property a started Hexway's host carries.
const MODULES_MARK: windows::core::PCWSTR = w!("Hexway.Modules");

/// Say on a started program's `host` which modules it hosts: Hexway's
/// alone carries the mark.
pub(super) fn advertise_modules(identity: &ProgramIdentity, host: HWND) {
    if *identity != HEXWAY {
        return;
    }
    // SAFETY: a property on this thread's own window, removed as it goes.
    unsafe {
        let _ = SetPropW(host, MODULES_MARK, Some(HANDLE(hosted_modules() as usize as _)));
    }
}

/// Take the mark off a host as it is destroyed.
pub(super) fn withdraw_modules(host: HWND) {
    // SAFETY: removes a property from this thread's own window; absent is
    // fine.
    unsafe {
        let _ = RemovePropW(host, MODULES_MARK);
    }
}

/// The modules another Hexway's `host` says it hosts.
fn modules_of(host: HWND) -> u32 {
    // SAFETY: reads a property of another window; never sends to it.
    unsafe { GetPropW(host, MODULES_MARK) }.0 as usize as u32
}

// ###############
// # The message #
// ###############

static MODULE_OPEN_MESSAGE: OnceLock<u32> = OnceLock::new();

fn module_open_message() -> u32 {
    // SAFETY: registers (or looks up) a named message; the string is static.
    *MODULE_OPEN_MESSAGE.get_or_init(|| unsafe { RegisterWindowMessageW(w!("Hexway.Module.Open")) })
}

/// Whether `message` is a module's program handing Hexway a verb. A failed
/// registration (zero) matches nothing.
pub(super) fn is_module_open(message: u32) -> bool {
    matches_registered_message(message, module_open_message())
}

/// Let a module's verb reach `host` even when Hexway runs elevated and the
/// module's program does not.
pub(super) fn allow_module_open(host: HWND) {
    let message = module_open_message();
    if message == 0 {
        return;
    }
    // SAFETY: a valid window owned by this thread; no change-filter struct.
    unsafe {
        let _ = ChangeWindowMessageFilterEx(host, message, MSGFLT_ALLOW, None);
    }
}

thread_local! {
    /// The verbs handed over and not yet taken, oldest first.
    static HANDED: RefCell<Vec<ModuleVerb>> = const { RefCell::new(Vec::new()) };
}

/// Note the verb a module's message carries until the next handler call
/// takes it; a code this build does not know is dropped.
pub(super) fn note_module_verb(code: usize) {
    if let Some(verb) = ModuleVerb::from_code(code) {
        HANDED.with(|handed| handed.borrow_mut().push(verb));
    }
}

/// Every verb handed over since the last call, oldest first.
pub fn take_module_verbs() -> Vec<ModuleVerb> {
    HANDED.with(|handed| std::mem::take(&mut *handed.borrow_mut()))
}

// ################
// # The hand-off #
// ################

/// Of the Hexways found, as their hosts say how far each has come and what
/// it hosts, the one a launch of the module `bit` hands its verb to: the
/// first started one hosting it. None: the launch runs alone.
fn hand_off_target(hexways: &[(OtherPhase, u32)], bit: u32) -> Option<usize> {
    if bit == 0 {
        return None;
    }
    hexways.iter().position(|(phase, modules)| *phase == OtherPhase::Started && modules & bit != 0)
}

/// Hand `verb` to a started Hexway that hosts its module: it may take the
/// foreground, and opens the tool. Returns whether one was found, and this
/// launch ends.
pub fn hand_off_to_hexway(verb: ModuleVerb) -> bool {
    let own_id = std::process::id();
    let hexways: Vec<(HWND, u32)> = hosts_of(&HEXWAY)
        .into_iter()
        .filter(|(_, process_id)| *process_id != 0 && *process_id != own_id)
        .collect();
    let found: Vec<(OtherPhase, u32)> =
        hexways.iter().map(|(host, _)| (phase_of(&HEXWAY, *host), modules_of(*host))).collect();
    let Some((host, process_id)) = hand_off_target(&found, module_bit(&verb.module())).map(|index| hexways[index]) else {
        return false;
    };
    // SAFETY: both calls only grant or post; neither waits on the other
    // process.
    unsafe {
        let _ = AllowSetForegroundWindow(process_id);
        PostMessageW(Some(host), module_open_message(), WPARAM(verb.code()), LPARAM(0)).is_ok()
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{
        ModuleVerb, OtherPhase, advertise_modules, hand_off_target, hosted_modules, is_module_open, module_bit,
        module_open_message, modules_of, note_module_verb, take_module_verbs, withdraw_modules,
    };
    use crate::platform::program_identity::{HEXPICK, HEXSNAP, HEXWAY};
    use crate::platform::system_messages::handle_system_message;
    use crate::platform::window_roles::{create_host_window, host_window_of};
    use windows::Win32::Foundation::{LPARAM, WPARAM};

    #[test]
    fn a_started_hexway_with_the_module_s_bit_wins_and_without_it_the_launch_runs_alone() {
        let hexpick = module_bit(&HEXPICK);
        let with = (OtherPhase::Started, hexpick);
        assert_eq!(hand_off_target(&[with], hexpick), Some(0));
        assert_eq!(hand_off_target(&[(OtherPhase::Started, 0)], hexpick), None, "an older Hexway hosts nothing");
        assert_eq!(hand_off_target(&[(OtherPhase::Starting, hexpick)], hexpick), None, "not started yet");
        assert_eq!(hand_off_target(&[], hexpick), None, "no Hexway runs");
        let other = (OtherPhase::Started, module_bit(&HEXSNAP));
        assert_eq!(hand_off_target(&[other, with], hexpick), Some(1), "only the one hosting it");
        assert_eq!(hand_off_target(&[with], module_bit(&HEXWAY)), None, "Hexway is no module");
    }

    #[test]
    fn every_module_has_its_own_bit_and_this_build_hosts_hexpick() {
        let (hexpick, hexsnap) = (module_bit(&HEXPICK), module_bit(&HEXSNAP));
        assert!(hexpick != 0 && hexsnap != 0 && hexpick & hexsnap == 0);
        assert_eq!(module_bit(&HEXWAY), 0);
        assert_eq!(hosted_modules() & hexpick, hexpick);
        assert_eq!(hosted_modules() & hexsnap, 0, "no verb of Hexsnap's is answered");
    }

    #[test]
    fn every_verb_round_trips_through_its_code_and_an_unknown_one_reads_as_none() {
        for verb in ModuleVerb::ALL {
            assert_ne!(verb.code(), 0, "{verb:?}");
            assert_eq!(ModuleVerb::from_code(verb.code()), Some(verb));
        }
        assert_eq!(ModuleVerb::from_code(0), None);
        assert_eq!(ModuleVerb::from_code(ModuleVerb::ALL.len() + 1), None);
    }

    #[test]
    fn a_verb_posted_to_a_host_is_queued_once_and_taken_in_order() {
        let host = create_host_window().expect("a host window");
        let message = module_open_message();
        assert!(message != 0 && is_module_open(message) && !is_module_open(0));
        take_module_verbs();
        // The window procedure's own arm, on this test's host: never a
        // running Hexway's.
        let hwnd = host.handle().hwnd();
        for verb in [ModuleVerb::Measure, ModuleVerb::Pick] {
            handle_system_message(hwnd, message, WPARAM(verb.code()), LPARAM(0)).expect("answered");
        }
        handle_system_message(hwnd, message, WPARAM(99), LPARAM(0)).expect("answered");
        assert_eq!(take_module_verbs(), [ModuleVerb::Measure, ModuleVerb::Pick], "the unknown one dropped");
        assert!(take_module_verbs().is_empty());
        note_module_verb(ModuleVerb::Pick.code());
        assert_eq!(take_module_verbs(), [ModuleVerb::Pick]);
    }

    #[test]
    fn hexway_s_host_alone_advertises_what_it_hosts_and_withdraws_it() {
        let hexway = create_host_window().expect("a Hexway host");
        let hexpick = host_window_of(&HEXPICK).expect("a Hexpick host");
        let (hexway, hexpick) = (hexway.handle().hwnd(), hexpick.handle().hwnd());
        assert_eq!(modules_of(hexway), 0, "nothing before it has started");
        advertise_modules(&HEXWAY, hexway);
        advertise_modules(&HEXPICK, hexpick);
        assert_eq!(modules_of(hexway), hosted_modules());
        assert_eq!(modules_of(hexpick), 0, "a module's own host never claims a module");
        withdraw_modules(hexway);
        assert_eq!(modules_of(hexway), 0);
    }
}
