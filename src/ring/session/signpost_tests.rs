//! A ring of signposts steered: the plate under the pointer comes before its
//! direction, held or open, no way from one plate to another opens or leaves
//! a ring, and the keys, the second ring, and what cannot run answer as on the
//! comb.

// -- Std Imports --
use std::time::Duration;

// -- Crate Imports --
use super::super::geometry::{PUSH_DISTANCE, Rect};
use super::super::signposts::Plate;
use super::*;

const PRESS: Point = Point::new(960.0, 540.0);

fn slots() -> Vec<Slot> {
    let mut slots = vec![Slot::Leaf(Leaf::Ready); 8];
    slots[0] = Slot::Second(vec![Leaf::Ready, Leaf::Empty, Leaf::Off]);
    slots[3] = Slot::Leaf(Leaf::Empty);
    slots[5] = Slot::Leaf(Leaf::Off);
    slots
}

fn form() -> Form {
    let (short, long) = (Plate::of("Lock", false), Plate::of("A name of two lines", false));
    let first = (0..8).map(|at| if at % 2 == 0 { short } else { long }).collect();
    Form::Signposts { first, second: std::iter::once(vec![short, long, short, short]).chain((1..8).map(|_| Vec::new())).collect() }
}

fn opened(form: Form, pointer: Point, scale: f64) -> Session {
    let bounds = Rect { left: 0.0, top: 0.0, right: 1920.0, bottom: 1080.0 };
    Session::open(slots(), form, 0.0, Screen { bounds, scale }, 1.0, Duration::ZERO, pointer).0
}

fn held() -> Session {
    opened(form(), PRESS, 1.0)
}

fn send(session: &mut Session, event: Event) -> Answer {
    session.handle(Duration::from_millis(900), event)
}

fn tapped(form: Form) -> Session {
    let mut session = opened(form, PRESS, 1.0);
    let centre = session.centre();
    assert_eq!(session.handle(Duration::from_millis(100), Event::Release(centre)), Answer::Redraw);
    session
}

/// Every point of a grid over the plate of slot `index`, a unit inside it.
fn over(session: &Session, index: usize) -> Vec<Point> {
    let plate = session.layout().cells[index].content;
    let share = |low: f64, high: f64, tenth: i32| low + 1.0 + (high - low - 2.0) * f64::from(tenth) / 10.0;
    (0..=10)
        .flat_map(|x| (0..=10).map(move |y| (x, y)))
        .map(|(x, y)| session.centre() + Point::new(share(plate.left, plate.right, x), share(plate.top, plate.bottom, y)))
        .collect()
}

#[test]
fn a_hold_picks_the_slot_of_its_direction_as_on_the_comb() {
    let (mut signs, mut comb) = (held(), opened(Form::Comb, PRESS, 1.0));
    for angle in 0..360 {
        let reach = |session: &Session| session.centre() + Point::polar(f64::from(angle), 100.0);
        let (at, beside) = (reach(&signs), reach(&comb));
        send(&mut signs, Event::Move(at));
        send(&mut comb, Event::Move(beside));
        assert_eq!(signs.aim(), comb.aim(), "{angle}");
    }
    let at = signs.centre() + Point::polar(45.0, 100.0);
    assert_eq!(send(&mut signs, Event::Release(at)), Answer::Run(Choice { slot: 1, inner: None }));
}

#[test]
fn a_ring_that_stands_open_lights_and_runs_the_plate_under_the_pointer() {
    for index in 0..8 {
        for point in over(&tapped(form()), index) {
            let mut session = tapped(form());
            send(&mut session, Event::Move(point));
            assert_eq!(session.parent(), None, "going to a plate is no push: {index}");
            let expected = (index != 3).then_some(Aim::Slot(index));
            assert_eq!(session.aim(), expected, "{index} at {point:?}");
            let answer = send(&mut session, Event::Click(point));
            match index {
                0 => assert!(matches!(answer, Answer::Moved(_)) && session.parent() == Some(0)),
                3 | 5 => assert_eq!(answer, Answer::Redraw, "nothing to run"),
                _ => assert_eq!(answer, Answer::Run(Choice { slot: index, inner: None })),
            }
        }
    }
}

