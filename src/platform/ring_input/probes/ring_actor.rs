//! Hexway's part: a process that owns a hotkey, the ring's two hooks and a
//! stand-in for the ring's window, a topmost one over the whole screen that
//! never takes the focus. It never injects anything but the remedy it is
//! told to try. Its settings:
//!
//! - `RING_PICK`: what picks the app (`released`, `number`, `up`, `click`,
//!   `go`); `RING_TARGET`: that app's window; `RING_REMEDY`: what comes before
//!   the switch (`none`, `blank`, `chord`).
//! - `RING_BUTTON`: the side button taken; `RING_GATE` = `closed` leaves it to
//!   the app; `RING_CLICKS` = 1 marks clicks as a recording does.
//! - `RING_LATE`: how long the hook waits after the hotkey; `RING_ENTER_CLOSES`
//!   = 1; `RING_WIN` = `hook` or `shortcut` (the hotkey is then Win+F9).
//! - `RING_MOVES` = 1 says where each mouse move over the ring is;
//!   `RING_BURN` = 1 adds a mouse hook of a known cost.
//! - What `GO` does with `RING_PICK` unset: `RING_GO` = `stall` or `cpu`.

// -- Std Imports --
use std::cell::RefCell;

// -- Windows Imports --
use windows::Win32::Foundation::{FILETIME, HANDLE, HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::Threading::GetThreadTimes;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, HOT_KEY_MODIFIERS, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP,
    MOD_ALT, MOD_CONTROL, MOD_NOREPEAT, MOD_WIN, RegisterHotKey, SendInput, VIRTUAL_KEY,
    VK_F9, VK_F24, VK_LCONTROL, VK_LMENU,
};
use windows::Win32::UI::WindowsAndMessaging::{
    DefWindowProcW, MA_NOACTIVATE, SW_HIDE, SW_SHOWNA, ShowWindow, WM_HOTKEY, WM_LBUTTONUP, WM_MOUSEACTIVATE,
    WM_MOUSEMOVE, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};

// -- Crate Imports --
use super::app_actor::{make_window, pump};
use super::part::{GO, say, say_ready, setting, settles};
use super::{burn, pause};
use crate::config::{HotkeyChord, HotkeyKey};
use crate::platform::input::OWN_INPUT_MARK;
use crate::platform::reserved_messages::WATCH_SIGNAL_MESSAGE;
use crate::platform::ring_input::button_hook::{RingButtonHook, claim_front};
use crate::platform::ring_input::hook_thread::HookThread;
use crate::platform::ring_input::keys_hook::RingKeysHook;
use crate::platform::ring_input::{RingInput, RingKey, RingPresses, SideButton};
use crate::platform::worker_wakeup::WorkerPoster;
use crate::platform::{
    ClickSource, WinKeyConfig, WinKeyHook, bring_forward, enumerate_monitors, foreign_window, runs_elevated,
    start_win_key_hook, take_pressed_win_chords,
};

const SHORTCUT_ID: usize = 1;
const REMEDY_ID: usize = 2;
const SHORTCUT: HotkeyChord = HotkeyChord { control: true, alt: true, shift: false, key: HotkeyKey::Function(9) };

struct Ring {
    window: HWND,
    keys: RingKeysHook,
    button: RingButtonHook,
    clicks: Option<ClickSource>,
    burning: Option<HookThread>,
    _win_key: Option<WinKeyHook>,
    open: bool,
}

thread_local! {
    static RING: RefCell<Option<Ring>> = const { RefCell::new(None) };
}

