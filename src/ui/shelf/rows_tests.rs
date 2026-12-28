//! The rows of the open card: how many files stand in one and how many rows
//! show on a screen, where the wheel and the keys take them, and what a file
//! that comes or goes does to them.

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::card::{CardAct, CardPart};
use super::card_tests::{card, holding, middle, opened, opened_on, show};
use super::notch::ShelfNotch;
use super::open::{CardKey, CardOutcome, CardPointer};
use super::rows::{LEAD, ROW};
use super::slots::remove_button;
use crate::render::{LogicalPoint, LogicalRect, MotionScale};

fn focused(notch: &ShelfNotch) -> usize {
    let Some(CardPart::Slot(index)) = card(notch).focused else { panic!("a slot") };
    index
}

fn is_whole(notch: &ShelfNotch, index: usize) -> bool {
    let (bounds, run) = (card(notch).slot_bounds(index), card(notch).run());
    bounds.top >= run.top && bounds.bottom <= run.bottom
}

#[test]
fn a_row_holds_three_to_six_files_by_the_screen_and_a_card_three_rows_at_most() {
    // The screen, the files, how many slots wide the card is, and its foot.
    let shows = [
        ((1920.0, 1080.0), 1, 3, 263.0),
        ((1920.0, 1080.0), 4, 4, 263.0),
        ((1920.0, 1080.0), 6, 6, 263.0),
        ((1920.0, 1080.0), 7, 6, 445.0),
        ((1920.0, 1080.0), 18, 6, 627.0),
        ((1920.0, 1080.0), 19, 6, 721.0),
        ((3840.0, 2160.0), 50, 6, 721.0),
        ((1366.0, 768.0), 10, 5, 445.0),
        ((1280.0, 720.0), 8, 4, 445.0),
        ((1024.0, 768.0), 6, 3, 445.0),
        ((960.0, 540.0), 6, 3, 357.0),
    ];
    for (screen, files, slots, foot) in shows {
        let (notch, _) = opened_on(&holding(files), screen, MotionScale::Off);
        assert_eq!(card(&notch).hangs(), (24.0 + slots as f32 * 176.0, foot), "{files} on {screen:?}");
        assert!(foot <= screen.1 * 0.7);
    }
    for screen in [(1366.0, 768.0), (1280.0, 720.0), (1536.0, 864.0), (960.0, 540.0), (540.0, 960.0)] {
        let (notch, _) = opened_on(&holding(50), screen, MotionScale::Off);
        let (wide, foot) = card(&notch).hangs();
        assert!(foot <= screen.1 * 0.7 && wide <= screen.0 - 40.0, "{screen:?}: {wide} x {foot}");
        let sight = card(&notch).in_sight();
        assert!(!is_whole(&notch, sight.end - 1) && is_whole(&notch, 0), "{screen:?}: a part of the next row shows");
        assert!(sight.clone().all(|index| card(&notch).slot_bounds(index).right <= card(&notch).run().right), "{screen:?}");
    }
}

#[test]
fn files_fill_a_row_from_the_left_then_the_next() {
    let (notch, _) = opened(&holding(8), 1920.0, MotionScale::Off);
    let at = |index| card(&notch).slot_bounds(index);
    assert!((1..6).all(|index| at(index).left == at(index - 1).left + 176.0 && at(index).top == at(0).top));
    assert_eq!((at(6).left, at(6).top, at(7).left), (at(0).left, at(0).top + ROW, at(1).left));
    assert!((at(0).left + at(5).right - 1920.0).abs() < 0.01, "in the middle under the notch");
}

#[test]
fn a_notch_of_the_wheel_is_a_row_and_both_ends_stop_it() {
    let (mut notch, _) = opened(&holding(40), 1920.0, MotionScale::Off);
    let nothing = CardOutcome::default();
    let turn = |notch: &mut ShelfNotch, by| notch.card_pointer(CardPointer::Wheel(by));
    assert_eq!(turn(&mut notch, 1.0), nothing, "at the first row");
    for row in 1..=3 {
        assert!(turn(&mut notch, -1.0).redraw);
        assert_eq!(card(&notch).scroll, row as f32 * ROW - LEAD);
        assert!(is_whole(&notch, row * 6), "clear of the fade");
    }
    assert!(turn(&mut notch, -9.0).redraw && turn(&mut notch, -1.0) == nothing, "at the last");
    assert!(is_whole(&notch, 39) && card(&notch).in_sight().end == 40);
    assert!(card(&notch).slot_bounds(23).bottom > card(&notch).run().top + LEAD, "part of a row shows at the head");
    turn(&mut notch, 1.0);
    assert_eq!(card(&notch).scroll, 3.0 * ROW - LEAD, "back on whole rows");
    turn(&mut notch, 0.25);
    assert_eq!(card(&notch).scroll, 2.75 * ROW - LEAD, "a finer wheel moves as finely");
}