/// Rings of `count` slots that all open a second one, short names, long ones
/// and both.
fn rings(count: usize) -> Vec<(Vec<Slot>, Form)> {
    let (short, long) = (Plate::of("Lock", false), Plate::of("A name of two lines", true));
    let inner = |plate: Plate| vec![plate; count.min(8)];
    let of = |plates: Vec<Plate>| {
        let slots = vec![Slot::Second(vec![Leaf::Ready; count.min(8) - 1]); count];
        (slots, Form::Signposts { second: plates.iter().map(|&plate| inner(plate)).collect(), first: plates })
    };
    let mixed = (0..count).map(|at| if at % 2 == 0 { short } else { long }).collect();
    vec![of(vec![short; count]), of(vec![long; count]), of(mixed)]
}

/// The corners and the middle of a plate, just inside it.
fn spots(session: &Session, index: usize) -> [Point; 5] {
    let plate = session.layout().cells[index].content;
    let (left, right, top, bottom) = (plate.left + 0.5, plate.right - 0.5, plate.top + 0.5, plate.bottom - 0.5);
    let middle = Point::new((left + right) / 2.0, (top + bottom) / 2.0);
    [middle, Point::new(left, top), Point::new(right, top), Point::new(left, bottom), Point::new(right, bottom)]
        .map(|spot| session.centre() + spot)
}

/// Walk the pointer between every two spots of every two plates of the ring in
/// use: it stays that ring, and each plate is aimed at all along it.
fn walk_all(session: &mut Session) {
    let (parent, count, layout, centre) = (session.parent(), session.count(), session.layout(), session.centre());
    for (from, to) in (0..count).flat_map(|from| (0..count).map(move |to| (from, to))) {
        let (starts, ends) = (spots(session, from), spots(session, to));
        for (start, end) in starts.into_iter().flat_map(|start| ends.map(|end| (start, end))) {
            for share in (0..=24).map(|step| f64::from(step) / 24.0) {
                let at = Point::new(start.x + (end.x - start.x) * share, start.y + (end.y - start.y) * share);
                let answer = send(session, Event::Move(at));
                assert!(!matches!(answer, Answer::Moved(_)) && session.parent() == parent, "{count}: {from} to {to} at {at:?}");
                if let Some(plate) = layout.plate_at(at - centre) {
                    assert_eq!(session.aim(), Some(Aim::Slot(plate)), "{count}: {at:?}");
                }
            }
        }
    }
}

#[test]
fn no_way_between_two_plates_opens_or_leaves_a_ring_and_each_plate_is_its_own_slot() {
    let bounds = Rect { left: 0.0, top: 0.0, right: 1920.0, bottom: 1080.0 };
    for count in 2..=8 {
        for (slots, form) in rings(count) {
            for tap in [false, true] {
                let mut session = Session::open(slots.clone(), form.clone(), 0.0, Screen { bounds, scale: 1.0 }, 1.0, Duration::ZERO, PRESS).0;
                if tap {
                    session.stand_open(false);
                }
                walk_all(&mut session);
                // Its second ring, pushed into upwards and at a slant.
                for slot in [0, 1] {
                    let angle = session.layout().cells[slot].angle;
                    let past = session.centre() + Point::polar(angle, PUSH_DISTANCE.max(session.layout().reach(angle)) + 1.0);
                    assert!(matches!(send(&mut session, Event::Move(past)), Answer::Moved(_)), "{count}: {slot}");
                    walk_all(&mut session);
                    session.back();
                }
            }
        }
    }
}

#[test]
fn a_straight_flick_picks_its_slot_however_far_it_goes() {
    for count in 1..=8 {
        for (slots, form) in rings(count.max(2)).into_iter().map(|(_, form)| (vec![Slot::Leaf(Leaf::Ready); count.max(2)], form)) {
            for reach in 35..400 {
                let bounds = Rect { left: 0.0, top: 0.0, right: 1920.0, bottom: 1080.0 };
                let mut session = Session::open(slots.clone(), form.clone(), 0.0, Screen { bounds, scale: 1.0 }, 1.0, Duration::ZERO, PRESS).0;
                for slot in 0..slots.len() {
                    let at = session.centre() + Point::polar(session.layout().cells[slot].angle, f64::from(reach));
                    send(&mut session, Event::Move(at));
                    assert_eq!(session.aim(), Some(Aim::Slot(slot)), "{count} at {reach}");
                }
            }
        }
    }
}

