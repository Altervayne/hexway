//! The mouse hook that gives the ring a side button, a click with keys held,
//! or both. Its thread exists only while a setting names one, so nothing can
//! be taken while they are off. Every mouse move of the session passes through
//! the callback: for any message but a button's it compares the message and
//! passes on. The keys held are read at a press of the click's button alone.
//! The host closes the gate while a fullscreen app is in front, so the press
//! goes to that app; no window is ever asked from here.
//!
//! A swallowed click leaves Alt, or Ctrl and Shift, going down and up with
//! nothing between, which opens the app's menu bar or switches the keyboard
//! layout, so a taken press is masked (`masking_key`) by the hook's thread just
//! after the callback, before those keys can be let go.
//!
//! Windows does not count a swallowed press as this process's input, so a
//! switch asked for after the button's release only flashes, while one after
//! a hotkey, a taken key or a click on the ring is granted. Input the process
//! sends itself is counted: handing the release over sends a mouse move of
//! nothing first, and the app it picks comes to the front.

// -- Std Imports --
use std::cell::Cell;
use std::sync::Arc;

// -- Windows Imports --
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::UI::Accessibility::HWINEVENTHOOK;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, INPUT, INPUT_0, INPUT_MOUSE, MOUSEEVENTF_MOVE, MOUSEINPUT, SendInput, VIRTUAL_KEY, VK_CONTROL,
    VK_LBUTTON, VK_LWIN, VK_MBUTTON, VK_MENU, VK_RBUTTON, VK_RWIN, VK_SHIFT, VK_XBUTTON1, VK_XBUTTON2,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, GetSystemMetrics, LLMHF_INJECTED, MSLLHOOKSTRUCT, SM_SWAPBUTTON, WH_MOUSE_LL, WM_LBUTTONDOWN,
    WM_LBUTTONUP, WM_MBUTTONDOWN, WM_MBUTTONUP, WM_RBUTTONDOWN, WM_RBUTTONUP, WM_XBUTTONDOWN, WM_XBUTTONUP, XBUTTON1,
    XBUTTON2,
};

// -- Crate Imports --
use super::button_rules::{Button, ButtonEvent, ButtonOrder, ButtonRules, Keys};
use super::desktop_watch::DesktopWatch;
use super::hook_thread::{HookJob, HookThread, wake_own_thread};
use super::shared::{Shared, say_now, with_shared};
use super::{RingHeard, RingInput, RingPresses, SideButton};
use crate::config::ChordButton;
use crate::platform::input::{OWN_INPUT_MARK, PhysicalPoint};
use crate::platform::masking_key::send_masking_key;
use crate::platform::milliseconds_since_boot;
use crate::platform::worker_wakeup::WorkerPoster;

thread_local! {
    static RULES: Cell<ButtonRules> = Cell::new(ButtonRules::default());
}

/// The mouse hook. Kept for the whole run, it costs nothing while neither
/// setting is on.
pub struct RingButtonHook {
    shared: Arc<Shared>,
    order: ButtonOrder,
    thread: Option<HookThread>,
}

impl RingButtonHook {
    /// A hook that wakes `poster`'s window. Nothing is chosen, the gate is
    /// closed, and nothing is installed yet.
    pub fn new(poster: WorkerPoster) -> RingButtonHook {
        let shared = Shared::new(poster);
        RingButtonHook { shared, order: ButtonOrder::default(), thread: None }
    }

    /// Follow the settings: hear `presses`, or with none of them end the hook,
    /// once a press it took is released. Returns `false` when no hook can run;
    /// one Windows refuses later says `ButtonUnheard`: choosing again tries
    /// anew.
    pub fn choose(&mut self, presses: RingPresses) -> bool {
        self.order.presses = presses;
        self.publish();
        if presses.is_none() {
            if let Some(thread) = &self.thread {
                thread.let_go();
            }
            return true;
        }
        self.shared.keep_running(&mut self.thread, job())
    }

    /// Whether the ring may take a press now, and whether one is on screen,
    /// whose clicks are then its own. Closed, a new press goes to the app in
    /// front, with its release.
    pub fn set_gate(&mut self, open: bool, ring_up: bool) {
        self.order.open = open;
        self.order.ring_up = ring_up;
        self.publish();
    }

    /// What was heard since the last take, oldest first. With a release in
    /// it, this process may switch the foreground: act on it in this call's
    /// own turn, before the person's next input.
    pub fn take(&self) -> Vec<RingHeard> {
        let heard = self.shared.take();
        if tells_release(&heard) {
            claim_front();
        }
        heard
    }

    /// The hook's thread, for a probe that times it.
    #[cfg(test)]
    pub(super) fn thread_handle(&self) -> Option<windows::Win32::Foundation::HANDLE> {
        self.thread.as_ref().and_then(HookThread::handle)
    }

