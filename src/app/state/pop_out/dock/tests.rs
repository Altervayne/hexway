//! What a dock that hides decides, over many layouts and a clock of the tests'
//! own: whether a window covers its place, when that is decided, what holds it
//! out, and the line's motion.

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::covers::{CLEAR, Counted, STILL, Stillness, Verdict, covers, in_hand};
use super::line_motion::{LineMotion, SLIDE};
use super::place::ground_moved;
use super::stand::{Around, Cause, Move, next_move};
use crate::app::windows::tracking_rules::MOVING_LIMIT;
use crate::config::DockRoom;
use crate::platform::ScreenRectangle;
use crate::render::{DpiScale, MotionScale};

pub(super) fn rect(left: i32, top: i32, right: i32, bottom: i32) -> ScreenRectangle {
    ScreenRectangle { left, top, right, bottom }
}

pub(super) fn after(start: Instant, millis: u64) -> Instant {
    start + Duration::from_millis(millis)
}

/// A dock 600 by 71 DIPs in the middle of the foot of `screen`, and what may
/// reach into it, at `percent`.
fn dock_on(screen: ScreenRectangle, percent: u32) -> (ScreenRectangle, i32) {
    let scale = DpiScale::from_dots_per_inch(96 * percent / 100);
    let (wide, high) = (scale.logical_to_physical(600.0), scale.logical_to_physical(71.0));
    let left = (screen.left + screen.right - wide) / 2;
    let place = rect(left, screen.bottom - high, left + wide, screen.bottom);
    (place, scale.logical_to_physical(CLEAR))
}

const FIRST: ScreenRectangle = ScreenRectangle { left: 0, top: 0, right: 2560, bottom: 1440 };
const SECOND: ScreenRectangle = ScreenRectangle { left: -1920, top: 200, right: 0, bottom: 1280 };

#[test]
fn a_window_covers_the_place_past_eight_dips_from_any_side_on_any_screen_and_scale() {
    for screen in [FIRST, SECOND] {
        for (percent, eight) in [(100, 8), (125, 10), (150, 12), (200, 16)] {
            let (place, clear) = dock_on(screen, percent);
            assert_eq!(clear, eight, "{percent}");
            let covered = |frame: ScreenRectangle| covers(&[frame], place, clear, false);
            // From above, from the left and from the right, at the limit and past it.
            for (reach, expected) in [(0, false), (eight, false), (eight + 1, true), (eight * 4, true)] {
                let above = rect(place.left, screen.top, place.right, place.top + reach);
                let left = rect(screen.left, screen.top, place.left + reach, screen.bottom);
                let right = rect(place.right - reach, screen.top, screen.right, screen.bottom);
                for frame in [above, left, right] {
                    assert_eq!(covered(frame), expected, "{percent} {reach} {frame:?}");
                }
            }
            let corner = rect(screen.left, screen.top, place.left + eight * 4, place.top + eight);
            assert!(!covered(corner), "deep one way only");
            assert!(covered(screen), "maximized");
            let half = rect(screen.left, screen.top, (screen.left + screen.right) / 2, screen.bottom);
            assert!(covered(half), "snapped to a side");
            let small = rect(place.left + 40, place.top + 20, place.left + 100, place.top + 50);
            assert!(covered(small), "inside the place");
        }
    }
}

#[test]
fn a_window_beside_the_dock_or_on_the_other_screen_leaves_it() {
    let (place, clear) = dock_on(FIRST, 100);
    let beside = [rect(0, 0, place.left, 1440), rect(place.right, 0, 2560, 1440), rect(0, 0, 2560, place.top), SECOND];
    assert!(!covers(&beside, place, clear, false));
    assert!(!covers(&[], place, clear, true), "an empty desktop");
    let (other, clear) = dock_on(SECOND, 150);
    assert!(!covers(&[FIRST], other, clear, false) && covers(&[FIRST, SECOND], other, clear, false));
}

