//! A press on a file of the open card that moves: when it is a drag, when it
//! stays a click, and which parts are never dragged.

// -- Crate Imports --
use super::card::{CardAct, CardPart};
use super::card_tests::{button, card, holding, middle, opened, show};
use super::open::{CardOutcome, CardPointer};
use crate::render::{LogicalPoint, MotionScale};

#[test]
fn a_press_that_moves_past_the_system_s_distance_drags_the_file_and_one_that_does_not_opens_it() {
    let mut content = holding(4);
    content.slots[2].gone = true;
    let (mut notch, _) = opened(&content, 1365.0, MotionScale::Off);
    notch.follow_drag_distance((6.0, 3.0));
    let from = middle(card(&notch).slot_bounds(1));
    let by = |across: f32, down: f32| CardPointer::Moved(LogicalPoint { x: from.x + across, y: from.y + down });
    assert_eq!(notch.card_pointer(by(40.0, 0.0)).act, None, "no button is down");
    notch.card_pointer(CardPointer::Pressed(from));
    for near in [by(6.0, 3.0), by(-6.0, -3.0), by(0.0, 0.0)] {
        assert_eq!(notch.card_pointer(near).act, None, "{near:?}");
    }
    assert_eq!(notch.card_pointer(CardPointer::Released(from)).act, Some(CardAct::Open(1)));
    for (across, down) in [(6.5, 0.0), (0.0, -3.5), (300.0, 0.0)] {
        notch.card_pointer(CardPointer::Pressed(from));
        assert_eq!(notch.card_pointer(by(across, down)).act, Some(CardAct::Drag(1)), "{across} {down}");
        assert_eq!(notch.card_pointer(by(across, down)).act, None, "once");
        show(&mut notch, &content);
        let bar = LogicalPoint { x: from.x, y: 15.0 };
        assert_eq!(notch.card_pointer(CardPointer::Released(bar)), CardOutcome::default(), "its release is no click, on the notch either");
    }
    let remove = middle(super::slots::remove_button(card(&notch).slot_bounds(1)));
    let add = button(&notch, CardPart::Add);
    for still in [middle(card(&notch).slot_bounds(2)), remove, add] {
        notch.card_pointer(CardPointer::Pressed(still));
        assert_eq!(notch.card_pointer(CardPointer::Moved(LogicalPoint { x: still.x, y: still.y + 50.0 })).act, None, "a file that is gone and a button stay");
        notch.card_pointer(CardPointer::Left);
    }
    notch.card_pointer(CardPointer::Pressed(from));
    notch.card_pointer(CardPointer::Left);
    assert_eq!(notch.card_pointer(by(50.0, 0.0)).act, None, "the press was taken away");
}