#[test]
fn a_large_ring_stays_whole_on_a_small_screen_with_its_second_ring() {
    let (scale, size) = (1.5, 1.2);
    let units = scale * size;
    let bounds = Rect { left: 0.0, top: 0.0, right: 1024.0, bottom: 768.0 };
    for count in 2..=8 {
        for (slots, form) in rings(count) {
            for (x, y) in [(512.0, 384.0), (0.0, 0.0), (1023.0, 0.0), (0.0, 767.0), (1023.0, 767.0), (512.0, 0.0), (0.0, 384.0)] {
                for parent in 0..count {
                    let mut session =
                        Session::open(slots.clone(), form.clone(), 0.0, Screen { bounds, scale }, size, Duration::ZERO, Point::new(x, y)).0;
                    let whole = |session: &Session| {
                        for cell in session.layout().cells {
                            let (centre, plate) = (session.centre(), cell.content);
                            let across = centre.x + plate.left * units >= 0.0 && centre.x + plate.right * units <= bounds.right;
                            let down = centre.y + plate.top * units >= 0.0 && centre.y + plate.bottom * units <= bounds.bottom;
                            assert!(across && down, "{count} at {x} {y}, {parent}: {centre:?} {plate:?}");
                        }
                    };
                    whole(&session);
                    session.stand_open(true);
                    send(&mut session, Event::Key(Key::Digit(parent as u8 + 1)));
                    assert_eq!(session.parent(), Some(parent));
                    whole(&session);
                }
            }
        }
    }
}

#[test]
fn pushing_past_a_parent_opens_its_ring_and_past_back_leaves_it() {
    let mut session = held();
    let past = |session: &Session, slot: usize| {
        session.centre() + Point::polar(session.layout().cells[slot].angle, PUSH_DISTANCE + 5.0)
    };
    let at = past(&session, 0);
    assert!(matches!(send(&mut session, Event::Move(at)), Answer::Moved(_)));
    assert_eq!((session.parent(), session.layout().cells.len()), (Some(0), 4));
    let back = past(&session, 0);
    assert!(matches!(send(&mut session, Event::Move(back)), Answer::Moved(_)));
    assert_eq!(session.parent(), None);
}

#[test]
fn the_keys_walk_pick_and_go_back_as_on_the_comb() {
    let (mut signs, mut comb) = (tapped(form()), tapped(Form::Comb));
    let keys = [Key::Right, Key::Right, Key::Right, Key::Left, Key::Digit(4), Key::Digit(6), Key::Digit(1), Key::Down, Key::Down, Key::Escape, Key::Digit(1), Key::Digit(3)];
    for key in keys {
        let kind = |answer: Answer| std::mem::discriminant(&answer);
        assert_eq!(kind(send(&mut signs, Event::Key(key))), kind(send(&mut comb, Event::Key(key))), "{key:?}");
        assert_eq!((signs.focus(), signs.parent(), signs.shows_numbers()), (comb.focus(), comb.parent(), comb.shows_numbers()), "{key:?}");
    }
    assert_eq!(send(&mut signs, Event::Key(Key::Digit(2))), Answer::Run(Choice { slot: 0, inner: Some(0) }));
}

#[test]
fn both_rings_stay_whole_at_every_edge_and_scale_whichever_way_the_second_opens() {
    for scale in [1.0, 1.25, 1.5, 1.75, 2.0] {
        for x in [0.0, 960.0, 1919.0] {
            for y in [0.0, 540.0, 1079.0] {
                for by_key in [true, false] {
                    let mut session = opened(form(), Point::new(x, y), scale);
                    let whole = |session: &Session| {
                        let (centre, reach) = (session.centre(), session.layout().extent());
                        let inside = centre.x + reach.left * scale >= 0.0
                            && centre.x + reach.right * scale <= 1920.0
                            && centre.y + reach.top * scale >= 0.0
                            && centre.y + reach.bottom * scale <= 1080.0;
                        assert!(inside, "{x} {y} at {scale}, by key {by_key}: {centre:?} {reach:?}");
                    };
                    whole(&session);
                    if by_key {
                        session.stand_open(true);
                        send(&mut session, Event::Key(Key::Digit(1)));
                    } else {
                        let up = session.centre() + Point::polar(0.0, (PUSH_DISTANCE + 5.0) * scale);
                        send(&mut session, Event::Move(up));
                    }
                    assert_eq!(session.parent(), Some(0), "{x} {y} at {scale}");
                    whole(&session);
                }
            }
        }
    }
}
