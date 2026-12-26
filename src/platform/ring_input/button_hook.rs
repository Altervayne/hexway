//! The mouse hook that gives the ring a side button. Its thread exists only
//! while the setting names a button, so nothing can be taken while it is off.
//! Every mouse move of the session passes through the callback: for any
//! message but a side button's it compares the message and passes on. The
//! host closes the gate while a fullscreen app is in front, so the button goes
//! to that app; no window is ever asked from here.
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
    GetAsyncKeyState, INPUT, INPUT_0, INPUT_MOUSE, MOUSEEVENTF_MOVE, MOUSEINPUT, SendInput, VK_XBUTTON1, VK_XBUTTON2,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, LLMHF_INJECTED, MSLLHOOKSTRUCT, WH_MOUSE_LL, WM_XBUTTONDOWN, WM_XBUTTONUP, XBUTTON1, XBUTTON2,
};

// -- Crate Imports --
use super::button_rules::{ButtonEvent, ButtonOrder, ButtonRules};
use super::desktop_watch::DesktopWatch;
use super::hook_thread::{HookJob, HookThread, wake_own_thread};
use super::shared::{Shared, say_now, with_shared};
use super::{RingHeard, RingInput, SideButton};
use crate::platform::input::{OWN_INPUT_MARK, PhysicalPoint};
use crate::platform::milliseconds_since_boot;
use crate::platform::worker_wakeup::WorkerPoster;

thread_local! {
    static RULES: Cell<ButtonRules> = Cell::new(ButtonRules::default());
}

/// The side button's hook. Kept for the whole run, it costs nothing while no
/// button is chosen.
pub struct RingButtonHook {
    shared: Arc<Shared>,
    order: ButtonOrder,
    thread: Option<HookThread>,
}

impl RingButtonHook {
    /// A hook that wakes `poster`'s window. No button is chosen, the gate is
    /// closed, and nothing is installed yet.
    pub fn new(poster: WorkerPoster) -> RingButtonHook {
        let shared = Shared::new(poster);
        RingButtonHook { shared, order: ButtonOrder::default(), thread: None }
    }

    /// Follow the setting: hear `button`, or with `None` end the hook, once a
    /// press it took is released. Returns `false` when no hook can run; one
    /// Windows refuses later says `ButtonUnheard`: choosing it again tries
    /// anew.
    pub fn choose(&mut self, button: Option<SideButton>) -> bool {
        self.order.button = button;
        self.publish();
        if button.is_none() {
            if let Some(thread) = &self.thread {
                thread.let_go();
            }
            return true;
        }
        self.shared.keep_running(&mut self.thread, job())
    }

    /// Whether the ring may take the button now. Closed, a new press goes to
    /// the app in front, with its release.
    pub fn set_gate(&mut self, open: bool) {
        self.order.open = open;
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
        look: || {},
        holds: || RULES.get().holds(),
        put_back: || say_ended(|rules| rules.hook_put_back(is_down)),
        forget: || say_ended(ButtonRules::forget),
        lost: || say_now(RingInput::ButtonUnheard),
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
fn is_down(button: SideButton) -> bool {
    let key = match button {
        SideButton::Back => VK_XBUTTON1,
        SideButton::Forward => VK_XBUTTON2,
    };
    // SAFETY: reads the system's key state; no pointers.
    unsafe { GetAsyncKeyState(i32::from(key.0)) < 0 }
}

/// The low-level mouse hook: passes everything but a side button's messages
/// on at once.
unsafe extern "system" fn mouse_hook(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    let message = wparam.0 as u32;
    if code >= 0 && matches!(message, WM_XBUTTONDOWN | WM_XBUTTONUP) {
        // SAFETY: Windows hands an MSLLHOOKSTRUCT with every mouse event,
        // valid for the call.
        let event = unsafe { &*(lparam.0 as *const MSLLHOOKSTRUCT) };
        let taken = side_button_taken(event, message == WM_XBUTTONDOWN);
        // The virtual keys of the two side buttons are 5 and 6.
        #[cfg(test)]
        super::probes::note(4 + (event.mouseData >> 16), message == WM_XBUTTONDOWN, taken, event.time);
        if taken {
            return LRESULT(1);
        }
    }
    // SAFETY: passes the event on as it came.
    unsafe { CallNextHookEx(None, code, wparam, lparam) }
}

/// Decide a side button's message, and say what the ring takes of it.
fn side_button_taken(event: &MSLLHOOKSTRUCT, down: bool) -> bool {
    // The high word of `mouseData` names the button.
    let button = match (event.mouseData >> 16) as u16 {
        XBUTTON1 => SideButton::Back,
        XBUTTON2 => SideButton::Forward,
        _ => return false,
    };
    let mut taken = false;
    with_shared(|shared| {
        let now = milliseconds_since_boot();
        let event = ButtonEvent {
            button,
            down,
            ours: event.flags & LLMHF_INJECTED != 0 && event.dwExtraInfo == OWN_INPUT_MARK,
            stalled: shared.stalled(now),
            at: PhysicalPoint { x: event.pt.x, y: event.pt.y },
        };
        let mut rules = RULES.get();
        let directive = rules.on_button(event, ButtonOrder::unpack(shared.order()));
        RULES.set(rules);
        if let Some(input) = directive.say {
            shared.say(now, input);
        }
        if directive.swallow && !down {
            wake_own_thread();
        }
        taken = directive.swallow;
    });
    taken
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{RingButtonHook, tells_release};
    use crate::platform::input::PhysicalPoint;
    use crate::platform::ring_input::{RingHeard, RingInput};
    use crate::platform::worker_wakeup::WorkerPoster;

    #[test]
    fn with_the_setting_off_no_thread_runs_whatever_the_gate_says() {
        let mut hook = RingButtonHook::new(WorkerPoster::nowhere());
        hook.set_gate(true);
        assert!(hook.choose(None));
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
}
