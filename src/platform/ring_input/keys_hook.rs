//! The keyboard hook of an open ring. It says when the shortcut's main key
//! comes up, which ends a hold in whatever order the fingers lift, and takes
//! the ring's own keys from the app in front. It is installed as a ring opens
//! and gone once it closed; a key still held then is seen through first, the
//! shortcut's own included, so the app gets none of its repeats. The callback
//! reads one word, asks Windows the state of a few keys and the pointer's
//! place at most, and leaves what it heard in a queue: it never allocates,
//! never waits, and never says which key passed.

// -- Std Imports --
use std::cell::Cell;
use std::sync::Arc;

// -- Windows Imports --
use windows::Win32::Foundation::{LPARAM, LRESULT, WPARAM};
use windows::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState;
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, KBDLLHOOKSTRUCT, LLKHF_EXTENDED, LLKHF_INJECTED, WH_KEYBOARD_LL, WM_KEYDOWN, WM_SYSKEYDOWN,
};

// -- Crate Imports --
use super::button_rules::Keys;
use super::hook_thread::{HookJob, HookThread, wake_own_thread};
use super::key_id::KeyId;
use super::opening_keys::OpeningKeys;
use super::order::{RingOrder, Shortcut};
use super::rules::{KeyEvent, KeyRules};
use super::shared::{Shared, say_now, with_shared};
use super::{RingHeard, RingInput};
use crate::config::{HotkeyChord, MouseChord};
use crate::platform::hotkey::virtual_key;
use crate::platform::input::{OWN_INPUT_MARK, PhysicalPoint};
use crate::platform::input_language::foreground_scan_code;
use crate::platform::masking_key::send_masking_key;
use crate::platform::motion_settings::longest_repeat_wait;
use crate::platform::worker_wakeup::WorkerPoster;
use crate::platform::{cursor_position, milliseconds_since_boot};

thread_local! {
    static RULES: Cell<KeyRules> = Cell::new(KeyRules::default());
}

/// The ring's keyboard hook. Kept for the whole run, it costs nothing while
/// no ring is open.
pub struct RingKeysHook {
    shared: Arc<Shared>,
    order: RingOrder,
    thread: Option<HookThread>,
}

impl RingKeysHook {
    /// A hook that wakes `poster`'s window. Nothing is installed yet.
    pub fn new(poster: WorkerPoster) -> RingKeysHook {
        let shared = Shared::new(poster);
        RingKeysHook { shared, order: RingOrder::default(), thread: None }
    }

    /// A ring opened, by its `shortcut` when `by_shortcut`, else by the side
    /// button or by the `click`, whose keys may still be held: hear its keys. Only a shortcut that opened it has its release
    /// said, at once when it is up already. Returns `false` when no hook can
    /// run; one Windows refuses later says `Unheard`.
    pub fn open(&mut self, shortcut: Option<HotkeyChord>, by_shortcut: bool, click: Option<MouseChord>) -> bool {
        let held = click.map(|chord| Keys { control: chord.control, alt: chord.alt, shift: chord.shift, windows: false });
        // What an earlier ring left unread is not this one's.
        self.shared.take();
        self.order = RingOrder {
            ring: self.order.ring.wrapping_add(1).max(1),
            open: true,
            shortcut: shortcut.map(Shortcut::from),
            by_shortcut,
            opening: held.map(OpeningKeys::of).unwrap_or_default(),
            repeat_gap: longest_repeat_wait(),
        };
        self.shared.set_order(self.order.pack());
        self.shared.keep_running(&mut self.thread, job())
    }

    /// The ring closed: take nothing more, and end the hook once no key it
    /// took is held.
    pub fn close(&mut self) {
        self.order.open = false;
        self.shared.set_order(self.order.pack());
        if let Some(thread) = &self.thread {
            thread.let_go();
        }
    }

    /// What was heard since the last take, oldest first.
    pub fn take(&self) -> Vec<RingHeard> {
        self.shared.take()
    }
}

impl From<HotkeyChord> for Shortcut {
    fn from(chord: HotkeyChord) -> Shortcut {
        // Every virtual key fits a byte.
        let key = virtual_key(chord.key);
        let id = KeyId::mapped(key, foreground_scan_code(key));
        Shortcut { key: key as u8, id, control: chord.control, alt: chord.alt, shift: chord.shift }
    }
}

fn job() -> HookJob {
    HookJob {
        name: "ring-keys",
        kind: WH_KEYBOARD_LL,
        procedure: keyboard_hook,
        beside: || None,
        look: look_at_shortcut,
        holds: || RULES.get().holds(),
        put_back: || with_rules(|rules| rules.forget()),
        forget: || with_rules(|rules| rules.forget()),
        lost: || say_now(RingInput::Unheard),
    }
}

