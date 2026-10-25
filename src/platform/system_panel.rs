//! Windows' own panels that only a Win chord opens: clipboard history (Win+V),
//! the emoji panel (Win+.) and the notification center (Win+N, Windows'
//! documented way to it). The chord goes out as one batch of synthetic
//! key events, so no real key can land between its presses and releases, and
//! the Win key is always released last. The panel opens for the window in
//! front, so the caller hands the foreground back first.

// -- Windows Imports --
use windows::Win32::UI::Input::KeyboardAndMouse::{
    INPUT, INPUT_0, INPUT_KEYBOARD, KEYBD_EVENT_FLAGS, KEYBDINPUT, KEYEVENTF_EXTENDEDKEY,
    KEYEVENTF_KEYUP, SendInput, VIRTUAL_KEY, VK_LWIN, VK_OEM_PERIOD,
};

// -- Crate Imports --
use super::tray::{trace_click, watch_foreground_in_trace};
use super::{Error, most_recent_error_code};

/// A panel Windows opens from a Win chord.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SystemPanel {
    ClipboardHistory,
    Emoji,
    Notifications,
}

/// The virtual keys `V` and `N`.
const VK_V: u16 = 0x56;
const VK_N: u16 = 0x4E;

/// The chord's key events in order: each key as a virtual key code and
/// whether it is a release.
fn chord_events(panel: SystemPanel) -> [(u16, bool); 4] {
    let key = match panel {
        SystemPanel::ClipboardHistory => VK_V,
        SystemPanel::Emoji => VK_OEM_PERIOD.0,
        SystemPanel::Notifications => VK_N,
    };
    [
        (VK_LWIN.0, false),
        (key, false),
        (key, true),
        (VK_LWIN.0, true),
    ]
}

fn keyboard_input(key: u16, released: bool) -> INPUT {
    let mut flags = KEYBD_EVENT_FLAGS(0);
    if key == VK_LWIN.0 {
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
                dwExtraInfo: 0,
            },
        },
    }
}

/// Open `panel` for the window in front. A batch Windows takes only in part
/// (a foreground window running as administrator refuses it) has its keys
/// released again, so no key is left held down.
pub fn open_system_panel(panel: SystemPanel) -> Result<(), Error> {
    let events = chord_events(panel).map(|(key, released)| keyboard_input(key, released));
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
        let releases = chord_events(panel)
            .into_iter()
            .filter(|(_, released)| *released)
            .map(|(key, _)| keyboard_input(key, true))
            .collect::<Vec<_>>();
        // SAFETY: as above, over the release events alone.
        unsafe { SendInput(&releases, size) };
    }
    Err(Error::SystemPanelFailed(code))
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{SystemPanel, VK_N, VK_V, chord_events};
    use windows::Win32::UI::Input::KeyboardAndMouse::{VK_LWIN, VK_OEM_PERIOD};

    #[test]
    fn every_key_pressed_is_released_and_win_goes_last() {
        for panel in [SystemPanel::ClipboardHistory, SystemPanel::Emoji, SystemPanel::Notifications] {
            let events = chord_events(panel);
            assert_eq!(events[0], (VK_LWIN.0, false));
            assert_eq!(events[3], (VK_LWIN.0, true));
            for (key, released) in events {
                let partner = events
                    .iter()
                    .filter(|(other, up)| *other == key && *up != released);
                assert_eq!(partner.count(), 1, "{panel:?} {key:#x}");
            }
        }
    }

    #[test]
    fn clipboard_history_is_win_v_the_emoji_panel_win_period_and_notifications_win_n() {
        assert_eq!(
            chord_events(SystemPanel::ClipboardHistory)[1],
            (VK_V, false)
        );
        assert_eq!(
            chord_events(SystemPanel::Emoji)[1],
            (VK_OEM_PERIOD.0, false)
        );
        assert_eq!(chord_events(SystemPanel::Notifications)[1], (VK_N, false));
    }
}