pub(super) fn run() {
    let monitors = enumerate_monitors().expect("the screens");
    let screen = monitors.iter().find(|monitor| monitor.is_primary).expect("a primary screen").bounds;
    let window = make_window(WS_POPUP, WS_EX_NOACTIVATE | WS_EX_TOPMOST | WS_EX_TOOLWINDOW, screen, Some(ring_procedure));
    let poster = WorkerPoster::for_bits(window.0 as isize);
    let win = setting("RING_WIN");
    let main = if win == "shortcut" { MOD_WIN } else { MOD_CONTROL | MOD_ALT };
    register(window, SHORTCUT_ID, main, VK_F9);
    // The Windows key's hook injects this chord itself, to mask what it takes.
    register(window, REMEDY_ID, MOD_CONTROL | MOD_ALT, VK_F24);
    // The Windows key's hook is there first, as in Hexway.
    let _win_key = (!win.is_empty()).then(|| {
        let config = WinKeyConfig { open_start: true, shortcuts: true, quick_link: false, clipboard: false, repeat_wait: 1_200, exclusions: Vec::new() };
        start_win_key_hook(config, poster).expect("the Windows key's hook")
    });
    let clicks = (setting("RING_CLICKS") == "1").then(|| ClickSource::start().expect("the click hook"));
    let mut button = RingButtonHook::new(poster);
    button.set_gate(setting("RING_GATE") != "closed", false);
    let chosen = match setting("RING_BUTTON").as_str() {
        "back" => Some(SideButton::Back),
        "forward" => Some(SideButton::Forward),
        _ => None,
    };
    assert!(button.choose(RingPresses { side: chosen, click: None }), "the side button's hook");
    let burning = (setting("RING_BURN") == "1").then(burn::start);
    let ring = Ring { window, keys: RingKeysHook::new(poster), button, clicks, burning, _win_key, open: false };
    RING.with(|cell| *cell.borrow_mut() = Some(ring));
    say(&format!("elevated {}", runs_elevated()));
    // The hooks' threads install them on their own time.
    pause(200);
    say_ready(window);
    pump();
}

fn register(window: HWND, id: usize, modifiers: HOT_KEY_MODIFIERS, key: VIRTUAL_KEY) {
    // SAFETY: a window of this thread; the hotkey ends with the process.
    let registered = unsafe { RegisterHotKey(Some(window), id as i32, modifiers | MOD_NOREPEAT, u32::from(key.0)) };
    registered.expect("a hotkey nobody else holds");
}

fn with_ring(run: impl FnOnce(&mut Ring)) {
    RING.with(|cell| {
        if let Ok(mut cell) = cell.try_borrow_mut() {
            if let Some(ring) = cell.as_mut() {
                run(ring);
            }
        }
    });
}

impl Ring {
    fn show(&mut self, shortcut: Option<HotkeyChord>) {
        self.open = true;
        assert!(self.keys.open(shortcut, shortcut.is_some(), None), "the ring's keyboard hook");
        // SAFETY: shows this thread's own window without activating it.
        let _ = unsafe { ShowWindow(self.window, SW_SHOWNA) };
        say("opened");
    }

    fn hide(&mut self) {
        self.open = false;
        self.keys.close();
        // SAFETY: hides this thread's own window.
        let _ = unsafe { ShowWindow(self.window, SW_HIDE) };
        say("closed");
    }

    fn on_shortcut(&mut self) {
        // SAFETY: reads the system's key state; no pointers.
        let down = unsafe { GetAsyncKeyState(i32::from(VK_F9.0)) } < 0;
        say(&format!("hotkey, its key reads down: {down}"));
        if self.open {
            return self.hide();
        }
        pause(setting("RING_LATE").parse().unwrap_or(0));
        self.show(Some(SHORTCUT));
    }

    fn on_signal(&mut self) {
        for chord in take_pressed_win_chords() {
            say(&format!("winkey {chord:?}"));
        }
        for heard in self.button.take().into_iter().chain(self.keys.take()) {
            let picks = match heard.input {
                RingInput::ButtonDown(_) | RingInput::ClickDown(_) => {
                    say("heard button down");
                    self.show(None);
                    continue;
                }
                RingInput::ButtonUp(_) => ("heard button up".to_owned(), "up"),
                RingInput::ShortcutReleased(_) | RingInput::ShortcutWasUp => ("heard released".to_owned(), "released"),
                RingInput::Key(key @ RingKey::Digit(_)) => (format!("heard {key:?}"), "number"),
                RingInput::Key(key) => (format!("heard {key:?}"), ""),
                RingInput::OtherKey => ("heard another key".to_owned(), ""),
                RingInput::Unheard | RingInput::ButtonUnheard => ("heard nothing: no hook".to_owned(), ""),
            };
            say(&picks.0);
            let enter_closes = setting("RING_ENTER_CLOSES") == "1" && heard.input == RingInput::Key(RingKey::Enter);
            let shown_only = matches!(heard.input, RingInput::ButtonUp(_)) && setting("RING_PICK").is_empty();
            if enter_closes || shown_only || heard.input == RingInput::OtherKey {
                self.hide();
            }
            self.pick_by(picks.1);
        }
    }