    fn publish(&self) {
        self.shared.set_order(self.order.pack());
    }
}

/// Whether the button's release is among what was heard.
fn tells_release(heard: &[RingHeard]) -> bool {
    heard.iter().any(|heard| matches!(heard.input, RingInput::ButtonUp(_)))
}

/// Send a mouse move of nothing, so that Windows counts this process as the
/// one that got the last input and lets it switch the foreground.
pub(super) fn claim_front() {
    let mi = MOUSEINPUT { dwFlags: MOUSEEVENTF_MOVE, dwExtraInfo: OWN_INPUT_MARK, ..Default::default() };
    let input = INPUT { r#type: INPUT_MOUSE, Anonymous: INPUT_0 { mi } };
    // SAFETY: one whole event; the call copies it.
    unsafe { SendInput(&[input], size_of::<INPUT>() as i32) };
}

fn job() -> HookJob {
    HookJob {
        name: "ring-button",
        kind: WH_MOUSE_LL,
        procedure: mouse_hook,
        beside: || DesktopWatch::start(desktop_switched),
        look: mask_taken_click,
        holds: || RULES.get().holds(),
        put_back: || say_ended(|rules| rules.hook_put_back(is_down)),
        forget: || say_ended(ButtonRules::forget),
        lost: || say_now(RingInput::ButtonUnheard),
    }
}

/// The click taken is masked from the thread, just after its callback and
/// before its keys can be let go, however busy the UI is.
fn mask_taken_click() {
    let mut rules = RULES.get();
    let due = rules.take_mask();
    RULES.set(rules);
    if due {
        send_masking_key();
    }
}

/// Change the rules by `change`, and say so when it answers that a press the
/// hook took may have ended unheard.
fn say_ended(change: impl FnOnce(&mut ButtonRules) -> bool) {
    let mut rules = RULES.get();
    let ended = change(&mut rules);
    RULES.set(rules);
    if ended {
        say_now(RingInput::ButtonUnheard);
    }
}

/// Another desktop is shown, or this one again: a press held meanwhile may end
/// where no hook hears it. It stays taken, so that a release still to come is
/// not the app's.
unsafe extern "system" fn desktop_switched(_: HWINEVENTHOOK, _: u32, _: HWND, _: i32, _: i32, _: u32, _: u32) {
    say_ended(|rules| rules.holds());
}

/// Whether Windows itself has `button` down: never for a press this hook
/// swallowed.
fn is_down(button: Button) -> bool {
    key_down(match button {
        Button::Side(SideButton::Back) => VK_XBUTTON1,
        Button::Side(SideButton::Forward) => VK_XBUTTON2,
        // The state is the physical button's: the same swap both ways.
        Button::Click(button) => match as_named(button) {
            ChordButton::Left => VK_LBUTTON,
            ChordButton::Right => VK_RBUTTON,
            ChordButton::Middle => VK_MBUTTON,
        },
    })
}

fn key_down(key: VIRTUAL_KEY) -> bool {
    // SAFETY: reads the system's key state; no pointers.
    unsafe { GetAsyncKeyState(i32::from(key.0)) < 0 }
}

/// A physical button by the name Windows' settings give it: the hook hears
/// the buttons before a left-handed mouse swaps them.
fn as_named(button: ChordButton) -> ChordButton {
    // SAFETY: reads a system setting; no pointers.
    swapped(button, unsafe { GetSystemMetrics(SM_SWAPBUTTON) } != 0)
}

fn swapped(button: ChordButton, swap: bool) -> ChordButton {
    match button {
        ChordButton::Left if swap => ChordButton::Right,
        ChordButton::Right if swap => ChordButton::Left,
        button => button,
    }
}

/// What a button's message says: the physical button of a click, `None` for a
/// side one, and whether it went down. Any other message, a move among them,
/// is `None`.
fn button_message(message: u32) -> Option<(Option<ChordButton>, bool)> {
    Some(match message {
        WM_LBUTTONDOWN => (Some(ChordButton::Left), true),
        WM_LBUTTONUP => (Some(ChordButton::Left), false),
        WM_RBUTTONDOWN => (Some(ChordButton::Right), true),
        WM_RBUTTONUP => (Some(ChordButton::Right), false),
        WM_MBUTTONDOWN => (Some(ChordButton::Middle), true),
        WM_MBUTTONUP => (Some(ChordButton::Middle), false),
        WM_XBUTTONDOWN => (None, true),
        WM_XBUTTONUP => (None, false),
        _ => return None,
    })
}

/// The low-level mouse hook: passes everything but a button's messages on at
/// once.
unsafe extern "system" fn mouse_hook(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code >= 0 && let Some((physical, down)) = button_message(wparam.0 as u32) {
        // SAFETY: Windows hands an MSLLHOOKSTRUCT with every mouse event,
        // valid for the call.
        let event = unsafe { &*(lparam.0 as *const MSLLHOOKSTRUCT) };
        let taken = button_taken(event, physical, down);
        // The virtual keys of the two side buttons are 5 and 6.
        #[cfg(test)]
        if physical.is_none() {
            super::probes::note(4 + (event.mouseData >> 16), down, taken, event.time);
        }
        if taken {
            return LRESULT(1);
        }
    }
    // SAFETY: passes the event on as it came.
    unsafe { CallNextHookEx(None, code, wparam, lparam) }
}

/// Decide a button's message, and say what the ring takes of it.
fn button_taken(event: &MSLLHOOKSTRUCT, physical: Option<ChordButton>, down: bool) -> bool {
    let mut taken = false;
    with_shared(|shared| {
        let order = ButtonOrder::unpack(shared.order());
        let button = match physical {
            Some(button) => Button::Click(as_named(button)),
            // The high word of `mouseData` names the side button.
            None => match (event.mouseData >> 16) as u16 {
                XBUTTON1 => Button::Side(SideButton::Back),
                XBUTTON2 => Button::Side(SideButton::Forward),
                _ => return,
            },
        };
        let clicked = down && order.presses.click.is_some_and(|chord| button == Button::Click(chord.button));
        let keys = if clicked { keys_down() } else { Keys::default() };
        let now = milliseconds_since_boot();
        let event = ButtonEvent {
            button,
            down,
            ours: event.flags & LLMHF_INJECTED != 0 && event.dwExtraInfo == OWN_INPUT_MARK,
            stalled: shared.stalled(now),
            keys,
            at: PhysicalPoint { x: event.pt.x, y: event.pt.y },
        };
        let mut rules = RULES.get();
        let directive = rules.on_button(event, order);
        RULES.set(rules);
        if let Some(input) = directive.say {
            shared.say(now, input);
        }
        // The thread masks just after the callback, as the keys hook's does,
        // and ends its wait at a release.
        if directive.swallow && (!down || clicked) {
            wake_own_thread();
        }
        taken = directive.swallow;
    });
    taken
}

fn keys_down() -> Keys {
    Keys {
        control: key_down(VK_CONTROL),
        alt: key_down(VK_MENU),
        shift: key_down(VK_SHIFT),
        windows: key_down(VK_LWIN) || key_down(VK_RWIN),
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{RingButtonHook, button_message, swapped, tells_release};
    use crate::config::ChordButton;
    use crate::platform::input::PhysicalPoint;
    use crate::platform::ring_input::{RingHeard, RingInput, RingPresses};
    use crate::platform::worker_wakeup::WorkerPoster;

    #[test]
    fn with_the_setting_off_no_thread_runs_whatever_the_gate_says() {
        let mut hook = RingButtonHook::new(WorkerPoster::nowhere());
        hook.set_gate(true, false);
        assert!(hook.choose(RingPresses::default()));
        assert!(hook.thread.is_none() && hook.take().is_empty());
    }

    #[test]
    fn only_the_button_s_release_claims_the_front() {
        let heard = |input| RingHeard { at: std::time::Duration::ZERO, input };
        let place = PhysicalPoint { x: 0, y: 0 };
        assert!(!tells_release(&[]));
        assert!(!tells_release(&[heard(RingInput::ButtonDown(place)), heard(RingInput::Unheard)]));
        assert!(tells_release(&[heard(RingInput::ButtonDown(place)), heard(RingInput::ButtonUp(place))]));
    }

    #[test]
    fn the_mouse_callback_leaves_the_mask_to_its_thread() {
        let source = include_str!("button_hook.rs");
        let after = source.split_once("\nfn button_taken(").expect("there").1;
        let callback = after.split_once("\nfn keys_down(").expect("there").0;
        assert!(!callback.contains("send_masking_key"));
        assert!(source.contains("look: mask_taken_click,"));
    }

    #[test]
    fn a_move_is_none_of_the_hook_s_messages_and_a_left_handed_mouse_names_its_buttons_back() {
        use windows::Win32::UI::WindowsAndMessaging::{WM_MOUSEMOVE, WM_MOUSEWHEEL, WM_RBUTTONDOWN};
        assert_eq!((button_message(WM_MOUSEMOVE), button_message(WM_MOUSEWHEEL)), (None, None));
        assert_eq!(button_message(WM_RBUTTONDOWN), Some((Some(ChordButton::Right), true)));
        assert_eq!(swapped(ChordButton::Left, true), ChordButton::Right);
        assert_eq!(swapped(ChordButton::Middle, true), ChordButton::Middle);
        assert_eq!(swapped(ChordButton::Left, false), ChordButton::Left);
    }
}
