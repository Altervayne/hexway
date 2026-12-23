//! Probe e: what the side button's hook costs while the mouse moves a
//! thousand times a second. Probe f: the side button beside a recording's own
//! click hook, and with the gate closed.

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::actor::{Actor, PATIENCE};
use super::hands::{self, BACK, FORWARD};
use super::stage::Stage;
use super::{Report, burn, pause};

const MOVES: u32 = 10_000;
/// The most of one core the hook's thread may use.
const MOST_PROCESSOR: f64 = 0.03;
/// The most a move may wait longer, on average, for the hook.
const MOST_DELAY: Duration = Duration::from_micros(300);
/// Windows counts a thread's time in clock ticks of this many seconds, and
/// gives a whole one to whichever thread it finds running.
const TICK: f64 = 0.015_625;

/// What the moves took on average, the share of a core the hook's own
/// thread used meanwhile, and how many moves a second there were.
fn measure(ring: &Actor) -> (Duration, f64, f64) {
    let processor = |seen| {
        ring.go();
        let line = ring.wait_for_more("cpu", seen, PATIENCE).expect("its thread's processor time");
        line.trim_start_matches("cpu ").parse::<u64>().expect("a number")
    };
    let before = processor(0);
    let (started, mut spent) = (Instant::now(), Duration::ZERO);
    for step in 0..MOVES {
        // Paced by the clock alone: a sleep is far longer than a move.
        while started.elapsed() < Duration::from_millis(u64::from(step)) {
            std::hint::spin_loop();
        }
        let sent = Instant::now();
        hands::nudge(if step % 2 == 0 { 1 } else { -1 });
        spent += sent.elapsed();
    }
    let lasted = started.elapsed().as_secs_f64();
    let used = (processor(1) - before) as f64 / 1e7;
    (spent / MOVES, used / lasted, f64::from(MOVES) / lasted)
}

pub(super) fn run_cost() {
    let stage = Stage::new();
    let mut report = Report::new("e");
    println!("  this program is {}", if cfg!(debug_assertions) { "a debug build: its times are too high" } else { "optimised" });
    let off = measure(&stage.cast("off", "ring", &[("RING_GO", "cpu")]));
    let on = measure(&stage.cast("on", "ring", &[("RING_GO", "cpu"), ("RING_BUTTON", "back")]));
    let costly = measure(&stage.cast("costly", "ring", &[("RING_GO", "cpu"), ("RING_BURN", "1")]));
    println!("  with no hook: {:?} a move, {:.0} moves a second", off.0, off.2);
    for (name, (each, share, rate)) in [("the ring's hook", on), ("a hook of a known cost", costly)] {
        println!("  with {name}: {each:?} a move, {:.2} % of a core for its thread, {rate:.0} moves a second", share * 100.0);
    }
    let step = TICK / (f64::from(MOVES) / 1_000.0) * 100.0;
    let known = burn::COST.as_secs_f64() * costly.2;
    println!("  one clock tick is {step:.2} % of a core: a smaller share reads as none");
    let seen = costly.1 >= known / 2.0;
    report.check(seen, format!("the measurement sees a hook that uses {:.0} % of a core", known * 100.0), &[]);
    let paced = off.2 > 900.0 && on.2 > 900.0 && costly.2 > 900.0;
    report.check(paced, "the moves kept to a thousand a second", &[]);
    let most = format!("the hook's thread uses at most {:.0} % of a core", MOST_PROCESSOR * 100.0);
    report.check(on.1 <= MOST_PROCESSOR, most, &[]);
    let longer = on.0.saturating_sub(off.0);
    report.check(longer <= MOST_DELAY, format!("a move waits at most {MOST_DELAY:?} longer"), &[]);
    report.finish(&format!("{:.2} % of a core, give or take {step:.2}, {longer:?} more a move", on.1 * 100.0));
}

/// Press and release `button` five times.
fn five(button: u32) {
    for _ in 0..5 {
        hands::side_button(button, true);
        pause(40);
        hands::side_button(button, false);
        pause(120);
    }
}

/// How many presses and releases of `button` reached `app`.
fn reached(app: &Actor, button: u32) -> (usize, usize) {
    (app.count(&format!("sidedown {button}")), app.count(&format!("sideup {button}")))
}

pub(super) fn run_beside_recording() {
    let stage = Stage::new();
    let app = stage.cast("app", "app", &[]);
    let mut report = Report::new("f");
    let ring = stage.cast("ring", "ring", &[("RING_BUTTON", "back"), ("RING_CLICKS", "1")]);
    let seen = [&app, &ring];
    hands::click_into(app.window);
    // The clicks that brought the app forward are marked too: taken first.
    ring.settle();
    ring.go();
    report.check(ring.wait_for("marked", PATIENCE).is_some(), "the recording's hook marks clicks", &seen);
    let clicked = app.count("leftdown");
    for _ in 0..5 {
        hands::click();
        pause(120);
    }
    five(BACK);
    five(FORWARD);
    ring.settle();
    app.settle();
    ring.go();
    let marked = ring.wait_for_more("marked", 1, PATIENCE);
    report.check(marked.as_deref() == Some("marked 5"), format!("five clicks are marked, no side button is: {marked:?}"), &seen);
    report.check(app.count("leftdown") == clicked + 5, "the clicks reach the app", &seen);
    let heard = (ring.count("heard button down"), ring.count("heard button up"));
    report.check(heard == (5, 5), format!("the ring hears its button five times, whole: {heard:?}"), &seen);
    report.check(reached(&app, BACK) == (0, 0), "no part of it reaches the app", &seen);
    report.check(reached(&app, FORWARD) == (5, 5), "the other side button is the app's, whole", &seen);
    drop(ring);

    let gated = stage.cast("gated", "ring", &[("RING_BUTTON", "back"), ("RING_GATE", "closed")]);
    hands::click_into(app.window);
    five(BACK);
    gated.settle();
    app.settle();
    report.check(gated.count("heard button down") == 0, "with the gate closed the ring hears nothing", &[&app, &gated]);
    report.check(reached(&app, BACK) == (5, 5), "and the button is the app's, whole", &[&app, &gated]);
    report.finish("both mouse hooks run side by side, and the closed gate gives the button back");
}
