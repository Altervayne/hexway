//! Windows' "Show badges on taskbar apps": the `TaskbarBadges` DWORD under
//! `HKCU\Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced`, read
//! and never written. Absent or unreadable reads as on. It is read the first
//! time it is asked for and again on each `WM_SETTINGCHANGE` the host hears;
//! the switch governs overlay icons only, never progress.

// -- Std Imports --
use std::sync::atomic::{AtomicU8, Ordering};

// -- Windows Imports --
use windows::Win32::Foundation::ERROR_SUCCESS;
use windows::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW};
use windows::core::w;

/// The switch as last read: not yet, on, or off.
const UNREAD: u8 = 0;
const ON: u8 = 1;
const OFF: u8 = 2;
static SWITCH: AtomicU8 = AtomicU8::new(UNREAD);

/// Whether Windows shows apps' overlay icons on the taskbar.
pub fn taskbar_badges_shown() -> bool {
    match SWITCH.load(Ordering::Relaxed) {
        UNREAD => {
            let shown = read_switch();
            SWITCH.store(if shown { ON } else { OFF }, Ordering::Relaxed);
            shown
        }
        held => held == ON,
    }
}

/// Read the switch again after a setting changed. Returns whether it is not
/// what was read before.
pub(in crate::platform) fn reread_taskbar_badges() -> bool {
    let read = if read_switch() { ON } else { OFF };
    let before = SWITCH.swap(read, Ordering::Relaxed);
    before != UNREAD && before != read
}

fn read_switch() -> bool {
    let mut value = 0u32;
    let mut size = size_of::<u32>() as u32;
    // SAFETY: static key and value names; a u32 whose size is passed.
    let read = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            w!("Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\Advanced"),
            w!("TaskbarBadges"),
            RRF_RT_REG_DWORD,
            None,
            Some((&mut value as *mut u32).cast()),
            Some(&mut size),
        )
    };
    read != ERROR_SUCCESS || value != 0
}
