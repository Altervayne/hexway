//! The hook's callback, called with events made here and never installed: what
//! another thread of Hexway injects is not taken for the person's, and a taken
//! chord's held key goes no further.

// -- Std Imports --
use std::sync::{Arc, RwLock};

// -- Windows Imports --
use windows::Win32::Foundation::{LPARAM, LRESULT, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{
    HC_ACTION, KBDLLHOOKSTRUCT, KBDLLHOOKSTRUCT_FLAGS, LLKHF_INJECTED, WM_KEYDOWN, WM_KEYUP,
};

// -- Crate Imports --
use super::{CONTEXT, HookContext, RULES, keyboard_hook};
use crate::platform::input::OWN_INPUT_MARK;
use crate::platform::win_key::chords::{VK_V, WinChordMods};
use crate::platform::win_key::key_config::WinKeyConfig;
use crate::platform::win_key::rules::{HookGate, HookKey, HookRules, VK_LWIN};
use crate::platform::worker_wakeup::WorkerPoster;

fn config() -> WinKeyConfig {
    WinKeyConfig { open_start: true, shortcuts: true, quick_link: true, clipboard: true, repeat_wait: 1_200, exclusions: Vec::new() }
}

/// Whether the callback swallows the event.
fn swallowed(vk: u32, down: bool, flags: KBDLLHOOKSTRUCT_FLAGS, mark: usize, time: u32) -> bool {
    let event = KBDLLHOOKSTRUCT { vkCode: vk, scanCode: 0, flags, time, dwExtraInfo: mark };
    let message = if down { WM_KEYDOWN } else { WM_KEYUP };
    // SAFETY: a whole event that outlives the call; with no hook installed
    // the chain it passes on to is empty.
    let result = unsafe { keyboard_hook(HC_ACTION as i32, WPARAM(message as usize), LPARAM(&raw const event as isize)) };
    result == LRESULT(1)
}

#[test]
fn a_win_v_hexway_sends_from_another_thread_passes_untouched_to_windows() {
    RULES.with(|rules| *rules.borrow_mut() = HookRules::default());
    let config = Arc::new(RwLock::new(Arc::new(config())));
    CONTEXT.with(|context| *context.borrow_mut() = Some(HookContext { config, poster: WorkerPoster::nowhere() }));
    for (vk, down) in [(VK_LWIN, true), (VK_V, true), (VK_V, false), (VK_LWIN, false)] {
        assert!(!swallowed(vk, down, LLKHF_INJECTED, OWN_INPUT_MARK, 0), "{vk:#x} {down}");
        RULES.with(|rules| assert_eq!(*rules.borrow(), HookRules::default(), "nothing of it is followed"));
    }
    // The same press from an on-screen keyboard is followed.
    assert!(!swallowed(VK_LWIN, true, LLKHF_INJECTED, 0, 0));
    assert!(RULES.with(|rules| rules.borrow().win_down()));
}

#[test]
fn a_taken_chord_s_held_key_is_swallowed_with_win_up_and_a_paste_s_own_v_is_not() {
    let key = |vk, down| HookKey {
        vk,
        down,
        ours: false,
        win_held: true,
        already_down: false,
        modifiers_down: WinChordMods::default(),
        time: 100,
    };
    let none = KBDLLHOOKSTRUCT_FLAGS(0);
    RULES.with(|rules| {
        *rules.borrow_mut() = HookRules::default();
        for event in [key(VK_LWIN, true), key(VK_V, true), key(VK_LWIN, false)] {
            rules.borrow_mut().on_key(event, &config(), HookGate { take: true });
        }
    });
    assert!(swallowed(VK_V, true, none, 0, 600), "its repeat");
    // The masking chord's own Ctrl does not end it, nor is a pasted V taken.
    for (vk, down) in [(0xA2, true), (VK_V, true), (VK_V, false), (0xA2, false)] {
        assert!(!swallowed(vk, down, LLKHF_INJECTED, OWN_INPUT_MARK, 610), "{vk:#x} {down}");
    }
    assert!(swallowed(VK_V, true, none, 0, 633));
    assert!(swallowed(VK_V, false, none, 0, 650));
    assert!(!swallowed(VK_V, true, none, 0, 700), "the next press");
}
