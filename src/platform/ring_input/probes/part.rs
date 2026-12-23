//! An actor's side of the stage: its part and settings come from its
//! environment, and what happens to it goes to its file, a line at a time with
//! the time it happened, so the lines of several actors can be put in order.
//! The file is opened once: a line then costs a slow machine little, and one
//! that cannot be said ends the actor instead of getting lost.

// -- Std Imports --
use std::fs::File;
use std::io::Write;
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::{Duration, Instant};

// -- Windows Imports --
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{KillTimer, PostMessageW, SetTimer, WM_APP, WM_TIMER};

// -- Crate Imports --
use super::{app_actor, pause, ring_actor, trace};
use crate::platform::milliseconds_since_boot;

/// Posted to an actor's window when the probe tells it to go.
pub(super) const GO: u32 = WM_APP + 0x0200;
/// Posted by the probe: say `settled` with this number once everything that
/// waited for the window has been handled.
pub(super) const SETTLE: u32 = WM_APP + 0x0201;
/// How an actor ends that cannot write its lines.
pub(super) const COULD_NOT_SPEAK: i32 = 70;
/// An actor nobody stopped ends after this long.
const LONGEST_PART: Duration = Duration::from_secs(900);
/// How long a window must have had nothing to handle to be settled.
const QUIET: u32 = 100;
/// The settling timers' ids start here, above any the windows use.
const SETTLE_TIMER: usize = 0x5000;

static FILE: Mutex<Option<File>> = Mutex::new(None);

/// Play the part the environment names; none when it names none.
pub(super) fn play_part() {
    let part = setting("HEXWAY_RING_PART");
    if part.is_empty() {
        return;
    }
    say(&format!("started {}", std::process::id()));
    let _ = crate::platform::enable_per_monitor_dpi_awareness();
    // Its error stream is closed, so a part that breaks says so to the probe.
    std::panic::set_hook(Box::new(|broken| say(&format!("broke: {broken}").replace('\n', " "))));
    match part.as_str() {
        "app" => app_actor::run(),
        "ring" => ring_actor::run(),
        _ => {}
    }
}

/// A setting of this actor, empty when unset.
pub(super) fn setting(name: &str) -> String {
    std::env::var(name).unwrap_or_default()
}

fn own_file(extension: &str) -> PathBuf {
    PathBuf::from(setting("HEXWAY_RING_STAGE")).join(format!("{}.{extension}", setting("HEXWAY_RING_NAME")))
}

/// Say one line to the probe.
pub(super) fn say(line: &str) {
    say_at(milliseconds_since_boot(), line);
}

/// As `say`, of something that happened at `time`.
pub(super) fn say_at(time: u64, line: &str) {
    let whole = format!("{time} {line}\n");
    let mut file = FILE.lock().unwrap_or_else(|broken| broken.into_inner());
    let until = Instant::now() + Duration::from_secs(2);
    while file.is_none() {
        *file = std::fs::OpenOptions::new().create(true).append(true).open(own_file("txt")).ok();
        if file.is_none() && Instant::now() >= until {
            std::process::exit(COULD_NOT_SPEAK);
        }
        if file.is_none() {
            pause(20);
        }
    }
    let written = file.as_mut().is_some_and(|file| file.write_all(whole.as_bytes()).is_ok());
    if !written {
        std::process::exit(COULD_NOT_SPEAK);
    }
}

/// Say the window is up, and heed the probe's words from now on.
pub(super) fn say_ready(window: HWND) {
    let bits = window.0 as isize;
    std::thread::spawn(move || {
        let (stop, go, started) = (own_file("stop"), own_file("go"), Instant::now());
        while !stop.exists() && started.elapsed() < LONGEST_PART {
            if std::fs::remove_file(&go).is_ok() {
                // SAFETY: posts to a window of this process.
                let _ = unsafe { PostMessageW(Some(HWND(bits as *mut core::ffi::c_void)), GO, WPARAM(0), LPARAM(0)) };
            }
            pause(20);
        }
        std::process::exit(0);
    });
    say(&format!("ready {bits}"));
}

/// Answer the probe's `SETTLE`. Windows makes a timer's message only when the
/// window has no posted message and no input left, so by then all of it was
/// handled. Returns whether `message` was one of these.
pub(super) fn settles(window: HWND, message: u32, wparam: WPARAM) -> bool {
    match message {
        SETTLE => {
            // SAFETY: a timer of this thread's own window.
            unsafe { SetTimer(Some(window), SETTLE_TIMER + wparam.0, QUIET, None) };
        }
        WM_TIMER if wparam.0 >= SETTLE_TIMER => {
            // SAFETY: ends that timer.
            let _ = unsafe { KillTimer(Some(window), wparam.0) };
            trace::tell();
            say(&format!("settled {}", wparam.0 - SETTLE_TIMER));
        }
        _ => return false,
    }
    true
}
