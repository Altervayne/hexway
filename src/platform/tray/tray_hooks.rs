//! The tray thread's two event hooks: the foreground hook, and the hook on
//! Explorer's own z-order changes, with the look at the tray windows each
//! one leads to.

// -- Windows Imports --
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Accessibility::{HWINEVENTHOOK, SetWinEventHook, UnhookWinEvent};
use windows::Win32::UI::WindowsAndMessaging::{
    EVENT_OBJECT_REORDER, PostQuitMessage, WINEVENT_OUTOFCONTEXT, WINEVENT_SKIPOWNPROCESS,
};

// -- Crate Imports --
use super::shell_trays::look;
use super::tray_events::perform;
use super::tray_thread::with_thread;
use crate::platform::foreign::window_process;
use crate::platform::callback_guard::caught;

pub(super) unsafe extern "system" fn foreground_changed(
    _hook: HWINEVENTHOOK,
    _event: u32,
    _window: HWND,
    _object: i32,
    _child: i32,
    _thread: u32,
    _time: u32,
) {
    if caught(look_again_soon).is_none() {
        // SAFETY: ends this thread's own loop: the role is given back.
        unsafe { PostQuitMessage(0) };
    }
}

/// Hook the z-order changes of the Explorer that owns Explorer's tray
/// window, again when that is another process after a restart. Hexway's own
/// raises are never heard.
pub(super) fn follow_explorer_reorders() {
    let wanted = with_thread(|state| state.explorer.find().and_then(window_process)).flatten().unwrap_or(0);
    let Some((current, hook)) = with_thread(|state| (state.reorder_process, state.reorder_hook)) else {
        return;
    };
    if wanted == current {
        return;
    }
    // SAFETY: the hook this thread set, removed once; then an out-of-context
    // hook on Explorer's process alone, with a callback that only looks.
    let new_hook = unsafe {
        if !hook.is_invalid() {
            let _ = UnhookWinEvent(hook);
        }
        if wanted == 0 {
            HWINEVENTHOOK::default()
        } else {
            SetWinEventHook(
                EVENT_OBJECT_REORDER,
                EVENT_OBJECT_REORDER,
                None,
                Some(explorer_reordered),
                wanted,
                0,
                WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS,
            )
        }
    };
    with_thread(|state| {
        state.reorder_hook = new_hook;
        state.reorder_process = if new_hook.is_invalid() { 0 } else { wanted };
    });
}

unsafe extern "system" fn explorer_reordered(
    _hook: HWINEVENTHOOK,
    _event: u32,
    _window: HWND,
    _object: i32,
    _child: i32,
    _thread: u32,
    _time: u32,
) {
    let looked = caught(|| {
        let actions = with_thread(|state| {
            let seen = look(state.windows.tray, &mut state.explorer);
            let now = state.now();
            state.role.reordered(seen, now)
        });
        perform(actions.unwrap_or_default());
    });
    if looked.is_none() {
        // SAFETY: ends this thread's own loop: the role is given back.
        unsafe { PostQuitMessage(0) };
    }
}

/// Look at the tray windows now and twice more: the foreground changed, or
/// the app changed Explorer's taskbar.
pub(super) fn look_again_soon() {
    let actions = with_thread(|state| {
        let seen = look(state.windows.tray, &mut state.explorer);
        let now = state.now();
        state.role.foreground_changed(seen, now)
    });
    perform(actions.unwrap_or_default());
}
