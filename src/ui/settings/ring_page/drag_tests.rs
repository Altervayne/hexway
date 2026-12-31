//! Dragging on the items' card, by pointer events over a real settings file:
//! what each place a drop lands does, what cancels a drag, and the second
//! ring a rest opens.

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::RingPart;
use super::aim::RingOver;
use super::sample_tests::Desk;
use super::follow_tests::click;
use crate::config::store_from_text;
use crate::render::LogicalPoint;
use crate::ui::settings::target::Target;
use crate::ui::start::{StartButton, StartKey, StartModifiers, StartPointerEvent};

/// Lock, Terminal, a free slot, Pick colour.
const FOUR: &str = "[ring_item.a]\nslot = 1\ntarget = builtin:lock\n[ring_item.b]\nslot = 2\ntarget = builtin:terminal\n\
    [ring_item.d]\nslot = 4\ntarget = builtin:pick_colour\n";
/// Lock, a second ring holding one capture, Terminal.
const NESTED: &str = "[ring_item.a]\nslot = 1\ntarget = builtin:lock\n[ring_item.m]\nslot = 2\nname = More\n\
    [ring_inner.m.h]\nslot = 1\ntarget = builtin:snip_region\n[ring_item.c]\nslot = 3\ntarget = builtin:terminal\n";

/// The middle of what `part` answers on.
fn middle(desk: &Desk, part: RingPart) -> LogicalPoint {
    let (bounds, _) = desk.view.hits.iter().find(|(_, target)| *target == Target::Ring(part)).expect("drawn");
    LogicalPoint { x: (bounds.left + bounds.right) / 2.0, y: (bounds.top + bounds.bottom) / 2.0 }
}

fn strip(desk: &Desk) -> LogicalPoint {
    let strip = desk.view.ring_input.map.strip.expect("drawn");
    LogicalPoint { x: strip.left + 40.0, y: (strip.top + strip.bottom) / 2.0 }
}

fn event(desk: &mut Desk, event: StartPointerEvent, now: Instant) {
    let outcome = desk.view.on_pointer(event, now);
    desk.act(outcome);
}

/// Press on `from` and carry to `to`.
fn carry(desk: &mut Desk, from: LogicalPoint, to: LogicalPoint, now: Instant) {
    let (button, modifiers) = (StartButton::Primary, StartModifiers::default());
    event(desk, StartPointerEvent::Pressed { position: from, button, modifiers, touch: false }, now);
    // Past the lift first, as a moving pointer goes.
    let lifted = LogicalPoint { x: from.x + 9.0, y: from.y };
    event(desk, StartPointerEvent::Moved { position: lifted }, now);
    event(desk, StartPointerEvent::Moved { position: to }, now);
}

fn release(desk: &mut Desk, position: LogicalPoint, now: Instant) {
    let (button, modifiers) = (StartButton::Primary, StartModifiers::default());
    event(desk, StartPointerEvent::Released { position, button, modifiers }, now);
}

fn drag(desk: &mut Desk, from: LogicalPoint, to: LogicalPoint) {
    let now = Instant::now();
    carry(desk, from, to, now);
    release(desk, to, now);
}

#[test]
fn a_drop_swaps_moves_inserts_removes_or_goes_back() {
    let dropped = |from: usize, to: &dyn Fn(&Desk) -> LogicalPoint| {
        let mut desk = Desk::new(FOUR);
        let (from, to) = (middle(&desk, RingPart::Slot(from)), to(&desk));
        drag(&mut desk, from, to);
        desk.names()
    };
    let slot = |at: usize| move |desk: &Desk| middle(desk, RingPart::Slot(at));
    assert_eq!(dropped(0, &slot(1)), ["Terminal", "Lock", "-", "Pick colour"], "onto an item");
    assert_eq!(dropped(0, &slot(2)), ["-", "Terminal", "Lock", "Pick colour"], "onto a free slot");
    let gap = |desk: &Desk| middle(desk, RingPart::Gap(1));
    assert_eq!(dropped(3, &gap), ["Lock", "Pick colour", "Terminal", "-"], "between two");
    assert_eq!(dropped(0, &strip), ["-", "Terminal", "-", "Pick colour"], "on the strip");
    let away = |_: &Desk| LogicalPoint { x: 5.0, y: 300.0 };
    assert_eq!(dropped(0, &away), ["Lock", "Terminal", "-", "Pick colour"], "anywhere else");
}

#[test]
fn a_press_that_moves_less_than_8_is_a_click() {
    let mut desk = Desk::new(FOUR);
    let at = middle(&desk, RingPart::Slot(1));
    let now = Instant::now();
    let (button, modifiers) = (StartButton::Primary, StartModifiers::default());
    event(&mut desk, StartPointerEvent::Pressed { position: at, button, modifiers, touch: false }, now);
    event(&mut desk, StartPointerEvent::Moved { position: LogicalPoint { x: at.x + 5.0, y: at.y } }, now);
    release(&mut desk, at, now);
    assert_eq!(desk.view.model.ring.view.chosen, Some(1));
    assert_eq!(desk.names(), ["Lock", "Terminal", "-", "Pick colour"]);
}

#[test]
fn escape_and_a_model_changed_under_it_drop_the_drag() {
    for change in [false, true] {
        let mut desk = Desk::new(FOUR);
        let (from, to) = (middle(&desk, RingPart::Slot(0)), middle(&desk, RingPart::Slot(1)));
        let now = Instant::now();
        carry(&mut desk, from, to, now);
        assert!(desk.view.ring_dragging());
        if change {
            desk.store = store_from_text(&FOUR.replace("slot = 4", "slot = 5"));
            desk.refresh();
        } else {
            desk.key(StartKey::Escape);
        }
        assert!(!desk.view.ring_dragging());
        let file = desk.file();
        release(&mut desk, to, now);
        assert_eq!(desk.file(), file, "nothing is made of it");
    }
}