#[test]
fn a_dock_that_left_comes_back_only_once_nothing_touches_its_place() {
    let (place, clear) = dock_on(FIRST, 100);
    for (reach, covered) in [(30, true), (8, true), (1, true), (0, false), (-40, false)] {
        assert_eq!(covers(&[rect(0, 0, 2560, place.top + reach)], place, clear, true), covered, "{reach}");
    }
}

const NOTHING: Verdict = Verdict { weigh: false, wait: None };
const WEIGH: Verdict = Verdict { weigh: true, wait: None };

fn wait(millis: u64) -> Verdict {
    Verdict { weigh: false, wait: Some(Duration::from_millis(millis)) }
}

#[test]
fn a_drag_across_the_place_decides_nothing_until_the_drop() {
    let start = Instant::now();
    let mut stillness = Stillness::default();
    for step in 0..200 {
        let now = after(start, step * 16);
        assert_eq!(stillness.moved(now, true, &[(7, false), (8, true)]), NOTHING, "{step}");
    }
    // A window that moved by itself just before the drag loses its wait.
    assert_eq!(stillness.moved(after(start, 4000), false, &[(7, false)]), wait(150));
    assert_eq!(stillness.moved(after(start, 4010), true, &[(7, false)]), NOTHING);
    let unheard = Verdict { weigh: false, wait: Some(MOVING_LIMIT) };
    assert_eq!(stillness.due(after(start, 4150), true), unheard, "asked again in case the drop is never heard");
    assert_eq!(stillness.due(after(start, 14_150), false), WEIGH);
}

#[test]
fn a_window_is_in_hand_until_its_drop_or_the_limit_and_past_it_only_while_a_button_is_held() {
    let start = Instant::now();
    let moving = [(7, start)];
    let late = start + MOVING_LIMIT;
    assert!(in_hand(&moving, after(start, 9_999), false, || false));
    assert!(!in_hand(&moving, late, false, || false), "its end was lost");
    assert!(in_hand(&moving, late, false, || true), "a long drag");
    assert!(in_hand(&[(7, start), (8, late)], late, false, || false), "another one just began");
    assert!(!in_hand(&[], start, false, || panic!("nothing to ask the buttons for")));
    assert!(in_hand(&[], start, true, || false), "Hexway's own window");
}

#[test]
fn a_window_that_moves_by_itself_counts_once_still_and_a_maximized_one_at_once() {
    let start = Instant::now();
    let mut stillness = Stillness::default();
    assert_eq!(stillness.moved(start, false, &[(7, false)]), wait(150));
    for step in 1..=20 {
        assert_eq!(stillness.moved(after(start, step * 7), false, &[(7, false)]), NOTHING, "one wait at a time");
    }
    assert_eq!(stillness.due(after(start, 150), false), wait(140), "moved 10 ms ago");
    assert_eq!(stillness.due(after(start, 290), false), WEIGH);
    assert_eq!(stillness.moved(after(start, 400), false, &[(7, true)]), WEIGH, "maximized");
    assert_eq!(stillness.moved(after(start, 500), false, &[(7, false), (8, true)]), Verdict { weigh: true, wait: Some(STILL) });
}

#[test]
fn a_window_that_never_stops_holds_no_other_up_and_counts_where_it_was() {
    let start = Instant::now();
    let (mut stillness, mut counted) = (Stillness::default(), Counted::default());
    let place = |left: i32| Some(rect(left, 0, left + 100, 100));
    assert_eq!(counted.read([7, 8], &stillness, |window| place(window as i32)), [rect(7, 0, 107, 100), rect(8, 0, 108, 100)]);
    stillness.moved(start, false, &[(7, false), (8, false)]);
    let mut weighed = Vec::new();
    let mut due = 150;
    for now in (10..400).step_by(10) {
        stillness.moved(after(start, now), false, &[(7, false)]);
        if now == due {
            let verdict = stillness.due(after(start, now), false);
            weighed.extend(verdict.weigh.then_some(now));
            due = now + verdict.wait.expect("7 still moves").as_millis() as u64;
        }
    }
    assert_eq!(weighed, [150], "8 is still, once");
    let frames = counted.read([7, 8], &stillness, |window| place(window as i32 * 100));
    assert_eq!(frames, [rect(7, 0, 107, 100), rect(800, 0, 900, 100)]);
    assert_eq!(counted.read([7, 8], &stillness, |window| place(1).filter(|_| window == 8)).len(), 1, "7 closed");
    assert!(stillness.due(after(start, 900), false).weigh);
    assert_eq!(counted.read([7], &stillness, |_| place(700)), [rect(700, 0, 800, 100)], "still at last");
}

