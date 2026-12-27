//! The hand-off from a module's own program to a running Hexway, or to the
//! same module's program already running alone. A started host carries
//! `Hexway.Modules`, a bit per module it hosts: Hexway's, those that are
//! added; a module's own, itself. A launch that finds a started host of its
//! module, Hexway's first, lets it take the foreground, posts it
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
use super::program_identity::{HEXPICK, HEXSNAP, HEXSPAN, HEXWAY, ProgramIdentity};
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
    /// Hexsnap: one capture or recording, as its last mode has it.
    Snap,
}

impl ModuleVerb {
    /// Every verb, each carried as its position plus one; a new one goes
    /// last, so every code keeps its meaning.
    const ALL: [ModuleVerb; 3] = [ModuleVerb::Pick, ModuleVerb::Measure, ModuleVerb::Snap];

    /// The scalar the message carries; never zero.
    fn code(self) -> usize {
        Self::ALL.iter().position(|verb| *verb == self).map_or(0, |index| index + 1)
    }

    /// The verb `code` carries; none for a code this build does not know.
    fn from_code(code: usize) -> Option<ModuleVerb> {
        code.checked_sub(1).and_then(|index| Self::ALL.get(index).copied())
    }

    /// The module whose program asks it, and whose own program runs it.
    pub fn module(self) -> ProgramIdentity {
        match self {
            ModuleVerb::Pick => HEXPICK,
            ModuleVerb::Measure => HEXSPAN,
            ModuleVerb::Snap => HEXSNAP,
        }
    }
}

// ###########
// # Modules #
// ###########

/// The modules, each `Hexway.Modules`'s bit at its position; a module new
/// to the list goes last, so every bit keeps its meaning.
const MODULES: [ProgramIdentity; 3] = [HEXPICK, HEXSNAP, HEXSPAN];

/// The bit `module` holds in `Hexway.Modules`; none for a program that is
/// no module.
fn module_bit(module: &ProgramIdentity) -> u32 {
    MODULES.iter().position(|known| known == module).map_or(0, |index| 1 << index)
}

/// The bits of the modules whose programs are `hosted`.
fn bits_of(hosted: &[ProgramIdentity]) -> u32 {
    hosted.iter().fold(0, |bits, module| bits | module_bit(module))
}

/// The property a started Hexway's host carries.
const MODULES_MARK: windows::core::PCWSTR = w!("Hexway.Modules");

