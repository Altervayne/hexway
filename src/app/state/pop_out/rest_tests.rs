//! Rests at the edge over a clock and hands of the tests' own: on every edge
//! and at two scales, the hand that trembles, the one that passes, the press,
//! the caption corner and the dragged file. Also that the bars' own code asks
//! for each at its moment.

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::rest::{LOOK, REST_BAND, Rest};
use super::rules::{in_caption_corner, near_rows, trigger_row};
use crate::config::DockEdge;
use crate::platform::{PhysicalPoint, ScreenRectangle};
use crate::render::{DpiScale, LogicalPoint};

pub(super) const EDGES: [DockEdge; 4] = [DockEdge::Bottom, DockEdge::Top, DockEdge::Left, DockEdge::Right];
pub(super) const PERCENTS: [u32; 2] = [100, 150];

/// Where a hand is at a millisecond, in DIPs: along the edge, and away from
/// the screen's last pixel.
pub(super) type Hand<'a> = &'a dyn Fn(u64) -> (f32, f32);

/// A bar 1200 by 48 DIPs on `edge` at a scale.
#[derive(Clone, Copy)]
pub(super) struct Stage {
    edge: DockEdge,
    scale: DpiScale,
}

impl Stage {
    pub(super) fn on(edge: DockEdge, percent: u32) -> Stage {
        Stage { edge, scale: DpiScale::from_dots_per_inch(96 * percent / 100) }
    }

    pub(super) fn every() -> impl Iterator<Item = Stage> {
        EDGES.into_iter().flat_map(|edge| PERCENTS.map(|percent| Stage::on(edge, percent)))
    }

    fn rows(self) -> (ScreenRectangle, (i32, i32)) {
        let (long, thick) = (self.scale.logical_to_physical(1200.0), self.scale.logical_to_physical(48.0));
        let size = if self.edge.is_horizontal() { (long, thick) } else { (thick, long) };
        (trigger_row(self.edge, size), size)
    }

    /// The hand's place in the bar's DIPs while it is within `reach` of the
    /// rows, through the pixels the pointer is told in.
    pub(super) fn seen(self, (along, away): (f32, f32), reach: f32) -> Option<LogicalPoint> {
        let (rows, (width, height)) = self.rows();
        let (along, away) = (self.scale.logical_to_physical(along), self.scale.logical_to_physical(away.max(0.0)));
        let point = match self.edge {
            DockEdge::Bottom => PhysicalPoint { x: along, y: height - 1 - away },
            DockEdge::Top => PhysicalPoint { x: along, y: away },
            DockEdge::Left => PhysicalPoint { x: away, y: along },
            DockEdge::Right => PhysicalPoint { x: width - 1 - away, y: along },
        };
        let near = near_rows(&[rows], point, self.scale.logical_to_physical(reach));
        near.then(|| LogicalPoint { x: self.scale.physical_to_logical(point.x), y: self.scale.physical_to_logical(point.y) })
    }
}

/// A hand that trembles by 1 to 5 DIPs both ways around the rows, turning
/// after 8 and 16 ms by turns.
pub(super) fn trembling(now: u64) -> (f32, f32) {
    let step = now / 24 * 2 + u64::from(now % 24 >= 8);
    let size = (step * 7 % 5 + 1) as f32;
    let way = |odd: bool| if odd { -size } else { size };
    if now == 0 { (600.0, 0.0) } else { (600.0 + way(step.is_multiple_of(2)), way(step.is_multiple_of(3))) }
}

/// A hand that goes along at `speed` DIPs a second from `from`.
fn along(from: f32, speed: f32) -> impl Fn(u64) -> (f32, f32) {
    move |now| (from + speed * now as f32 / 1000.0, 0.0)
}

