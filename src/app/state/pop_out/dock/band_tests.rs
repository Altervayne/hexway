//! Hands at the edge of a dock that is away, over a clock of the tests' own:
//! the one that trembles, passes, comes and goes, or presses.

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::super::rest::REST_BAND;
use super::super::rest_tests::{Hand, PERCENTS, Stage, trembling};
use super::edge_watch::{EdgeStep, EdgeWatch, Seen};
use super::line_motion::LineMotion;
use super::tests::after;
use crate::config::DockEdge;
use crate::render::MotionScale;

const WHOLE: u64 = 300;

/// Play `hand` for 3 s, its button `pressed` or not, and tell when the dock
/// came, how often a rest began, and how often its line fell back.
fn play(percent: u32, hand: Hand, pressed: &dyn Fn(u64) -> bool) -> (Option<u64>, usize, usize) {
    let (stage, start) = (Stage::on(DockEdge::Bottom, percent), Instant::now());
    let (mut edge, mut line) = (EdgeWatch::default(), LineMotion::default());
    let (mut look_at, mut began, mut fell, mut grown) = (0, 0, 0, 0.0);
    for now in 0..3000 {
        let clock = after(start, now);
        let drawn = line.at(clock, false, MotionScale::Full).grown;
        fell += usize::from(drawn < grown);
        grown = drawn;
        let out = edge.is_out();
        if out && now < look_at {
            continue;
        }
        let at = stage.seen(hand(now), if out { REST_BAND } else { 0.0 });
        if !out && at.is_none() {
            continue;
        }
        let seen = Seen { at, pressed: pressed(now) };
        let step = if out { edge.look(clock, seen) } else { edge.met(clock, seen, Duration::from_millis(WHOLE)) };
        match step {
            EdgeStep::Rest { whole, look } => {
                (began, look_at) = (began + 1, now + look.as_millis() as u64);
                line.rests(clock, whole);
            }
            EdgeStep::Look(look) => look_at = now + look.as_millis() as u64,
            EdgeStep::Refuse(look) => {
                look_at = now + look.as_millis() as u64;
                line.lets_go(clock);
            }
            EdgeStep::Show => return (Some(now), began, fell),
            EdgeStep::Back => line.lets_go(clock),
        }
    }
    (None, began, fell)
}

#[test]
fn a_trembling_hand_brings_the_dock_on_time_and_its_line_never_falls_back() {
    for percent in PERCENTS {
        assert_eq!(play(percent, &trembling, &|_| false), (Some(WHOLE), 1, 0), "{percent}");
        // It ends on the band's upper half, off the rows: the dock still comes.
        let rises = |now: u64| (600.0, (now as f32 / 30.0).min(10.0));
        assert_eq!(play(percent, &rises, &|_| false), (Some(WHOLE), 1, 0), "{percent}");
    }
}

#[test]
fn a_dock_stays_away_from_a_sweep_and_from_a_throw_and_return() {
    for percent in PERCENTS {
        let sweep = |now: u64| (now as f32 * 2.5, 0.0);
        assert_eq!(play(percent, &sweep, &|_| false).0, None, "{percent}: past the delay, but still on its way");
        let thrown = |now: u64| (600.0, (now as f32 - 120.0).abs() * 2.0 - 160.0);
        assert_eq!(play(percent, &thrown, &|_| false).0, None, "{percent}");
    }
}

#[test]
fn a_press_ends_the_rest_until_the_hand_left_the_band() {
    for percent in PERCENTS {
        let press = |now: u64| (100..180).contains(&now);
        assert_eq!(play(percent, &trembling, &press).0, None, "{percent}: trembling off the rows and back is not leaving");
        let leaves = |now: u64| (600.0, if (1000..1700).contains(&now) { 40.0 } else { 0.0 });
        assert_eq!(play(percent, &leaves, &press).0, Some(2000), "{percent}");
    }
}