    /// Run the pick when `gesture` is the one it waits for.
    fn pick_by(&mut self, gesture: &str) {
        if gesture.is_empty() || setting("RING_PICK") != gesture {
            return;
        }
        self.hide();
        match setting("RING_REMEDY").as_str() {
            "blank" => {
                claim_front();
                switch();
            }
            // The switch follows as the chord comes back as a hotkey.
            "chord" => send(&remedy_chord()),
            _ => switch(),
        }
    }

    fn on_go(&mut self) {
        match setting("RING_GO").as_str() {
            "stall" => {
                say("stalls");
                pause(6_000);
                say("back");
            }
            "cpu" => {
                let burning = self.burning.as_ref().and_then(HookThread::handle);
                let timed = burning.or_else(|| self.button.thread_handle());
                say(&format!("cpu {}", timed.map_or(0, processor_time)));
            }
            _ if self.clicks.is_some() => {
                let marked = self.clicks.as_mut().map_or(0, |clicks| clicks.drain().len());
                say(&format!("marked {marked}"));
            }
            _ => self.pick_by("go"),
        }
    }
}

/// Switch to the target as the run paths do.
fn switch() {
    let target = setting("RING_TARGET").parse().ok().and_then(foreign_window).expect("the target");
    say(&format!("asked: {:?}", bring_forward(target)));
}

fn send(inputs: &[INPUT]) {
    // SAFETY: whole events; the call copies them.
    unsafe { SendInput(inputs, size_of::<INPUT>() as i32) };
}

/// Ctrl+Alt+F24, pressed and released: a hotkey of this process.
fn remedy_chord() -> Vec<INPUT> {
    [(VK_LCONTROL, true), (VK_LMENU, true), (VK_F24, true), (VK_F24, false), (VK_LMENU, false), (VK_LCONTROL, false)]
        .into_iter()
        .map(|(key, down)| {
            let flags = if down { Default::default() } else { KEYEVENTF_KEYUP };
            let ki = KEYBDINPUT { wVk: key, dwFlags: flags, dwExtraInfo: OWN_INPUT_MARK, ..Default::default() };
            INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki } }
        })
        .collect()
}

/// The processor time a thread has used, in 100-nanosecond units.
fn processor_time(thread: HANDLE) -> u64 {
    let mut times = [FILETIME::default(); 4];
    let [created, exited, kernel, user] = &mut times;
    // SAFETY: a thread of this process its owner still holds, and four locals.
    unsafe { GetThreadTimes(thread, created, exited, kernel, user) }.expect("own times");
    let units = |time: &FILETIME| u64::from(time.dwHighDateTime) << 32 | u64::from(time.dwLowDateTime);
    units(&times[2]) + units(&times[3])
}

extern "system" fn ring_procedure(window: HWND, message: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if settles(window, message, wparam) {
        return LRESULT(0);
    }
    match message {
        WM_HOTKEY if wparam.0 == SHORTCUT_ID => with_ring(Ring::on_shortcut),
        WM_HOTKEY if wparam.0 == REMEDY_ID => {
            if setting("RING_REMEDY") == "chord" {
                switch();
            }
        }
        WATCH_SIGNAL_MESSAGE => with_ring(Ring::on_signal),
        GO => with_ring(Ring::on_go),
        WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as isize),
        WM_MOUSEMOVE if setting("RING_MOVES") == "1" => say(&format!("moved to {}", lparam.0 & 0xFFFF)),
        WM_LBUTTONUP => {
            say("clicked");
            with_ring(|ring| ring.pick_by("click"));
        }
        // SAFETY: the default handling of a message this window received.
        _ => return unsafe { DefWindowProcW(window, message, wparam, lparam) },
    }
    LRESULT(0)
}