#[test]
fn hexway_s_own_app_windows_cover_the_place_like_any_other() {
    let (place, clear) = dock_on(FIRST, 100);
    let (listed, own) = ([3], [40, 41]);
    let covered = |settings: Option<ScreenRectangle>| {
        let standing = |window| match window {
            3 => Some(rect(0, 0, 800, 600)),
            40 => settings,
            _ => None,
        };
        let frames = Counted::default().read(listed.into_iter().chain(own), &Stillness::default(), standing);
        covers(&frames, place, clear, false)
    };
    assert!(covered(Some(FIRST)), "Settings, maximized");
    assert!(!covered(Some(rect(0, 0, 2560, place.top))) && !covered(None), "above it, closed or minimized");
}

#[test]
fn a_dock_moves_when_the_ground_under_it_does() {
    let (band, higher) = (rect(0, 1369, 2560, 1440), rect(0, 1321, 2560, 1392));
    let hides = Some((band, false));
    assert!(!ground_moved(Some(band), hides) && !ground_moved(None, None));
    assert!(ground_moved(Some(higher), hides), "the Windows taskbar came");
    assert!(ground_moved(Some(band), None), "it can hide now");
    assert!(ground_moved(None, hides), "it no longer can");
    let reserves = Some((band, true));
    assert!(ground_moved(Some(band), reserves), "the same band, but reserved");
    assert!(ground_moved(None, reserves), "and one that cannot hide is no hiding dock");
}

#[test]
fn a_hiding_dock_that_came_to_reserve_settles_in_one_step_with_the_taskbar_held_or_back() {
    let (band, higher) = (rect(0, 1369, 2560, 1440), rect(0, 1321, 2560, 1392));
    // A layout pass over each of `grounds`: how often the dock changed, and how
    // it stands after.
    let passes = |mut hiding: Option<(ScreenRectangle, bool)>, grounds: &[Option<ScreenRectangle>]| {
        let mut changes = 0;
        for ground in grounds {
            if ground_moved(*ground, hiding) {
                hiding = ground.map(|ground| (ground, false));
                changes += 1;
            }
        }
        (changes, hiding)
    };
    for hiding in [None, Some((band, true)), Some((higher, true))] {
        assert_eq!(passes(hiding, &[Some(band); 50]), (1, Some((band, false))), "held, from {hiding:?}");
    }
    assert_eq!(passes(Some((band, true)), &[None; 50]), (1, None), "a taskbar that hides itself keeps the edge");
    let back = [None, None, Some(higher), Some(higher), Some(higher)];
    assert_eq!(passes(Some((band, true)), &back), (2, Some((higher, false))), "a sliver first, then all of it");
}

#[test]
fn a_dock_goes_and_comes_by_its_place_what_holds_it_and_the_pointer() {
    let free = Around::default();
    let covered = Around { covered: true, ..free };
    for cause in [Cause::Sent, Cause::Settled] {
        assert_eq!(next_move(false, free, cause), Move::Show);
        assert_eq!(next_move(false, Around { aside: true, ..free }, cause), Move::Stay, "under a film");
        assert_eq!(next_move(false, covered, cause), Move::Stay);
        assert_eq!(next_move(true, free, cause), Move::Stay);
        assert_eq!(next_move(true, Around { held: true, ..covered }, cause), Move::Stay, "a menu or Start");
        assert_eq!(next_move(true, Around { pointer_on: true, ..covered }, cause), Move::Stay);
    }
    assert_eq!(next_move(true, covered, Cause::Sent), Move::Leave);
    assert_eq!(next_move(true, covered, Cause::Settled), Move::Linger);
}