fn with_rules<Answer>(run: impl FnOnce(&mut KeyRules) -> Answer) -> Answer {
    let mut rules = RULES.get();
    let answer = run(&mut rules);
    RULES.set(rules);
    answer
}

/// Whether Windows itself has `key` down, before the event being decided.
fn is_down(key: u32) -> bool {
    // SAFETY: reads the system's key state; no pointers.
    unsafe { GetAsyncKeyState(key as i32) < 0 }
}

/// The shortcut's main key may have come up before the hook was in, or while
/// Windows had removed it.
///
/// A press that closes the ring is masked from here, just after the callback
/// that saw it: before its modifiers can be let go, however busy the UI is. So
/// is each repeat of a modifier held since the click that opened the ring.
fn look_at_shortcut() {
    if with_rules(|rules| rules.take_mask()) {
        send_masking_key();
    }
    with_shared(|shared| {
        let order = RingOrder::unpack(shared.order());
        if let Some(input) = with_rules(|rules| rules.look(order, is_down)) {
            shared.say(milliseconds_since_boot(), input);
        }
    });
}

/// A release heard by the hook, with where the pointer is as it happens: the UI
/// may read it much later.
fn with_pointer(input: RingInput, pointer: impl FnOnce() -> Option<PhysicalPoint>) -> RingInput {
    match input {
        RingInput::ShortcutReleased(_) => RingInput::ShortcutReleased(pointer()),
        input => input,
    }
}

/// The low-level keyboard hook: decides and returns at once.
unsafe extern "system" fn keyboard_hook(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    let mut swallow = false;
    if code >= 0 {
        // SAFETY: Windows hands a KBDLLHOOKSTRUCT with every keyboard event,
        // valid for the call.
        let event = unsafe { &*(lparam.0 as *const KBDLLHOOKSTRUCT) };
        with_shared(|shared| {
            let order = RingOrder::unpack(shared.order());
            let now = milliseconds_since_boot();
            let event = KeyEvent {
                key: event.vkCode,
                id: KeyId::of(event.vkCode, event.scanCode, event.flags.0 & LLKHF_EXTENDED.0 != 0),
                at: now,
                down: matches!(wparam.0 as u32, WM_KEYDOWN | WM_SYSKEYDOWN),
                ours: event.flags.0 & LLKHF_INJECTED.0 != 0 && event.dwExtraInfo == OWN_INPUT_MARK,
                stalled: shared.stalled(now),
            };
            let (directive, wake) = with_rules(|rules| {
                let held = rules.holds();
                let directive = rules.on_key(event, order, is_down);
                (directive, held && !rules.holds() || rules.owes_mask())
            });
            if wake {
                wake_own_thread();
            }
            if let Some(input) = directive.say {
                shared.say(now, with_pointer(input, cursor_position));
            }
            swallow = directive.swallow;
        });
        #[cfg(test)]
        super::probes::note(event.vkCode, matches!(wparam.0 as u32, WM_KEYDOWN | WM_SYSKEYDOWN), swallow, event.time);
    }
    if swallow {
        return LRESULT(1);
    }
    // SAFETY: passes the event on as it came.
    unsafe { CallNextHookEx(None, code, wparam, lparam) }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{RingKeysHook, Shortcut, with_pointer};
    use crate::config::{HotkeyChord, HotkeyKey};
    use crate::platform::input::PhysicalPoint;
    use crate::platform::ring_input::{RingInput, RingKey};
    use crate::platform::worker_wakeup::WorkerPoster;

    #[test]
    fn a_hotkey_s_main_key_and_modifiers_become_the_shortcut_heard() {
        let chord = HotkeyChord { control: true, alt: false, shift: true, key: HotkeyKey::Function(24) };
        let shortcut = Shortcut::from(chord);
        assert_eq!((shortcut.key, shortcut.control, shortcut.alt, shortcut.shift), (0x87, true, false, true));
    }

    #[test]
    fn only_a_release_is_given_the_pointer_s_place() {
        let place = Some(PhysicalPoint { x: -4, y: 9 });
        assert_eq!(with_pointer(RingInput::ShortcutReleased(None), || place), RingInput::ShortcutReleased(place));
        assert_eq!(with_pointer(RingInput::ShortcutReleased(None), || None), RingInput::ShortcutReleased(None));
        for input in [RingInput::Key(RingKey::Enter), RingInput::OtherKey, RingInput::ShortcutWasUp] {
            assert_eq!(with_pointer(input, || unreachable!("the pointer is not asked")), input);
        }
    }

    #[test]
    fn no_thread_runs_before_a_ring_opens_or_when_one_that_never_opened_closes() {
        let mut hook = RingKeysHook::new(WorkerPoster::nowhere());
        assert!(hook.thread.is_none());
        hook.close();
        assert!(hook.thread.is_none() && hook.take().is_empty());
    }
}
