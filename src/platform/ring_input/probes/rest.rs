//! The desktop comes to rest before the first probe: a machine just signed in
//! to is busy starting its own programs, which take the front and hold up
//! everything the probes wait for. A first actor is then shown, clicked and
//! ended, so the program has been read and let through once.

// -- Std Imports --
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

// -- Windows Imports --
use windows::Win32::UI::WindowsAndMessaging::GetShellWindow;

// -- Crate Imports --
use super::stage::Stage;
use super::{hands, pause};
use crate::platform::{CpuLoadSampler, sample_system_memory_load};

/// The desktop is at rest after this many seconds in a row with the same
/// window in front and the processor at most `BUSY` percent used.
const SECONDS: u32 = 10;
const BUSY: u8 = 40;
const LONGEST_WAIT: Duration = Duration::from_secs(240);

/// Wait for the desktop to be at rest and show a first actor, once per run.
pub(super) fn wait_for_rest() {
    static DONE: AtomicBool = AtomicBool::new(false);
    if DONE.swap(true, Ordering::Relaxed) {
        return;
    }
    println!();
    let started = Instant::now();
    let (mut processor, mut front, mut quiet) = (CpuLoadSampler::new(), hands::in_front(), 0);
    while quiet < SECONDS {
        pause(1_000);
        let (busy, now) = (processor.sample(), hands::in_front());
        // SAFETY: reads which window is the desktop.
        let shell = !unsafe { GetShellWindow() }.0.is_null();
        quiet = if shell && busy <= BUSY && now == front { quiet + 1 } else { 0 };
        front = now;
        if started.elapsed() >= LONGEST_WAIT {
            println!(
                "  WARNING: no rest within {LONGEST_WAIT:?}: {busy} % busy, a desktop: {shell}, in front {}",
                hands::describe(now)
            );
            break;
        }
    }
    println!(
        "  the desktop was left {:.0?} to rest, {} % of its memory is taken, in front is {}",
        started.elapsed(),
        sample_system_memory_load(),
        hands::describe(front)
    );
    let (stage, casting) = (Stage::new(), Instant::now());
    let first = stage.cast("first", "app", &[]);
    println!("  a first window took {:.1?} to show", casting.elapsed());
    hands::click_into(first.window);
}