/// Rest `hand` at the edge of `stage` for `whole` ms, `buttons` being held and
/// pressed since a look and whether the file is over the bar: when it came, if
/// it did in 3 s.
fn comes(stage: Stage, whole: u64, file: bool, hand: Hand, buttons: &dyn Fn(u64) -> ((bool, bool), bool)) -> Option<u64> {
    let start = Instant::now();
    let (mut rest, mut now) = (None::<Rest>, 0);
    while now < 3000 {
        let clock = start + Duration::from_millis(now);
        let reach = if rest.is_some() { REST_BAND } else { 0.0 };
        let cornered = |at: LogicalPoint| !file && in_caption_corner(stage.edge, at, 1200.0);
        let ((held, pressed), over) = buttons(now);
        let Some(at) = stage.seen(hand(now), reach) else {
            rest = None;
            now += 1;
            continue;
        };
        let Some(resting) = rest.as_mut() else {
            if file || !held {
                let make = if file { Rest::of_file } else { Rest::new };
                let mut begun = make(clock, at, Duration::from_millis(whole));
                if cornered(at) {
                    begun.enters_corner(clock);
                }
                now += begun.next_look(clock).as_millis() as u64;
                rest = Some(begun);
            } else {
                now += 1;
            }
            continue;
        };
        if resting.ends_with((held, pressed), over) {
            return None;
        }
        if cornered(at) {
            resting.enters_corner(clock);
        }
        match resting.look(clock, at) {
            Some(look) => now += look.as_millis() as u64,
            None => return Some(now),
        }
    }
    None
}

const FREE: &dyn Fn(u64) -> ((bool, bool), bool) = &|_| ((false, false), false);

#[test]
fn a_trembling_hand_brings_the_bar_at_the_set_delay_and_not_later_on_every_edge() {
    for stage in Stage::every() {
        for whole in [0, 40, 130, 300, 500, 2000] {
            assert_eq!(comes(stage, whole, false, &trembling, FREE), Some(whole), "{:?}", stage.edge);
        }
        assert_eq!(comes(stage, 300, false, &along(200.0, 600.0), FREE), Some(300), "moving along never starts it again");
    }
}

#[test]
fn a_rest_begins_on_the_rows_alone_and_goes_on_twelve_dips_around_them() {
    for (percent, rows, band) in [(100, 2, 14), (150, 2, 20)] {
        for edge in EDGES {
            let stage = Stage::on(edge, percent);
            let held = |pixels: i32, reach| stage.seen((600.0, stage.scale.physical_to_logical(pixels)), reach).is_some();
            assert!(held(rows - 1, 0.0) && !held(rows, 0.0), "{edge:?} {percent}");
            assert!(held(band - 1, REST_BAND) && !held(band, REST_BAND), "{edge:?} {percent}");
        }
    }
    assert_eq!(comes(Stage::on(DockEdge::Bottom, 100), 300, false, &|_| (600.0, 5.0), FREE), None, "never on the rows");
}

#[test]
fn a_quick_sweep_brings_nothing_and_one_that_stops_does() {
    for stage in Stage::every() {
        assert_eq!(comes(stage, 300, false, &along(0.0, 4500.0), FREE), None, "gone past the end within the delay");
        assert_eq!(comes(stage, 300, false, &along(0.0, 1500.0), FREE), None, "longer than the delay, but on its way");
        let stops = |now: u64| (1.5 * now.min(400) as f32 + 100.0, 0.0);
        let came = comes(stage, 300, false, &stops, FREE).expect("it stopped");
        assert!((400..=450).contains(&came), "{:?} {came}", stage.edge);
    }
}

#[test]
fn a_pointer_thrown_at_the_edge_and_back_brings_nothing_and_leaving_the_band_ends_the_rest() {
    for stage in Stage::every() {
        let thrown = |now: u64| (600.0, if now < 150 { 0.0 } else { (now - 150) as f32 });
        assert_eq!(comes(stage, 300, false, &thrown, FREE), None, "{:?}", stage.edge);
        let left_and_back = |now: u64| (600.0, if (190..260).contains(&now) { 30.0 } else { 0.0 });
        let came = comes(stage, 300, false, &left_and_back, FREE).expect("it came back");
        assert!((560..=570).contains(&came), "a rest of its own: {came}");
    }
}

#[test]
fn a_press_ends_a_pointer_s_rest_and_the_drop_a_file_s() {
    let stage = Stage::on(DockEdge::Top, 100);
    let still = |_| (600.0, 0.0);
    assert_eq!(comes(stage, 300, false, &still, &|now| ((false, now == 200), false)), None, "a click between two looks");
    assert_eq!(comes(stage, 300, false, &still, &|now| ((now >= 100, now >= 100), false)), None, "held");
    for stage in Stage::every() {
        let held = |now: u64| ((true, true), trembling(now).1 <= 1.0);
        assert_eq!(comes(stage, 600, true, &trembling, &held), Some(600), "a file, on the rows and off them");
        let dropped = |now: u64| ((now < 400, now < 400), false);
        assert_eq!(comes(stage, 600, true, &trembling, &dropped), None, "dropped into the app beneath");
    }
}

