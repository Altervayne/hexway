//! The edge of a dock that is away, over a clock and a pointer of the tests'
//! own: the rest that brings it, the press that ends one, and the linger that
//! sends it away. Also that the bar's own code asks for each at its moment.

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::edge::above_row;
use super::edge_watch::{EdgeStep, EdgeWatch, Seen};
use super::stand::{Around, Cause, Move, next_move};
use super::tests::{after, rect};
use crate::config::{BarKeys, DockEdge, PopOutSettings};

use crate::render::LogicalPoint;

/// One dock over a clock and a pointer of the test's own, which play the
/// window's timers and messages; everything decided is the dock's own rules.
struct Fake {
    start: Instant,
    out: bool,
    around: Around,
    settings: PopOutSettings,
    edge: EdgeWatch,
    pointer: Seen,
    look_at: Option<u64>,
    hides_at: Option<u64>,
    steps: Vec<(u64, EdgeStep)>,
}

impl Fake {
    fn away() -> Fake {
        let keys = BarKeys::default();
        Fake {
            start: Instant::now(),
            out: false,
            around: Around { covered: true, ..Around::default() },
            settings: keys.pop_out.over(BarKeys::default().pop_out),
            edge: EdgeWatch::default(),
            pointer: Seen::default(),
            look_at: None,
            hides_at: None,
            steps: Vec::new(),
        }
    }

    /// The pointer is at `x` on the last row, or off the band, from `now` on.
    fn point(&mut self, now: u64, x: Option<f32>) {
        self.run(now);
        self.pointer.at = x.map(|x| LogicalPoint { x, y: 0.0 });
        if !self.out && !self.edge.is_out() && self.pointer.at.is_some() {
            let whole = Duration::from_millis(u64::from(self.settings.reveal_delay_on(DockEdge::Bottom)));
            let step = self.edge.met(after(self.start, now), self.pointer, whole);
            self.follow(now, step);
        }
    }

    fn press(&mut self, now: u64, held: bool) {
        self.run(now);
        self.pointer.pressed = held;
    }

    fn follow(&mut self, now: u64, step: EdgeStep) {
        self.steps.push((now, step));
        self.look_at = match step {
            EdgeStep::Rest { look, .. } | EdgeStep::Look(look) | EdgeStep::Refuse(look) => Some(now + look.as_millis() as u64),
            EdgeStep::Show => {
                (self.out, self.around.pointer_on) = (true, true);
                None
            }
            EdgeStep::Back => None,
        };
    }

    /// Fire every timer due up to `until`, in order.
    fn run(&mut self, until: u64) {
        while let Some(now) = [self.look_at, self.hides_at].into_iter().flatten().min().filter(|due| *due <= until) {
            if self.look_at == Some(now) {
                let step = self.edge.look(after(self.start, now), self.pointer);
                self.follow(now, step);
            } else {
                self.hides_at = None;
                self.settle(now, Cause::Sent);
            }
        }
    }

    fn settle(&mut self, now: u64, cause: Cause) {
        match next_move(self.out, self.around, cause) {
            Move::Show => self.out = true,
            Move::Leave => (self.out, self.hides_at) = (false, None),
            Move::Linger => self.hides_at = Some(now + u64::from(self.settings.hide_delay_ms)),
            Move::Stay => {}
        }
    }
}

#[test]
fn a_rest_of_300_ms_brings_it_wherever_it_moves_along_the_edge() {
    let mut dock = Fake::away();
    dock.point(0, Some(900.0));
    assert!(dock.edge.is_out(), "out of the way at the first word");
    dock.point(200, Some(906.0));
    dock.run(299);
    assert!(!dock.out);
    dock.run(300);
    assert!(dock.out && !dock.edge.is_out());

    let mut dock = Fake::away();
    dock.point(0, Some(900.0));
    dock.point(260, Some(940.0));
    dock.run(299);
    assert!(!dock.out);
    dock.run(300);
    assert!(dock.out, "forty DIPs start nothing again");
}

#[test]
fn a_press_or_a_held_button_ends_the_rest_until_the_pointer_left_and_came_back() {
    let mut dock = Fake::away();
    dock.point(0, Some(900.0));
    dock.press(120, true);
    dock.press(170, false);
    dock.run(5000);
    assert!(!dock.out && dock.edge.is_out(), "every later press is the app's too");
    dock.point(5010, None);
    dock.run(5500);
    assert!(!dock.edge.is_out(), "the edge hears again");
    dock.point(5510, Some(900.0));
    dock.run(5810);
    assert!(dock.out);

    let mut dock = Fake::away();
    dock.press(0, true);
    dock.point(10, Some(900.0));
    dock.press(20, false);
    dock.run(2000);
    assert!(!dock.out, "it came with a button held");
}

#[test]
fn a_pointer_that_passes_over_the_edge_gives_it_back_within_a_look() {
    let mut dock = Fake::away();
    dock.point(0, Some(900.0));
    dock.point(30, None);
    dock.run(50);
    assert!(!dock.out && !dock.edge.is_out() && dock.look_at.is_none(), "nothing looks any more");
    assert_eq!(dock.steps.last(), Some(&(50, EdgeStep::Back)));
    assert_eq!(EdgeWatch::default().met(Instant::now(), Seen::default(), Duration::from_millis(300)), EdgeStep::Back, "gone already");
}