/// Say on a started program's `host` that it hosts the modules whose
/// programs are `hosted`; a host without the mark hosts none.
pub(super) fn advertise_modules(host: HWND, hosted: &[ProgramIdentity]) {
    let hosted = bits_of(hosted);
    if hosted == 0 {
        return;
    }
    // SAFETY: a property on this thread's own window, removed as it goes.
    unsafe {
        let _ = SetPropW(host, MODULES_MARK, Some(HANDLE(hosted as usize as _)));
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

/// Where a launch of `verb`'s module looks for a program to hand it to:
/// Hexway first, then the module's own program running alone.
fn hand_off_hosts(verb: ModuleVerb) -> [ProgramIdentity; 2] {
    [HEXWAY, verb.module()]
}

/// Hand `verb` to a started program that hosts its module, a Hexway before
/// the module's own program running alone: it may take the foreground, and
/// opens the tool. Returns whether one was found, and this launch ends.
pub fn hand_off_verb(verb: ModuleVerb) -> bool {
    let own_id = std::process::id();
    let hosts: Vec<(ProgramIdentity, HWND, u32)> = hand_off_hosts(verb)
        .iter()
        .flat_map(|identity| hosts_of(identity).into_iter().map(|(host, id)| (*identity, host, id)))
        .filter(|(_, _, process_id)| *process_id != 0 && *process_id != own_id)
        .collect();
    let found: Vec<(OtherPhase, u32)> =
        hosts.iter().map(|(identity, host, _)| (phase_of(identity, *host), modules_of(*host))).collect();
    let target = hand_off_target(&found, module_bit(&verb.module())).map(|index| hosts[index]);
    let Some((_, host, process_id)) = target else {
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
        MODULES, ModuleVerb, OtherPhase, advertise_modules, bits_of, hand_off_hosts, hand_off_target, is_module_open,
        module_bit, module_open_message, modules_of, note_module_verb, take_module_verbs,
        withdraw_modules,
    };
    use crate::platform::program_identity::{HEXPICK, HEXSNAP, HEXSPAN, HEXWAY};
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
    fn every_module_has_its_own_bit_and_a_verb_of_its_own() {
        let (hexpick, hexsnap, hexspan) = (module_bit(&HEXPICK), module_bit(&HEXSNAP), module_bit(&HEXSPAN));
        assert_eq!((hexpick, hexsnap, hexspan), (1, 2, 4), "a bit keeps its meaning across builds");
        assert_eq!(module_bit(&HEXWAY), 0);
        assert_eq!(bits_of(&MODULES), hexpick | hexsnap | hexspan);
        assert_eq!(bits_of(&ModuleVerb::ALL.map(ModuleVerb::module)), bits_of(&MODULES));
        assert_eq!((ModuleVerb::Pick.module(), ModuleVerb::Measure.module()), (HEXPICK, HEXSPAN));
        assert_eq!(ModuleVerb::Snap.module(), HEXSNAP);
        assert_eq!((bits_of(&[]), bits_of(&[HEXWAY]), bits_of(&[HEXSPAN])), (0, 0, hexspan));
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
    fn each_started_host_advertises_what_it_hosts_and_withdraws_it() {
        let hexway = create_host_window().expect("a Hexway host");
        let hexpick = host_window_of(&HEXPICK).expect("a Hexpick host");
        let (hexway, hexpick) = (hexway.handle().hwnd(), hexpick.handle().hwnd());
        assert_eq!(modules_of(hexway), 0, "nothing before it has started");
        advertise_modules(hexway, &[]);
        assert_eq!(modules_of(hexway), 0, "a Hexway with no module added takes no verb");
        advertise_modules(hexway, &[HEXSNAP, HEXSPAN]);
        advertise_modules(hexpick, &[HEXPICK]);
        assert_eq!(modules_of(hexway), module_bit(&HEXSNAP) | module_bit(&HEXSPAN));
        let started = (OtherPhase::Started, modules_of(hexway));
        assert_eq!(hand_off_target(&[started], module_bit(&HEXPICK)), None, "Hexpick is not added: its program runs alone");
        assert_eq!(modules_of(hexpick), module_bit(&HEXPICK), "a module's own program hosts itself");
        withdraw_modules(hexway);
        withdraw_modules(hexpick);
        assert_eq!((modules_of(hexway), modules_of(hexpick)), (0, 0));
    }

    #[test]
    fn a_second_launch_hands_its_verb_to_a_hexway_first_else_to_the_hexpick_running_alone() {
        assert_eq!(hand_off_hosts(ModuleVerb::Pick), [HEXWAY, HEXPICK], "Hexway first");
        assert_eq!(hand_off_hosts(ModuleVerb::Measure), [HEXWAY, HEXSPAN], "Hexspan's own program next");
        assert_eq!(hand_off_hosts(ModuleVerb::Snap), [HEXWAY, HEXSNAP], "Hexsnap's own program next");
        let hexpick = module_bit(&HEXPICK);
        let alone = (OtherPhase::Started, bits_of(&[HEXPICK]));
        assert_eq!(hand_off_target(&[alone], hexpick), Some(0), "no Hexway: the running Hexpick opens it");
        let hexway = (OtherPhase::Started, bits_of(&MODULES));
        assert_eq!(hand_off_target(&[hexway, alone], hexpick), Some(0), "a Hexway wins over it");
        assert_eq!(hand_off_target(&[(OtherPhase::Starting, hexpick)], hexpick), None, "one still starting meets it");
        // A Hexpick host started in this test: the verb posted to it reaches
        // its queue as a running Hexpick's would.
        let host = host_window_of(&HEXPICK).expect("a Hexpick host");
        advertise_modules(host.handle().hwnd(), &[HEXPICK]);
        let found = (OtherPhase::Started, modules_of(host.handle().hwnd()));
        assert_eq!(hand_off_target(&[found], hexpick), Some(0));
        take_module_verbs();
        let message = module_open_message();
        handle_system_message(host.handle().hwnd(), message, WPARAM(ModuleVerb::Pick.code()), LPARAM(0)).expect("answered");
        assert_eq!(take_module_verbs(), [ModuleVerb::Pick]);
        // The ruler is never handed to a Hexpick running alone.
        assert_eq!(hand_off_target(&[found], module_bit(&HEXSPAN)), None);
        // Hexsnap's launch: an older Hexway without its bit is no host, a
        // Hexway with it is, and a Hexsnap running alone is the next.
        let snap = module_bit(&HEXSNAP);
        let older = (OtherPhase::Started, module_bit(&HEXPICK) | module_bit(&HEXSPAN));
        assert_eq!(hand_off_target(&[older], snap), None, "no bit, so it runs alone");
        assert_eq!(hand_off_target(&[found], snap), None);
        let hexway = (OtherPhase::Started, bits_of(&MODULES));
        let alone = (OtherPhase::Started, bits_of(&[HEXSNAP]));
        assert_eq!(hand_off_target(&[hexway], snap), Some(0));
        assert_eq!(hand_off_target(&[older, alone], snap), Some(1), "no Hexway hosts it: the Hexsnap alone does");
        withdraw_modules(host.handle().hwnd());
    }
}
