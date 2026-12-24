//! Windows' own panels that only a Win chord opens: clipboard history (Win+V),
//! the emoji panel (Win+.) and the notification center (Win+N, Windows'
//! documented way to it), the desktop (Win+D, which shows the desktop and,
//! pressed again, brings the windows back) and the Run dialog (Win+R).
//!
//! The desktop and the Run dialog go first as Explorer's own tray commands,
//! posted to Explorer's `Shell_TrayWnd`: no key is involved, so a held
//! modifier cannot change them and a window in front running as
//! administrator cannot refuse them. The shell's own Show desktop and Run
//! commands ask the first `Shell_TrayWnd`, which is Hexway's while it holds
//! the tray role, so Explorer's is found by its process. With no Explorer
//! tray window, or once a tray command was found to open nothing this
//! session, they fall back to their chord.
//!
//! A chord goes out as one batch of synthetic key events, so no real key can
//! land between its presses and releases: Win goes down, every Ctrl, Alt or
//! Shift still held goes up (after Win, so an Alt release cannot open the
//! front window's menu), then the key, and Win is always released last. The
//! panel opens for the window in front, so the caller hands the foreground
//! back first.

// -- Windows Imports --
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::System::Threading::GetCurrentProcessId;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBD_EVENT_FLAGS, KEYBDINPUT, KEYEVENTF_EXTENDEDKEY,
    KEYEVENTF_KEYUP, SendInput, VIRTUAL_KEY, VK_LCONTROL, VK_LMENU, VK_LSHIFT, VK_LWIN, VK_OEM_PERIOD, VK_RCONTROL,
    VK_RMENU, VK_RSHIFT,
};
use windows::Win32::UI::WindowsAndMessaging::{FindWindowExW, GetWindowThreadProcessId, PostMessageW, WM_COMMAND};
use windows::core::{PCWSTR, w};

// -- Crate Imports --
use super::foreign::grant_foreground;
use super::input::OWN_INPUT_MARK;
use super::taskbar::{end_tray_command_look, note_tray_command, tray_commands_on};
use super::tray::{trace_click, watch_foreground_in_trace};
use super::{Error, most_recent_error_code};

/// A panel Windows opens from a Win chord.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SystemPanel {
    ClipboardHistory,
    Emoji,
    Notifications,
    Desktop,
    RunDialog,
}

/// The virtual keys `V`, `N`, `D` and `R`.
pub(super) const VK_V: u16 = 0x56;
const VK_N: u16 = 0x4E;
const VK_D: u16 = 0x44;
const VK_R: u16 = 0x52;

/// The modifiers released before a chord, each side on its own.
const MODIFIERS: [VIRTUAL_KEY; 6] = [VK_LCONTROL, VK_RCONTROL, VK_LMENU, VK_RMENU, VK_LSHIFT, VK_RSHIFT];

/// Explorer's tray commands, undocumented: the ids its taskbar's own Show
/// desktop corner and Run item send to its `Shell_TrayWnd`.
const TRAY_RUN_DIALOG: usize = 401;
const TRAY_TOGGLE_DESKTOP: usize = 407;

// ##########
// # Chords #
// ##########

/// The chord's key: its virtual key code.
fn chord_key(panel: SystemPanel) -> u16 {
    match panel {
        SystemPanel::ClipboardHistory => VK_V,
        SystemPanel::Emoji => VK_OEM_PERIOD.0,
        SystemPanel::Notifications => VK_N,
        SystemPanel::Desktop => VK_D,
        SystemPanel::RunDialog => VK_R,
    }
}

/// The chord's key events in order, with `held` the modifiers still down:
/// each key as a virtual key code and whether it is a release.
fn chord_events(panel: SystemPanel, held: &[u16]) -> Vec<(u16, bool)> {
    let key = chord_key(panel);
    let mut events = vec![(VK_LWIN.0, false)];
    events.extend(held.iter().map(|modifier| (*modifier, true)));
    events.extend([(key, false), (key, true), (VK_LWIN.0, true)]);
    events
}

