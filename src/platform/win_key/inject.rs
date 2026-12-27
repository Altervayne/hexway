//! The masking injection (Sable 6.3): the keys the hook puts back into the
//! system around a taken Windows key release, and the mark that makes its own
//! injected keys ignorable (WK-14) while every other injected key - an
//! on-screen keyboard's - counts like a real one.

// -- Std Imports --
use std::cell::RefCell;
use std::collections::VecDeque;
use std::time::{Duration, Instant};

// -- Windows Imports --
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP, SendInput, VK_F24,
    VIRTUAL_KEY,
};

// -- Crate Imports --
use super::rules::{InjectedKey, VK_LWIN, VK_RWIN};
use crate::platform::input::OWN_INPUT_MARK;

const VK_LCONTROL: u32 = 0xA2;
const VK_LMENU: u32 = 0xA4;

/// Hexway's own injected keys are ignored for this long after their
/// injection, so the hook never answers its own masking (WK-14).
const OWN_INJECTION_WINDOW: Duration = Duration::from_millis(1500);

thread_local! {
    /// Hexway's own recent injections, oldest first: what the hook ignores.
    static OWN_INJECTIONS: RefCell<VecDeque<(u32, Instant)>> =
        const { RefCell::new(VecDeque::new()) };
}

/// Whether `vk` was injected by Hexway within the last second and a half.
fn is_own_injection(vk: u32) -> bool {
    OWN_INJECTIONS.with(|injections| {
        let mut injections = injections.borrow_mut();
        while injections
            .front()
            .is_some_and(|(_, at)| at.elapsed() > OWN_INJECTION_WINDOW)
        {
            injections.pop_front();
        }
        match injections.iter().position(|(injected, _)| *injected == vk) {
            Some(index) => {
                injections.remove(index);
                true
            }
            None => false,
        }
    })
}

/// Whether an injected key is Hexway's own: one this thread sent, or one any
/// other part of Hexway did, which carries its mark. Asked once for each event,
/// as it forgets the injection it finds.
pub(super) fn is_own_key(vk: u32, extra_information: usize) -> bool {
    is_own_injection(vk) || extra_information == OWN_INPUT_MARK
}

/// Whether Windows itself reports a Windows key down. In the hook it reflects
/// every earlier event, and Hexway never swallows a Win press.
pub(super) fn windows_key_down() -> bool {
    key_down(VK_LWIN) || key_down(VK_RWIN)
}

/// Whether Windows itself reports `vk` down. In the hook it reflects every
/// earlier event but not the current one, and never a press Hexway swallowed.
pub(super) fn key_down(vk: u32) -> bool {
    // SAFETY: reads the system's key state; no pointers.
    unsafe { GetAsyncKeyState(vk as i32) < 0 }
}

/// A key press and release, with Hexway's mark.
pub(super) fn inject_down_up(injected: InjectedKey) {
    inject_key(injected.vk, true);
    inject_key(injected.vk, false);
}

/// Whether the foreground window's program is one of `exclusions` (WK-8): a
/// full path or a file name, read case-insensitively.
pub(super) fn foreground_excluded(excluded: &[String]) -> bool {
    use windows::Win32::Foundation::CloseHandle;
    use windows::core::PWSTR;
    use windows::Win32::System::Threading::{
        OpenProcess, PROCESS_NAME_FORMAT, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
    };
    use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId};
    // SAFETY: plain queries about the foreground window and its process.
    unsafe {
        let foreground = GetForegroundWindow();
        if foreground.0.is_null() {
            return false;
        }
        let mut process = 0u32;
        let _ = GetWindowThreadProcessId(foreground, Some(&mut process));
        if process == 0 {
            return false;
        }
        let Ok(handle) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, process) else {
            return false;
        };
        let mut buffer = [0u16; 260];
        let mut length = buffer.len() as u32;
        // SAFETY: the handle is open and the buffer lives for the call.
        let read =
            QueryFullProcessImageNameW(handle, PROCESS_NAME_FORMAT(0), PWSTR(buffer.as_mut_ptr()), &mut length);
        // SAFETY: closes the handle this scope opened.
        let _ = CloseHandle(handle);
        if read.is_err() {
            return false;
        }
        crate::platform::foreign::is_listed_program(excluded, &String::from_utf16_lossy(&buffer[..length as usize]))
    }
}

/// Mask the swallowed Windows key release of `win_vk`: the modifiers and F24
/// go down, the Windows key comes up (so no app sees a solo release), the
/// chord fires its hotkey on the host, and everything comes back up in
/// reverse.
pub(super) fn mask_release(win_vk: u32) {
    for (vk, down) in [
        (VK_LCONTROL, true),
        (VK_LMENU, true),
        (win_vk, false),
        (u32::from(VK_F24.0), true),
        (u32::from(VK_F24.0), false),
        (VK_LMENU, false),
        (VK_LCONTROL, false),
    ] {
        inject_key(vk, down);
    }
}

/// Remember `vk` as Hexway's own injection, so the hook ignores it (WK-14).
fn note_injection(vk: u32) {
    OWN_INJECTIONS.with(|injections| injections.borrow_mut().push_back((vk, Instant::now())));
}

/// Inject one key event, marked as Hexway's own.
fn inject_key(vk: u32, down: bool) {
    note_injection(vk);
    let input = INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: VIRTUAL_KEY(vk as u16),
                wScan: 0,
                dwFlags: if down { Default::default() } else { KEYEVENTF_KEYUP },
                time: 0,
                dwExtraInfo: OWN_INPUT_MARK,
            },
        },
    };
    // SAFETY: one keyboard event; SendInput enqueues it and returns.
    unsafe {
        let _ = SendInput(&[input], size_of::<INPUT>() as i32);
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{OWN_INPUT_MARK, is_own_key, note_injection};

    #[test]
    fn a_marked_key_is_hexway_s_from_any_thread_and_an_on_screen_keyboard_s_is_not() {
        assert!(is_own_key(0x56, OWN_INPUT_MARK));
        assert!(!is_own_key(0x56, 0) && !is_own_key(0x56, 7));
        note_injection(0x56);
        assert!(is_own_key(0x56, OWN_INPUT_MARK), "this thread's own, forgotten with its event");
        assert!(!is_own_key(0x56, 0));
    }
}