#[test]
fn the_line_grows_with_the_rest_falls_back_and_follows_the_slide() {
    let start = Instant::now();
    let mut line = LineMotion::default();
    let full = |line: &LineMotion, millis, out| line.at(after(start, millis), out, MotionScale::Full);
    assert_eq!((full(&line, 0, false).grown, full(&line, 0, false).opacity), (0.0, 1.0), "away and quiet");
    assert_eq!(full(&line, 0, true).opacity, 0.0, "no line under a dock that is out");
    assert!(!line.moves(start, MotionScale::Full));

    line.rests(start, Duration::from_millis(300));
    assert!((full(&line, 150, false).grown - 0.5).abs() < 0.01);
    assert!(line.moves(after(start, 299), MotionScale::Full) && !line.moves(after(start, 300), MotionScale::Full));
    line.lets_go(after(start, 150));
    assert!((full(&line, 210, false).grown - 0.25).abs() < 0.01, "back in 120 ms");
    assert_eq!(full(&line, 270, false).grown, 0.0);

    // It comes, then leaves: the line fades out, and back in from the dock's length.
    line.slides(after(start, 1000));
    assert!((full(&line, 1075, true).opacity - 0.5).abs() < 0.01);
    assert_eq!(full(&line, 1150, true).opacity, 0.0);
    line.slides(after(start, 2000));
    let halfway = full(&line, 2075, false);
    assert!((halfway.opacity - 0.5).abs() < 0.01 && (halfway.grown - 0.5).abs() < 0.01);
    let gone = full(&line, 2150, false);
    assert_eq!((gone.opacity, gone.grown), (1.0, 0.0));
    assert_eq!(SLIDE, Duration::from_millis(150));
}

#[test]
fn a_new_call_hops_twice_and_reduced_motion_moves_nothing() {
    let start = Instant::now();
    let mut line = LineMotion::default();
    line.calls(start);
    let hop = |line: &LineMotion, millis, motion| line.at(after(start, millis), false, motion).hop;
    assert!((hop(&line, 190, MotionScale::Full) - 1.0).abs() < 0.01);
    let second = hop(&line, 570, MotionScale::Full);
    assert!(second > 0.5 && second < 0.8, "lower: {second}");
    assert_eq!(hop(&line, 760, MotionScale::Full), 0.0);
    assert!(line.moves(after(start, 700), MotionScale::Full) && !line.moves(after(start, 760), MotionScale::Full));

    for motion in [MotionScale::Reduced, MotionScale::Off] {
        assert_eq!(hop(&line, 190, motion), 0.0, "{motion:?}");
        assert!(!line.moves(after(start, 190), motion), "{motion:?}");
    }
    line.rests(start, Duration::from_millis(300));
    let reduced = line.at(after(start, 150), false, MotionScale::Reduced);
    assert!(reduced.grown == 0.0 && (reduced.opacity - 0.85).abs() < 0.01, "stronger, never longer: {reduced:?}");
    let off = line.at(after(start, 10), false, MotionScale::Off);
    assert_eq!((off.grown, off.opacity), (0.0, 1.0), "said at once");
    assert!(!line.moves(after(start, 10), MotionScale::Off), "no frames");
}

#[test]
fn only_the_ways_that_hide_make_a_dock_hide() {
    assert!(DockRoom::MovesAside.hides() && DockRoom::AlwaysHides.hides() && !DockRoom::Stays.hides());
    assert!(super::DockHiding::new(DockRoom::MovesAside).is_free(), "out until a window says otherwise");
    assert!(!super::DockHiding::new(DockRoom::AlwaysHides).is_free());
}