/// The modifiers down right now.
pub(super) fn held_modifiers() -> Vec<u16> {
    MODIFIERS
        .iter()
        // SAFETY: reads one key's state; no pointer is passed.
        .filter(|modifier| unsafe { GetAsyncKeyState(i32::from(modifier.0)) } < 0)
        .map(|modifier| modifier.0)
        .collect()
}

pub(super) fn keyboard_input(key: u16, released: bool) -> INPUT {
    let mut flags = KEYBD_EVENT_FLAGS(0);
    if [VK_LWIN.0, VK_RCONTROL.0, VK_RMENU.0].contains(&key) {
        flags |= KEYEVENTF_EXTENDEDKEY;
    }
    if released {
        flags |= KEYEVENTF_KEYUP;
    }
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: VIRTUAL_KEY(key),
                wScan: 0,
                dwFlags: flags,
                time: 0,
                dwExtraInfo: OWN_INPUT_MARK,
            },
        },
    }
}

// ################
// # Tray command #
// ################

/// The tray command that opens `panel`, when Explorer has one.
fn tray_command(panel: SystemPanel) -> Option<usize> {
    match panel {
        SystemPanel::Desktop => Some(TRAY_TOGGLE_DESKTOP),
        SystemPanel::RunDialog => Some(TRAY_RUN_DIALOG),
        SystemPanel::ClipboardHistory | SystemPanel::Emoji | SystemPanel::Notifications => None,
    }
}

/// Explorer's `Shell_TrayWnd`, the first of that class another process
/// owns, and that process.
fn explorer_tray_window() -> Option<(HWND, u32)> {
    // SAFETY: a call with no arguments that reads this process's id.
    let own = unsafe { GetCurrentProcessId() };
    let mut after: Option<HWND> = None;
    // SAFETY: a static class name; `after` is a window the search named.
    while let Ok(window) = unsafe { FindWindowExW(None, after, w!("Shell_TrayWnd"), PCWSTR::null()) } {
        after = Some(window);
        let mut owner = 0u32;
        // SAFETY: a window the search just named, and an out process id.
        unsafe { GetWindowThreadProcessId(window, Some(&mut owner)) };
        if owner != 0 && owner != own {
            return Some((window, owner));
        }
    }
    None
}

/// Post `command` to Explorer's tray window, Explorer first allowed to take
/// the foreground for what it opens. Returns whether it was posted.
fn post_tray_command(command: usize) -> bool {
    let Some((window, explorer)) = explorer_tray_window() else {
        return false;
    };
    grant_foreground(explorer, "tray command", "explorer.exe");
    // SAFETY: a window the search named; the message carries no pointer.
    unsafe { PostMessageW(Some(window), WM_COMMAND, WPARAM(command), LPARAM(0)) }.is_ok()
}

// ########
// # Open #
// ########