#[test]
fn a_rest_on_a_second_ring_opens_it_and_one_on_the_way_back_returns() {
    let mut desk = Desk::new(NESTED);
    let start = Instant::now();
    let (from, to) = (middle(&desk, RingPart::Slot(0)), middle(&desk, RingPart::Slot(1)));
    carry(&mut desk, from, to, start);
    assert!(desk.view.picture_frame(start).is_some(), "it asks to be woken");
    assert!(!desk.view.ring_hold_due(start + Duration::from_millis(599)));
    assert!(desk.view.ring_hold_due(start + Duration::from_millis(600)));
    desk.draw();
    assert_eq!(desk.view.ring_shown(), Some("m"));
    let back = middle(&desk, RingPart::Back);
    event(&mut desk, StartPointerEvent::Moved { position: back }, start);
    assert!(desk.view.ring_hold_due(start + Duration::from_millis(700)));
    assert_eq!(desk.view.ring_shown(), None);
    desk.draw();
    event(&mut desk, StartPointerEvent::Moved { position: to }, start);
    assert!(desk.view.ring_hold_due(start + Duration::from_millis(1400)));
    desk.draw();
    let free = middle(&desk, RingPart::Slot(0));
    release(&mut desk, free, start);
    let ids = desk.store.ring().ring(Some("m")).expect("a ring").len();
    assert_eq!((ids, desk.names()), (2, vec!["Lock".to_owned(), "Capture region".to_owned()]));
    desk.view.go_to(crate::ui::settings::pages::Page::Hives);
}

#[test]
fn a_drop_on_a_second_ring_moves_in_and_one_on_the_way_back_moves_out() {
    let mut desk = Desk::new(NESTED);
    let (from, into) = (middle(&desk, RingPart::Slot(0)), middle(&desk, RingPart::Slot(1)));
    drag(&mut desk, from, into);
    assert_eq!(desk.names(), ["-", "More", "Terminal"]);
    let now = Instant::now();
    click(&mut desk, into, now);
    desk.press(RingPart::Slot(1));
    assert_eq!(desk.view.ring_shown(), Some("m"));
    let (held, back) = (middle(&desk, RingPart::Slot(0)), middle(&desk, RingPart::Back));
    drag(&mut desk, held, back);
    assert_eq!(desk.store.ring().ring(Some("m")).expect("a ring").len(), 1);
    desk.press(RingPart::Back);
    assert_eq!(desk.names(), ["Capture region", "More", "Terminal"], "into the first free slot");
}

#[test]
fn in_the_list_a_line_s_middle_swaps_its_edges_insert_and_a_free_line_drags_to_the_strip() {
    let text = format!("[quick_ring]\neditor = list\n{FOUR}");
    let line = |desk: &Desk, at: usize, down: f32| {
        let bounds = desk.view.ring_input.map.lines[at];
        LogicalPoint { x: bounds.left + 80.0, y: bounds.top + bounds.height() * down }
    };
    let dropped = |from: usize, to: &dyn Fn(&Desk) -> LogicalPoint| {
        let mut desk = Desk::new(&text);
        let (from, to) = (line(&desk, from, 0.5), to(&desk));
        drag(&mut desk, from, to);
        desk.names()
    };
    assert_eq!(dropped(0, &|desk| line(desk, 1, 0.5)), ["Terminal", "Lock", "-", "Pick colour"]);
    assert_eq!(dropped(1, &|desk| line(desk, 0, 0.1)), ["Terminal", "Lock", "-", "Pick colour"]);
    assert_eq!(dropped(0, &|desk| line(desk, 3, 0.9)), ["Terminal", "-", "Pick colour", "Lock"]);
    assert_eq!(dropped(2, &|desk| line(desk, 0, 0.1)), ["-", "Lock", "Terminal", "Pick colour"], "a free line moves");
    assert_eq!(dropped(2, &strip), ["Lock", "Terminal", "Pick colour"], "and closes on the strip");
}

#[test]
fn a_drop_anywhere_round_an_empty_second_ring_takes_its_first_slot() {
    let text = "[ring_item.a]\nslot = 1\ntarget = builtin:lock\n[ring_item.m]\nslot = 2\nname = More\n";
    let now = Instant::now();
    let tried = (0..24).map(|step| {
        let mut desk = Desk::new(text);
        let (from, into) = (middle(&desk, RingPart::Slot(0)), middle(&desk, RingPart::Slot(1)));
        carry(&mut desk, from, into, now);
        assert!(desk.view.ring_hold_due(now + Duration::from_secs(2)), "the second ring opens under it");
        desk.draw();
        let stage = desk.view.ring_input.map.stage.expect("drawn");
        let turn = step as f32 * std::f32::consts::TAU / 24.0;
        let reach = 70.0 * stage.size;
        let to = LogicalPoint { x: stage.centre.x + reach * turn.cos(), y: stage.centre.y + reach * turn.sin() };
        event(&mut desk, StartPointerEvent::Moved { position: to }, now);
        let aimed = desk.view.ring_aim(to);
        release(&mut desk, to, now);
        (aimed, desk.store.ring().ring(Some("m")).map(<[_]>::len))
    });
    let mut landed = 0;
    for (aimed, held) in tried {
        if aimed != RingOver::Nothing && aimed != RingOver::Back {
            assert_eq!((aimed, held), (RingOver::Slot(0), Some(1)));
            landed += 1;
        }
    }
    assert!(landed > 12, "{landed}");
}
