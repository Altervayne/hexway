//! A mouse hook of a known cost, so probe e can prove that its measurement
//! would see an expensive one.

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Windows Imports --
use windows::Win32::Foundation::{LPARAM, LRESULT, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{CallNextHookEx, WH_MOUSE_LL};

// -- Crate Imports --
use crate::platform::ring_input::hook_thread::{HookJob, HookThread};

/// What it burns for each mouse message.
pub(super) const COST: Duration = Duration::from_micros(100);

pub(super) fn start() -> HookThread {
    let job = HookJob {
        name: "ring-probe-burn",
        kind: WH_MOUSE_LL,
        procedure: burning_hook,
        look: || {},
        holds: || false,
        beside: || None,
        put_back: || {},
        forget: || {},
        lost: || {},
    };
    HookThread::start(job, || {}).expect("a hook's thread")
}

unsafe extern "system" fn burning_hook(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    let started = Instant::now();
    while started.elapsed() < COST {
        std::hint::spin_loop();
    }
    // SAFETY: passes the event on as it came.
    unsafe { CallNextHookEx(None, code, wparam, lparam) }
}