/// Open `panel` for the window in front: by Explorer's tray command where it
/// has one, else by the chord. A batch Windows takes only in part (a
/// foreground window running as administrator refuses it) has its keys
/// released again, so no key is left held down.
pub fn open_system_panel(panel: SystemPanel) -> Result<(), Error> {
    if let Some(command) = tray_command(panel).filter(|_| tray_commands_on()) {
        // Noted first, so what was in front is read before Explorer acts.
        note_tray_command(panel);
        if post_tray_command(command) {
            trace_click(|| format!("{panel:?}: tray command {command} posted to Explorer"));
            return Ok(());
        }
        end_tray_command_look();
        trace_click(|| format!("{panel:?}: no Explorer tray window, the chord instead"));
    }
    let planned = chord_events(panel, &held_modifiers());
    let events: Vec<INPUT> = planned.iter().map(|(key, released)| keyboard_input(*key, *released)).collect();
    let size = std::mem::size_of::<INPUT>() as i32;
    // SAFETY: `events` is a live array of fully initialised keyboard inputs
    // and `size` is the size of one; the call copies them into the input
    // stream and keeps no pointer.
    let sent = unsafe { SendInput(&events, size) };
    trace_click(|| format!("{panel:?} chord: SendInput took {sent} of {}", events.len()));
    if panel == SystemPanel::Notifications {
        watch_foreground_in_trace();
    }
    if sent as usize == events.len() {
        return Ok(());
    }
    let code = most_recent_error_code();
    if sent > 0 {
        let key = chord_key(panel);
        let releases = [keyboard_input(key, true), keyboard_input(VK_LWIN.0, true)];
        // SAFETY: as above, over the chord's two releases alone.
        unsafe { SendInput(&releases, size) };
    }
    Err(Error::SystemPanelFailed(code))
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{SystemPanel, TRAY_RUN_DIALOG, TRAY_TOGGLE_DESKTOP, VK_D, VK_N, VK_R, VK_V, chord_events, tray_command};
    use windows::Win32::UI::Input::KeyboardAndMouse::{VK_LMENU, VK_LWIN, VK_OEM_PERIOD, VK_RCONTROL};

    const PANELS: [SystemPanel; 5] = [
        SystemPanel::ClipboardHistory,
        SystemPanel::Emoji,
        SystemPanel::Notifications,
        SystemPanel::Desktop,
        SystemPanel::RunDialog,
    ];

    #[test]
    fn every_key_pressed_is_released_and_win_goes_last() {
        for panel in PANELS {
            let events = chord_events(panel, &[]);
            assert_eq!(events.len(), 4);
            assert_eq!(events[0], (VK_LWIN.0, false));
            assert_eq!(events[3], (VK_LWIN.0, true));
            for (key, released) in &events {
                let partner = events
                    .iter()
                    .filter(|(other, up)| other == key && up != released);
                assert_eq!(partner.count(), 1, "{panel:?} {key:#x}");
            }
        }
    }

    #[test]
    fn a_held_modifier_goes_up_after_win_and_before_the_key() {
        let held = [VK_RCONTROL.0, VK_LMENU.0];
        let events = chord_events(SystemPanel::Desktop, &held);
        assert_eq!(
            events,
            [
                (VK_LWIN.0, false),
                (VK_RCONTROL.0, true),
                (VK_LMENU.0, true),
                (VK_D, false),
                (VK_D, true),
                (VK_LWIN.0, true),
            ],
            "Win+Ctrl+D would open a new virtual desktop"
        );
        assert!(events.iter().all(|(key, released)| *released || [VK_LWIN.0, VK_D].contains(key)), "no modifier goes down");
    }

    #[test]
    fn clipboard_history_is_win_v_the_emoji_panel_win_period_and_notifications_win_n() {
        let key = |panel| chord_events(panel, &[])[1];
        assert_eq!(key(SystemPanel::ClipboardHistory), (VK_V, false));
        assert_eq!(key(SystemPanel::Emoji), (VK_OEM_PERIOD.0, false));
        assert_eq!(key(SystemPanel::Notifications), (VK_N, false));
        assert_eq!(key(SystemPanel::Desktop), (VK_D, false));
        assert_eq!(key(SystemPanel::RunDialog), (VK_R, false));
    }

    #[test]
    fn only_the_desktop_and_run_go_by_explorer_s_tray_command() {
        assert_eq!(tray_command(SystemPanel::Desktop), Some(TRAY_TOGGLE_DESKTOP));
        assert_eq!(tray_command(SystemPanel::RunDialog), Some(TRAY_RUN_DIALOG));
        for panel in [SystemPanel::ClipboardHistory, SystemPanel::Emoji, SystemPanel::Notifications] {
            assert_eq!(tray_command(panel), None, "{panel:?} has only its chord");
        }
    }
}
