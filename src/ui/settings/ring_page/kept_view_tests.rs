//! What the person sees kept across a fresh list and across Back: the rows
//! the wheel left, the row under the pointer, the focus on the first ring.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::RingPart;
use super::follow_tests::{SMALL, on, place};
use super::sample_tests::{Desk, FULL};
use crate::config::store_from_text;
use crate::ui::settings::outcome::SettingsOutcome;
use crate::ui::settings::pages::Page;
use crate::ui::settings::rows::RowId;
use crate::ui::settings::target::Target;
use crate::ui::start::{StartKey, StartModifiers, StartPointerEvent};

/// The page, somebody having acted in the window: each page from now on is a
/// step Back finds.
fn visited(text: &str) -> Desk {
    let mut desk = Desk::new(text);
    desk.view.fresh = false;
    desk
}

/// Forty commands, the numbers of `gone` left out.
fn many(gone: &[usize]) -> String {
    let command = |at: usize| format!("[command.c{at}]\nname = C{at}\nkind = open\ntarget = path:C:\\{at}\n");
    (0..40).filter(|at| !gone.contains(at)).map(command).collect()
}

/// Each offer seen, by name, with the top of its row.
fn rows(desk: &Desk) -> Vec<(String, f32)> {
    let offer = |target: &Target| match target {
        Target::Ring(RingPart::Offer(at)) => Some(desk.view.model.ring.offers[*at].face.name.clone()),
        _ => None,
    };
    desk.view.hits.iter().filter_map(|(bounds, target)| Some((offer(target)?, bounds.bottom))).collect()
}

fn wheel(desk: &mut Desk, notches: i32) {
    let outcome = desk.view.on_pointer(StartPointerEvent::Wheel { delta: notches * 120, control: false }, Instant::now());
    desk.act(outcome);
}

#[test]
fn a_fresh_list_keeps_the_rows_the_wheel_left_in_place() {
    for (gone, back) in [(&[][..], &[][..]), (&[2, 3], &[]), (&[], &[2, 3]), (&[30], &[])] {
        let mut desk = Desk::new(&many(gone));
        desk.press(RingPart::Add);
        wheel(&mut desk, -5);
        assert!(!desk.shows(RingPart::Offer(0)), "the focus is out of view");
        let before = rows(&desk);
        for _ in 0..2 {
            desk.store = store_from_text(&many(back));
            desk.refresh();
            assert_eq!(rows(&desk), before, "{gone:?} then {back:?}");
        }
        assert!(matches!(desk.view.focus, Some(Target::Ring(RingPart::Offer(_)))));
    }
}

#[test]
fn an_offer_landing_between_moves_neither_the_row_pointed_at_nor_the_focus_out_of_view() {
    for pointed in [true, false] {
        let mut desk = Desk::new(&many(&[1]));
        desk.press(RingPart::Add);
        // The focus on the last offer wholly seen.
        let shown = desk.view.model.ring.view.sheet.as_ref().expect("open").shown;
        let last = (shown / 40.0).floor() as usize - 1;
        for _ in 0..last {
            desk.key(StartKey::Down);
        }
        let position = place(&desk, RingPart::Offer(last - 1));
        if pointed {
            desk.view.on_pointer(StartPointerEvent::Moved { position }, Instant::now());
        }
        let row = |desk: &Desk| rows(desk).into_iter().find(|(name, _)| *name == format!("C{last}"));
        let before = row(&desk);
        assert!(before.is_some());
        desk.store = store_from_text(&many(&[]));
        desk.refresh();
        if pointed {
            assert_eq!(row(&desk), before);
        } else {
            assert_eq!(desk.view.focus, on(RingPart::Offer(last + 1)));
            assert!(desk.shows(RingPart::Offer(last + 1)));
        }
    }
}

#[test]
fn back_onto_the_page_finds_the_first_ring_as_it_was_left() {
    let mut desk = visited(FULL);
    desk.view.focus = on(RingPart::Remove(2));
    desk.view.scroll = 37.0;
    desk.view.go_to(Page::Hives);
    desk.view.go_back();
    assert_eq!((desk.view.page, desk.view.focus, desk.view.scroll), (Page::QuickRing, on(RingPart::Remove(2)), 37.0));
    assert!(!desk.view.model.ring.view.reveal, "nothing scrolls it away");
    // The line is gone meanwhile.
    desk.view.go_to(Page::Hives);
    desk.store = store_from_text(SMALL);
    desk.refresh();
    desk.view.go_back();
    assert_eq!(desk.view.focus, on(RingPart::Add));
    // A line of a second ring is not the same line of the first.
    let mut desk = visited(FULL);
    desk.press(RingPart::Remove(4));
    desk.press(RingPart::Edit(0));
    desk.view.focus = on(RingPart::Remove(0));
    desk.view.go_to(Page::Hives);
    desk.view.go_back();
    assert_eq!((desk.view.ring_shown(), desk.view.focus), (None, on(RingPart::Add)));
}

#[test]
fn nothing_walks_the_history_while_the_sheet_is_open() {
    let mut desk = visited(SMALL);
    desk.view.go_to(Page::Hives);
    desk.view.go_to(Page::QuickRing);
    desk.view.go_to(Page::Hives);
    desk.view.go_back();
    desk.refresh();
    desk.press(RingPart::Add);
    let alt = StartModifiers { control: false, alt: true, shift: false };
    for focus in [RingPart::Offer(0), RingPart::Close].map(Target::Ring).into_iter().chain([Target::Segment(RowId::RingFilter, 0)]) {
        desk.view.focus = Some(focus);
        desk.key_with(StartKey::Left, alt);
        desk.key_with(StartKey::Right, alt);
        let walked = [desk.view.go_back(), desk.view.go_forward()];
        assert!(walked.iter().all(|outcome| *outcome == SettingsOutcome::unchanged()));
        assert_eq!((desk.view.page, desk.view.focus), (Page::QuickRing, Some(focus)));
        assert!(desk.view.ring_sheet_open());
    }
    desk.key(StartKey::Escape);
    desk.view.go_forward();
    assert_eq!(desk.view.page, Page::Hives);
}
