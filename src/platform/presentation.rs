//! Whether the person is presenting, read only and as Windows says it:
//! Windows' presentation mode, as its notification state reports, or a
//! screen duplicated onto another, which a display source driving two or
//! more active monitors shows. A fullscreen window is not presenting: bars
//! already step aside for it.

// -- Windows Imports --
use windows::Win32::Graphics::Gdi::{
    DISPLAY_DEVICE_ACTIVE, DISPLAY_DEVICE_ATTACHED_TO_DESKTOP, DISPLAY_DEVICEW, EnumDisplayDevicesW,
};
use windows::Win32::UI::Shell::{
    QUNS_PRESENTATION_MODE, QUNS_RUNNING_D3D_FULL_SCREEN, SHQueryUserNotificationState,
};
use windows::core::PCWSTR;

/// The most display sources and monitors per source read.
const MOST_DEVICES: u32 = 32;

/// Whether one of the sources drives two or more active monitors.
fn duplicated(active_per_source: &[usize]) -> bool {
    active_per_source.iter().any(|count| *count >= 2)
}

fn display_device(parent: PCWSTR, index: u32) -> Option<DISPLAY_DEVICEW> {
    let mut device = DISPLAY_DEVICEW {
        cb: std::mem::size_of::<DISPLAY_DEVICEW>() as u32,
        ..DISPLAY_DEVICEW::default()
    };
    // SAFETY: `device` is sized in its `cb`; `parent` is null or a
    // NUL-terminated device name that outlives the call.
    unsafe { EnumDisplayDevicesW(parent, index, &mut device, 0) }.as_bool().then_some(device)
}

/// How many active monitors each source on the desktop drives.
fn active_monitors_per_source() -> Vec<usize> {
    let mut counts = Vec::new();
    for index in 0..MOST_DEVICES {
        let Some(source) = display_device(PCWSTR::null(), index) else {
            break;
        };
        if source.StateFlags & DISPLAY_DEVICE_ATTACHED_TO_DESKTOP != DISPLAY_DEVICE_ATTACHED_TO_DESKTOP {
            continue;
        }
        let name = source.DeviceName;
        let active = (0..MOST_DEVICES)
            .map_while(|monitor| display_device(PCWSTR(name.as_ptr()), monitor))
            .filter(|monitor| monitor.StateFlags & DISPLAY_DEVICE_ACTIVE == DISPLAY_DEVICE_ACTIVE)
            .count();
        counts.push(active);
    }
    counts
}

/// Whether Windows says the person is presenting, or a screen is
/// duplicated. A state Windows does not answer reads as not presenting.
pub fn presenting_now() -> bool {
    // SAFETY: a query with no arguments.
    let mode = unsafe { SHQueryUserNotificationState() }.is_ok_and(|state| state == QUNS_PRESENTATION_MODE);
    mode || duplicated(&active_monitors_per_source())
}

/// Whether an app runs in exclusive fullscreen, as its notification state
/// says: a top-most window over it would knock it out of its mode. A state
/// Windows does not answer reads as none.
pub fn exclusive_fullscreen_now() -> bool {
    // SAFETY: a query with no arguments.
    unsafe { SHQueryUserNotificationState() }.is_ok_and(|state| state == QUNS_RUNNING_D3D_FULL_SCREEN)
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::duplicated;

    #[test]
    fn a_source_on_two_monitors_is_a_duplicate_and_extended_screens_are_not() {
        assert!(duplicated(&[2]));
        assert!(duplicated(&[1, 3]));
        assert!(!duplicated(&[1, 1, 1]));
        assert!(!duplicated(&[]));
        assert!(!duplicated(&[0, 1]));
    }
}