#[test]
fn a_caption_corner_lengthens_the_rest_once_and_leaving_it_takes_nothing_off() {
    for (edge, inside, outside) in [(DockEdge::Top, 1150.0, 900.0), (DockEdge::Right, 20.0, 300.0)] {
        for percent in PERCENTS {
            let stage = Stage::on(edge, percent);
            let moves = |from: f32, to: f32| move |now: u64| (if now < 200 { from } else { to }, 0.0);
            assert_eq!(comes(stage, 500, false, &|_| (inside, 0.0), FREE), Some(1000), "{edge:?}");
            assert_eq!(comes(stage, 500, false, &moves(outside, inside), FREE), Some(1200), "a whole second from there");
            assert_eq!(comes(stage, 500, false, &moves(inside, outside), FREE), Some(1000), "{edge:?}");
            let in_and_out = |now: u64| (if now / 100 % 2 == 0 { inside } else { outside }, 0.0);
            assert_eq!(comes(stage, 500, false, &in_and_out, FREE).map(|came| came <= 1000 + LOOK.as_millis() as u64), Some(true));
            assert_eq!(comes(stage, 2000, false, &|_| (inside, 0.0), FREE), Some(2000), "never shorter than the set delay");
        }
    }
    assert_eq!(comes(Stage::on(DockEdge::Bottom, 100), 300, false, &|_| (1150.0, 0.0), FREE), Some(300));
}

/// The body of the function `name` in `source`.
fn body<'a>(source: &'a str, name: &str) -> &'a str {
    let from = &source[source.find(name).unwrap_or_else(|| panic!("{name}"))..];
    &from[..from.find("\n    }\n").expect("its end")]
}

/// Assert that `steps` all stand in `code`, in order.
fn in_order(code: &str, steps: &[&str]) {
    let found: Vec<Option<usize>> = steps.iter().map(|step| code.find(step)).collect();
    assert!(found.iter().all(Option::is_some) && found.is_sorted(), "{steps:?} {found:?}");
}

#[test]
fn the_band_is_only_looked_at_and_both_kinds_of_bar_rest_by_the_same_rule() {
    let (pointer, islands, parts) = (include_str!("pointer.rs"), include_str!("islands.rs"), include_str!("edge_parts.rs"));
    assert!(!body(parts, "fn apply_pop_region(").contains("REST_BAND"), "the rows alone take the pointer");
    in_order(body(pointer, "fn on_rest_due("), &["pointer_by_rows(index, REST_BAND)", "rest.ends_with(", "rest.enters_corner(", "rest.look(now, at)"]);
    in_order(body(pointer, "fn rest_on_rows("), &["self.pointer_by_rows(index, 0.0).is_none()", "pop.rest.is_none()", "Rest::new("]);
    in_order(body(pointer, "fn show_rested("), &["self.show_popped_at(", "self.popped_meets_pointer(index);"]);
    assert!(body(pointer, "fn on_pop_mouse(").contains("self.rest_on_rows(") && body(islands, "fn on_layered_pop_mouse(").contains("self.rest_on_rows("));
    assert!(!body(pointer, "fn on_pop_mouse(").contains("MouseEvent::Exited"), "leaving the rows ends nothing by itself");
}

#[test]
fn the_wheel_ends_no_rest_and_is_the_app_s_from_the_first_turn_at_a_dock() {
    let (pointer, dock) = (include_str!("pointer.rs"), include_str!("dock/pointer.rs"));
    assert!(!body(pointer, "fn on_pop_mouse(").contains("MouseEvent::Wheel"), "a bar's rows leave a rest alone");
    let hidden = body(dock, "fn on_hidden_dock_mouse(");
    in_order(hidden, &["MouseEvent::Wheel { position, .. }", "_ if !input_is_touch() => self.meet_edge(index),"]);
    in_order(body(dock, "fn follow_edge_step("), &["self.apply_dock_region(index);", "let look = match step"]);
    in_order(include_str!("dock/edge.rs"), &["} else if hiding.edge.is_out() {\n            Vec::new()"]);
}