#[test]
fn a_pointer_that_pressed_is_looked_at_every_100_ms_for_3_s_then_every_500() {
    let start = Instant::now();
    let on = Seen { at: Some(LogicalPoint { x: 900.0, y: 0.0 }), pressed: false };
    let look = |millis| EdgeStep::Look(Duration::from_millis(millis));
    let mut edge = EdgeWatch::default();
    assert_eq!(edge.pressed(start), EdgeStep::Refuse(Duration::from_millis(100)));
    assert_eq!(edge.look(after(start, 2999), on), look(100));
    assert_eq!(edge.look(after(start, 3000), on), look(500));
    assert_eq!(edge.look(after(start, 3500), Seen { pressed: true, ..on }), look(100), "another press");
    assert_eq!(edge.look(after(start, 6499), on), look(100));
    assert_eq!(edge.look(after(start, 6500), on), look(500));
    assert_eq!(edge.look(after(start, 7000), Seen::default()), EdgeStep::Back);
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
fn the_edge_steps_aside_before_the_next_look_is_asked_for() {
    let pointer = include_str!("pointer.rs");
    in_order(
        body(pointer, "fn follow_edge_step("),
        &["self.apply_dock_region(index);", "let look = match step", "start_interval_timer(LOOK_TIMER, look)"],
    );
    in_order(body(pointer, "fn meet_edge("), &["pop.dragged_over", "edge.met(", "self.follow_edge_step(index, step);"]);
}

#[test]
fn a_dock_called_up_hears_the_pointer_leave_and_one_that_could_not_come_lets_its_line_go() {
    let meets = body(include_str!("../pointer.rs"), "fn popped_meets_pointer(");
    in_order(
        meets,
        &[
            "if !shown {",
            "self.dock_rest_ended(index);",
            "if !self.pointer_on_bar(index) {",
            "self.resettle_dock(index);",
            "window.hear_leave();",
            "self.on_bar_mouse_input(",
        ],
    );
    in_order(body(include_str!("pointer.rs"), "fn follow_edge_step("), &["self.show_popped(index);", "self.popped_meets_pointer(index);"]);
}

#[test]
fn a_dock_waits_under_an_open_start_whatever_calls_it_and_start_s_close_asks_again() {
    in_order(body(include_str!("place.rs"), "fn start_over_dock("), &["pop.dock.is_some()", "self.start.visible", "!self.start.closing", "covers("]);
    in_order(body(include_str!("../reveal.rs"), "fn show_popped("), &["self.start_over_dock(index)", "return;", "pop.shown = true;"]);
    in_order(body(include_str!("../first_line.rs"), "fn show_for_attention("), &["self.start_over_dock(index)", "self.show_popped_at("]);
    in_order(include_str!("../../start_close.rs"), &["self.start.visible = false;", "self.release_pop_holds();"]);
    in_order(body(include_str!("../holds.rs"), "fn release_pop_holds("), &["self.resettle_dock(index);"]);
}

#[test]
fn the_windows_are_weighed_and_the_ground_followed_whenever_they_may_have_changed() {
    let (events, follow) = (include_str!("../../tick_work.rs"), include_str!("../follow.rs"));
    let place = include_str!("place.rs");
    in_order(events, &["SystemEvent::WindowsChanged => {", "self.docks_saw_windows();", "SystemEvent::WindowsPlaced => self.on_windows_placed(),"]);
    in_order(events, &["SystemEvent::SettingsMoved => {", "self.on_settings_moved();", "self.weigh_docks();"]);
    for name in ["fn follow_pop_outs(", "fn after_pop_lists("] {
        in_order(body(follow, name), &["self.follow_dock_watch();", "self.weigh_docks();"]);
    }
    for name in ["fn docks_saw_windows(", "fn weigh_drawn_dock(", "fn follow_verdict("] {
        in_order(body(place, name), &["self.weigh_docks();"]);
    }
    let layout = &events[events.find("SystemEvent::AppbarLayout =>").expect("the layout pass")..];
    let layout = &layout[..layout.find("\n            }\n").expect("its end")];
    in_order(layout, &["self.follow_dock_ground();"]);
    in_order(body(place, "fn follow_dock_ground("), &["bar.dock_ground_moved()", "self.follow_pop_outs();"]);
}

#[test]
fn a_leaving_dock_keeps_what_is_seen_of_it_above_the_edge() {
    let parts = vec![rect(100, 10, 700, 71), rect(300, 0, 360, 10), rect(0, 69, 800, 71)];
    assert_eq!(above_row(parts, 69), [rect(100, 10, 700, 69), rect(300, 0, 360, 10)]);
}

#[test]
fn it_goes_500_ms_after_the_pointer_unless_that_comes_back() {
    let mut dock = Fake::away();
    dock.out = true;
    dock.settle(1000, Cause::Settled);
    dock.around.pointer_on = true;
    dock.run(1500);
    assert!(dock.out, "back on it");
    dock.around.pointer_on = false;
    dock.settle(2000, Cause::Settled);
    dock.run(2499);
    assert!(dock.out);
    dock.run(2500);
    assert!(!dock.out);
}

#[test]
fn a_menu_holds_it_a_press_elsewhere_sends_it_and_a_freed_place_keeps_it() {
    let mut dock = Fake::away();
    (dock.out, dock.around.held) = (true, true);
    dock.settle(0, Cause::Settled);
    dock.settle(0, Cause::Sent);
    assert!(dock.out && dock.hides_at.is_none(), "held");
    dock.around.held = false;
    dock.settle(100, Cause::Settled);
    assert_eq!(dock.hides_at, Some(600), "the menu closed");
    dock.settle(150, Cause::Sent);
    assert!(!dock.out, "a press beside it");

    dock.out = true;
    dock.settle(1000, Cause::Settled);
    dock.around.covered = false;
    dock.run(1500);
    assert!(dock.out, "its place is free");
    dock.around.covered = true;
    dock.settle(2000, Cause::Sent);
    assert!(!dock.out, "a window took it");
    dock.around.covered = false;
    dock.settle(3000, Cause::Sent);
    assert!(dock.out, "and left");
}