#[test]
fn the_arrows_go_along_the_files_and_between_the_rows_and_what_has_the_keyboard_is_in_sight() {
    let (mut notch, _) = opened(&holding(40), 1920.0, MotionScale::Off);
    notch.card_key(CardKey::First);
    for (key, to) in [(CardKey::Left, 0), (CardKey::Down, 6), (CardKey::Left, 5), (CardKey::Right, 6), (CardKey::Up, 0)] {
        notch.card_key(key);
        assert_eq!(focused(&notch), to, "{key:?}");
    }
    notch.card_key(CardKey::Right);
    notch.card_key(CardKey::Up);
    assert_eq!(card(&notch).focused, Some(CardPart::Add), "over the first row");
    notch.card_key(CardKey::Down);
    notch.card_key(CardKey::Left);
    for _ in 0..5 {
        notch.card_key(CardKey::Right);
    }
    for to in [11, 17, 23, 29, 35, 39, 39] {
        notch.card_key(CardKey::Down);
        assert_eq!(focused(&notch), to, "the last row has no sixth file");
        assert!(is_whole(&notch, to), "{to}");
    }
    for to in (0..39).rev() {
        notch.card_key(CardKey::Left);
        assert!(focused(&notch) == to && is_whole(&notch, to), "{to}");
    }
    notch.card_key(CardKey::Last);
    assert!(focused(&notch) == 39 && is_whole(&notch, 39));
    notch.card_pointer(CardPointer::Wheel(9.0));
    show(&mut notch, &holding(40));
    assert_eq!(card(&notch).scroll, 0.0, "the same files again leave the wheel's place");
    show(&mut notch, &holding(38));
    assert!(focused(&notch) == 37 && is_whole(&notch, 37), "fewer bring the keyboard's into sight");
}

#[test]
fn a_file_more_or_less_moves_the_card_s_foot_with_its_spring_and_at_once_without_motion() {
    let (mut notch, _) = opened(&holding(6), 1920.0, MotionScale::Full);
    let high = notch.window_height();
    show(&mut notch, &holding(7));
    assert!(notch.moves() && notch.height.value == 263.0 && notch.window_height() > high + 150.0);
    let (mut at, mut feet) = (Instant::now(), vec![263.0]);
    while let Some(wait) = notch.wait(at, false) {
        at += wait;
        notch.step(at);
        feet.push(notch.height.value);
        assert!(notch.height.value < notch.window_height());
    }
    assert!(feet.windows(2).all(|two| (two[1] - two[0]).abs() < 30.0) && feet.last() == Some(&445.0), "{feet:?}");
    let (mut still, _) = opened(&holding(7), 1920.0, MotionScale::Off);
    show(&mut still, &holding(6));
    assert!(!still.moves() && still.height.value == 263.0);
}

#[test]
fn its_window_is_tall_for_a_card_alone_and_holds_one_that_is_turned_back_at_full_speed() {
    let closed = ShelfNotch::closed_window_height();
    for stop in [40, 80, 120, 200] {
        let (mut notch, now) = opened(&holding(1), 1920.0, MotionScale::Off);
        notch.fold(now);
        assert_eq!(notch.window_height(), closed);
        assert!(closed < 226.0);
        notch.follow_motion(MotionScale::Full);
        let device = crate::render::RenderDevice::new().expect("a render device");
        notch.open(&holding(50), (crate::locale::Catalog::english(), &device.text_core().measure_context()), now);
        let mut at = now;
        while at < now + Duration::from_millis(stop) {
            at += Duration::from_millis(8);
            notch.step(at);
        }
        notch.fold(at);
        let high = notch.window_height();
        while let Some(wait) = notch.wait(at, false) {
            assert!(notch.height.value < high && notch.window_height() == high, "{stop}: {}", notch.height.value);
            at += wait;
            notch.step(at);
        }
        assert_eq!(notch.window_height(), closed, "{stop}");
    }
}

#[test]
fn a_second_click_where_a_file_was_taken_off_takes_no_other() {
    let (mut notch, _) = opened(&holding(9), 1920.0, MotionScale::Off);
    let button = |notch: &ShelfNotch, index| middle(remove_button(card(notch).slot_bounds(index)));
    let click = |notch: &mut ShelfNotch, at: LogicalPoint| {
        notch.card_pointer(CardPointer::Moved(at));
        notch.card_pointer(CardPointer::Pressed(at));
        notch.card_pointer(CardPointer::Released(at)).act
    };
    for taken in [2, 6] {
        let at = button(&notch, taken);
        assert_eq!(click(&mut notch, at), Some(CardAct::Remove(taken)));
        let mut content = holding(9);
        content.slots.remove(taken);
        show(&mut notch, &content);
        assert_eq!(click(&mut notch, at), None, "another file's button came under the pointer");
        show(&mut notch, &content);
        assert_eq!(click(&mut notch, at), None, "drawn again");
        let LogicalRect { left, top, .. } = card(&notch).slot_bounds(taken);
        notch.card_pointer(CardPointer::Moved(LogicalPoint { x: left + 40.0, y: top + 90.0 }));
        assert_eq!(click(&mut notch, at), Some(CardAct::Remove(taken)), "once the pointer has left it");
        show(&mut notch, &holding(9));
        notch.card_pointer(CardPointer::Left);
    }
    let at = button(&notch, 3);
    notch.card_pointer(CardPointer::Moved(at));
    show(&mut notch, &holding(9));
    assert_eq!(click(&mut notch, at), Some(CardAct::Remove(3)), "its own file is still there");
}
