//! What only a live desktop can tell about the ring's hooks, run by hand in a
//! test machine: each probe plays the person with injected input, against
//! windows of its own in other processes, and ends with one line, `PROBE x
//! PASS` or `PROBE x FAIL`. They move the pointer, type, and put full-screen
//! windows up, so each refuses to run unless `HEXWAY_RING_PROBES` is set.
//!
//! The test program is all a test machine needs: `cargo test --lib --no-run`
//! names it. In the signed-in session, with Hexway not running:
//!
//! ```text
//! set HEXWAY_RING_PROBES=vm
//! hexway-HASH.exe ring_input::probes::probe_ --ignored --nocapture --test-threads=1
//! ```
//!
//! `probe_e` times the callback: build it with `cargo test --release`.
//!
//! The first probe of a run waits for the desktop to be at rest. A line that
//! does not hold is followed by the window in front and by what the actors and
//! the hooks saw last, in the order it happened: a key the hook passed on that
//! the app never got went to another window, not to the ring.
//!
//! `probe_b` needs a program run as administrator and starts its ring without
//! those rights; the others run without them. `HEXWAY_RING_PROBES=outside`
//! has `probe_a` wait for Ctrl+Alt+F9, held for half a second, from a person or
//! from the virtual machine's own keyboard instead of injecting it.
//!
//! Injected input passes the same hooks, hotkeys and focus rules as a
//! device's, and is sent by a process that is not the ring's, so the ring's is
//! granted nothing for sending it. What it cannot prove is that Windows treats
//! a device's input alike: only the outside run of `probe_a` does.

// Submodules.
mod actor;
mod app_actor;
mod burn;
mod elevated;
mod foreground;
mod hands;
mod keys;
mod mouse;
mod part;
mod rest;
mod ring_actor;
mod stage;
mod trace;

// -- Std Imports --
use std::time::Duration;

// -- Crate Imports --
use actor::Actor;
use crate::platform::{enable_per_monitor_dpi_awareness, running_hexways};
pub(super) use trace::note;

/// The most lines shown of what led to a failure.
const LAST_LINES: usize = 40;

/// Refuse to run anywhere but where the variable says so. Returns whether the
/// shortcut comes from outside.
fn on_test_machine() -> bool {
    let mode = std::env::var("HEXWAY_RING_PROBES").unwrap_or_default();
    assert!(
        matches!(mode.as_str(), "vm" | "outside"),
        "the probes type, click and move the pointer: set HEXWAY_RING_PROBES=vm on a test machine only"
    );
    assert!(running_hexways().is_empty(), "Hexway runs here: close it first, its own hooks would answer too");
    let _ = enable_per_monitor_dpi_awareness();
    rest::wait_for_rest();
    mode == "outside"
}

fn pause(milliseconds: u64) {
    std::thread::sleep(Duration::from_millis(milliseconds));
}

/// One probe's checks and its last line.
struct Report {
    probe: &'static str,
    failed: Vec<String>,
}

impl Report {
    fn new(probe: &'static str) -> Report {
        Report { probe, failed: Vec::new() }
    }

    /// Say whether `what` holds; when it does not, show what `actors` saw.
    fn check(&mut self, holds: bool, what: impl Into<String>, actors: &[&Actor]) {
        let what = what.into();
        println!("  {} {what}", if holds { "ok " } else { "BAD" });
        if !holds {
            show_what_happened(actors);
            self.failed.push(what);
        }
    }

    /// `app` must be the window in front, or keys go elsewhere whatever the
    /// ring does.
    fn check_front(&mut self, app: &Actor, when: &str, actors: &[&Actor]) {
        if hands::in_front() != app.window {
            self.check(false, format!("the app is in front {when}"), actors);
        }
    }

    /// Say the outcome; `found` is what it says when everything held.
    fn finish(self, found: &str) {
        if self.failed.is_empty() {
            println!("PROBE {} PASS: {found}", self.probe);
            return;
        }
        let failed = self.failed.join("; ");
        println!("PROBE {} FAIL: {failed}", self.probe);
        panic!("probe {} failed: {failed}", self.probe);
    }
}

/// The window in front, then the last lines of `actors` and of their hooks,
/// merged by the time each thing happened.
fn show_what_happened(actors: &[&Actor]) {
    println!("      in front: {}", hands::describe(hands::in_front()));
    let mut lines = Vec::new();
    for actor in actors {
        if !actor.settle() {
            println!("      {} does not answer", actor.name);
        }
        let own = actor.timed_lines().into_iter().filter(|(_, line)| !line.starts_with("settled"));
        lines.extend(own.map(|(time, line)| (time, format!("{}: {line}", actor.name))));
    }
    lines.sort_by_key(|(time, _)| *time);
    let last = lines.last().map_or(0, |(time, _)| *time);
    for (time, line) in &lines[lines.len().saturating_sub(LAST_LINES)..] {
        println!("      {:>7} ms  {line}", *time as i64 - last as i64);
    }
}

/// The other processes of a probe start here; run by hand it does nothing.
#[test]
#[ignore = "a probe's own window in a process of its own; started by the probes"]
fn actor() {
    part::play_part();
}

#[test]
#[ignore = "injects input and shows windows; run by hand on a test machine"]
fn probe_a_an_app_picked_by_a_release_comes_to_the_front() {
    foreground::run(on_test_machine());
}

#[test]
#[ignore = "injects input and shows windows; run by hand on a test machine, as administrator"]
fn probe_b_the_ring_over_a_window_run_as_administrator() {
    on_test_machine();
    elevated::run();
}

#[test]
#[ignore = "injects input and shows windows; run by hand on a test machine"]
fn probe_c_keys_released_early_held_long_or_met_by_a_stall() {
    on_test_machine();
    keys::run_releases();
}

#[test]
#[ignore = "injects input and shows windows; run by hand on a test machine"]
fn probe_d_the_windows_key_hook_and_the_ring_together() {
    on_test_machine();
    keys::run_with_windows_key();
}

#[test]
#[ignore = "injects input and shows windows; run by hand on a test machine"]
fn probe_e_the_cost_of_the_side_button_hook_under_a_fast_mouse() {
    on_test_machine();
    mouse::run_cost();
}

#[test]
#[ignore = "injects input and shows windows; run by hand on a test machine"]
fn probe_f_the_side_button_while_a_recording_marks_clicks() {
    on_test_machine();
    mouse::run_beside_recording();
}
