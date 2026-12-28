//! The open card: what fits where in every language and on every width, what
//! the pointer and the keys do on it, and that open or closed it asks for no
//! wait once it rests.

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::card::{CardAct, CardNotice, CardPart, ShelfCard};
use super::notch::{NotchFrame, ShelfNotch};
use super::open::{CardKey, CardOutcome, CardPointer, ShelfContent};
use super::detail::{ShelfFacts, shelf_detail};
use super::slots::{SLOT, ShelfSlot};
use crate::locale::{Catalog, offered_languages};
use crate::render::theme::Palette;
use crate::render::{DpiScale, LogicalPoint, LogicalRect, LogicalSize, MotionScale, RenderDevice, TextStyle};
use crate::ui::IconOf;
use crate::ui::copy::{SHELF_CLEARED, SHELF_FILES_ONLY, SHELF_FULL, SHELF_NOT_COPIED, SHELF_NOT_KEPT, SHELF_NOT_READ, SHELF_NOT_SAVED, SHELF_NOT_DROPPED, SHELF_REMOVED, SHELF_TEMPORARY, SHELF_TOO_LARGE, SHELF_UNREAD};

const FRAME: NotchFrame<'static> = NotchFrame { palette: &Palette::CORRIDOR, glass: None, tint: &[] };

fn slot(name: &str) -> ShelfSlot {
    let detail = vec!["1.2 MB, 4 min ago".to_owned(), "4 min ago".to_owned()];
    ShelfSlot { name: name.to_owned(), detail, gone: false, away: false, folder: false, icon: Some(IconOf::Path(format!("C:\\{name}"))), thumbnail: None }
}

pub(super) fn holding(files: usize) -> ShelfContent {
    ShelfContent { slots: (0..files).map(|index| slot(&format!("file {index}.txt"))).collect(), notice: None }
}

/// An open notch of `content` on a screen `width` wide, and the instant it
/// rests.
pub(super) fn opened(content: &ShelfContent, width: f32, motion: MotionScale) -> (ShelfNotch, Instant) {
    let device = RenderDevice::new().expect("a render device");
    let mut notch = ShelfNotch::new(false, LogicalSize { width, height: 32.0 });
    notch.follow_motion(motion);
    notch.open(content, (Catalog::english(), &device.text_core().measure_context()), Instant::now());
    let mut now = Instant::now();
    for _ in 0..400 {
        let Some(wait) = notch.wait(now, false) else {
            return (notch, now);
        };
        now += wait;
        notch.step(now);
    }
    panic!("it never rests");
}

pub(super) fn show(notch: &mut ShelfNotch, content: &ShelfContent) {
    let device = RenderDevice::new().expect("a render device");
    assert!(notch.show(content, (Catalog::english(), &device.text_core().measure_context()), Instant::now()));
}

pub(super) fn card(notch: &ShelfNotch) -> &ShelfCard {
    notch.card.as_ref().expect("a card")
}

pub(super) fn middle(bounds: LogicalRect) -> LogicalPoint {
    LogicalPoint { x: (bounds.left + bounds.right) / 2.0, y: (bounds.top + bounds.bottom) / 2.0 }
}

fn click(notch: &mut ShelfNotch, at: LogicalPoint) -> Option<CardAct> {
    notch.card_pointer(CardPointer::Pressed(at));
    notch.card_pointer(CardPointer::Released(at)).act
}

pub(super) fn button(notch: &ShelfNotch, part: CardPart) -> LogicalPoint {
    middle(card(notch).buttons.iter().find(|button| button.part == part).unwrap_or_else(|| panic!("{part:?}")).bounds)
}

#[test]
fn add_files_and_paste_stand_whole_in_every_language_whatever_the_card_says() {
    let device = RenderDevice::new().expect("a render device");
    let measure = device.text_core().measure_context();
    for language in offered_languages() {
        let catalog = Catalog::bundled(language).expect("bundled");
        let said = |key| catalog.text(key).to_owned();
        let full = catalog.fill(SHELF_FULL, ["50"]);
        let notices = [said(SHELF_FILES_ONLY), full, said(SHELF_NOT_KEPT), said(SHELF_NOT_READ), said(SHELF_NOT_SAVED), said(SHELF_UNREAD), said(SHELF_NOT_DROPPED), said(SHELF_TEMPORARY), catalog.count(SHELF_NOT_COPIED, 1, []), catalog.count(SHELF_NOT_COPIED, 50, []), catalog.fill(SHELF_TOO_LARGE, ["1.0 GB"])].map(|text| CardNotice { text, undo: false });
        let undone = [said(SHELF_CLEARED), said(SHELF_REMOVED), said(SHELF_NOT_SAVED)].map(|text| CardNotice { text, undo: true });
        let all: Vec<_> = std::iter::once(None).chain(notices.into_iter().chain(undone).map(Some)).collect();
        for (width, files) in [(1024.0, 0), (1024.0, 1), (1024.0, 50), (1365.0, 5), (2560.0, 50)] {
            for notice in &all {
                let card = ShelfCard::new(holding(files).slots, notice.as_ref(), width, (catalog, &measure));
                let place = format!("{language:?} {width} {files} {notice:?}");
                let (wide, foot) = card.hangs();
                assert!(wide <= width - 40.0 && foot <= 215.0, "{place}: {wide} x {foot}");
                let (text, style, says) = &card.says;
                assert!(says.right - says.left >= measure.measure_text(text, *style).width - 0.5, "{place}: what it says is cut");
                let parts: Vec<_> = card.head_parts().collect();
                assert!(parts.contains(&CardPart::Add) && parts.contains(&CardPart::Paste), "{place}: {parts:?}");
                assert_eq!(parts.contains(&CardPart::Undo), notice.as_ref().is_some_and(|notice| notice.undo), "{place}");
                let edge = (width - wide) / 2.0;
                let mut from = says.right;
                assert!(says.left >= edge + 19.0, "{place}");
                for button in &card.buttons {
                    let label = measure.measure_text(&button.label, super::card::SAYS).width;
                    assert!(button.bounds.left >= from + 11.0 && button.bounds.right - button.bounds.left >= label + 19.0, "{place}: {button:?}");
                    from = button.bounds.right;
                }
                assert!(from <= width - edge - 19.0, "{place}: past the card's edge");
            }
        }
        let plain = ShelfCard::new(holding(1).slots, None, 1024.0, (catalog, &measure));
        assert!(plain.head_parts().any(|part| part == CardPart::Clear), "{language:?}: with nothing said, Clear is there");
    }
}

#[test]
fn the_line_under_a_name_is_whole_in_every_language_with_its_size_left_out_if_need_be() {
    let device = RenderDevice::new().expect("a render device");
    let measure = device.text_core().measure_context();
    let day = 24 * 3600;
    let now = 1_794_560_400;
    for language in offered_languages() {
        let catalog = Catalog::bundled(language).expect("bundled");
        let ages = [5, 59 * 60, 23 * 3600].into_iter().chain((1..8).map(|days| days * day)).chain((1..12).map(|month| month * 30 * day));
        let facts = ages.map(|ago| ShelfFacts { bytes: Some(1023 << 20), added: Some(now - ago), ..ShelfFacts::default() });
        let gone = [ShelfFacts { missing: true, ..ShelfFacts::default() }, ShelfFacts { drive_absent: true, ..ShelfFacts::default() }];
        for facts in facts.chain(gone) {
            let lines = shelf_detail(facts, (now, 0), catalog);
            let fits = lines.iter().any(|line| measure.measure_text(line, TextStyle::Caption).width <= SLOT.0 - 2.0);
            assert!(fits, "{language:?}: {lines:?}");
        }
    }
}

#[test]
fn it_shows_four_to_seven_files_and_the_rest_by_the_wheel() {
    for (width, files, shown) in [(1024.0, 1, 4), (1024.0, 5, 5), (1024.0, 20, 7), (700.0, 20, 5), (2560.0, 50, 7)] {
        let (notch, _) = opened(&holding(files), width, MotionScale::Off);
        assert_eq!(card(&notch).hangs(), (24.0 + shown as f32 * 112.0, 215.0), "{width} {files}");
    }
    let (mut notch, _) = opened(&holding(9), 1365.0, MotionScale::Off);
    let nothing = CardOutcome::default();
    assert_eq!(notch.card_pointer(CardPointer::Wheel(1.0)), nothing, "at its start");
    assert!(notch.card_pointer(CardPointer::Wheel(-1.0)).redraw);
    for _ in 0..5 {
        notch.card_pointer(CardPointer::Wheel(-1.0));
    }
    assert_eq!(notch.card_pointer(CardPointer::Wheel(-1.0)), nothing, "at its end");
    let card = card(&notch);
    assert_eq!(card.in_sight().end, 9);
    assert!((card.slot_bounds(8).right - (card.run().right - 14.0)).abs() < 0.01);
}

#[test]
fn a_click_opens_removes_or_does_nothing_by_where_it_went_down_and_came_up() {
    let mut content = holding(4);
    content.slots[2].gone = true;
    let (mut notch, _) = opened(&content, 1365.0, MotionScale::Off);
    let at = |notch: &ShelfNotch, index| middle(card(notch).slot_bounds(index));
    let (first, gone) = (at(&notch, 0), at(&notch, 2));
    assert_eq!(click(&mut notch, first), Some(CardAct::Open(0)));
    assert_eq!(click(&mut notch, gone), None, "a file that is gone does not open");
    let corner = |notch: &ShelfNotch, index| middle(super::slots::remove_button(card(notch).slot_bounds(index)));
    let remove = corner(&notch, 2);
    assert_eq!(click(&mut notch, remove), Some(CardAct::Remove(2)), "and still leaves the shelf");
    notch.card_pointer(CardPointer::Pressed(first));
    assert_eq!(notch.card_pointer(CardPointer::Released(gone)).act, None, "it came up on another");
    for (part, act) in [(CardPart::Add, CardAct::Add), (CardPart::Paste, CardAct::Paste), (CardPart::Clear, CardAct::Clear)] {
        let place = button(&notch, part);
        assert_eq!(click(&mut notch, place), Some(act));
    }
    assert_eq!(click(&mut notch, LogicalPoint { x: 1365.0 / 2.0, y: 15.0 }), Some(CardAct::Close), "the notch itself closes it");
    assert_eq!(click(&mut notch, LogicalPoint { x: 1365.0 / 2.0 - 100.0, y: 58.0 }), None, "the card's own ground does nothing");
}

#[test]
fn every_part_is_reached_by_the_keyboard_and_escape_closes() {
    let (mut notch, _) = opened(&holding(9), 1024.0, MotionScale::Off);
    assert_eq!(card(&notch).focused, None, "no ring before a key");
    assert_eq!(notch.card_key(CardKey::Press).act, None);
    notch.card_key(CardKey::Next);
    assert_eq!(card(&notch).focused, Some(CardPart::Slot(0)));
    for _ in 0..8 {
        notch.card_key(CardKey::Right);
        let card = card(&notch);
        let Some(CardPart::Slot(index)) = card.focused else { panic!("a slot") };
        let (bounds, run) = (card.slot_bounds(index), card.run());
        assert!(bounds.left >= run.left && bounds.right <= run.right, "{index} is in sight");
    }
    assert_eq!(notch.card_key(CardKey::Press).act, Some(CardAct::Open(8)));
    assert_eq!(notch.card_key(CardKey::Remove).act, Some(CardAct::Remove(8)));
    let mut heads = Vec::new();
    for _ in 0..3 {
        notch.card_key(CardKey::Next);
        heads.push(card(&notch).focused);
    }
    assert_eq!(heads, [CardPart::Add, CardPart::Paste, CardPart::Clear].map(Some), "past the last file");
    notch.card_key(CardKey::Down);
    notch.card_key(CardKey::Up);
    assert_eq!(notch.card_key(CardKey::Press).act, Some(CardAct::Add));
    assert_eq!((notch.card_key(CardKey::Paste).act, notch.card_key(CardKey::Undo).act), (Some(CardAct::Paste), None), "nothing to undo");
    assert_eq!(notch.card_key(CardKey::Close).act, Some(CardAct::Close));
}

#[test]
fn a_file_taken_off_leaves_the_keyboard_on_the_one_that_took_its_place() {
    let (mut notch, _) = opened(&holding(3), 1024.0, MotionScale::Off);
    notch.card_key(CardKey::Next);
    notch.card_key(CardKey::Last);
    show(&mut notch, &holding(2));
    assert_eq!(card(&notch).focused, Some(CardPart::Slot(1)));
    let undo = Some(CardNotice { text: "Shelf cleared".to_owned(), undo: true });
    show(&mut notch, &ShelfContent { slots: Vec::new(), notice: undo });
    assert_eq!(card(&notch).focused, Some(CardPart::Add));
    assert_eq!(notch.card_key(CardKey::Undo).act, Some(CardAct::Undo));
    assert_eq!(card(&notch).hangs().1, 95.0, "one line");
}

#[test]
fn open_or_folded_it_waits_for_nothing_once_there_and_a_folded_one_forgets_its_card() {
    for motion in [MotionScale::Full, MotionScale::Reduced, MotionScale::Off] {
        let (mut notch, now) = opened(&holding(3), 1365.0, motion);
        assert_eq!((notch.wait(now, false), notch.moves()), (None, false), "{motion:?}");
        assert!(!notch.point(true, now), "the pointer has nothing to unfold");
        notch.fold(now);
        assert!(!notch.is_open());
        assert_eq!(notch.card_key(CardKey::Press), CardOutcome::default(), "one on its way out takes nothing");
        let mut at = now;
        while let Some(wait) = notch.wait(at, false) {
            at += wait;
            notch.step(at);
            assert!(at - now < Duration::from_secs(2), "{motion:?}: it never rests");
        }
        assert!(notch.card.is_none() && !notch.moves(), "{motion:?}");
    }
}

#[test]
fn over_a_maximized_window_it_hangs_nothing_below_the_bar_and_still_opens() {
    let now = Instant::now();
    let mut notch = ShelfNotch::new(false, LogicalSize { width: 1365.0, height: 32.0 });
    notch.follow_motion(MotionScale::Off);
    assert!(notch.lie_flat(true, now) && !notch.lie_flat(true, now));
    let foot = |notch: &ShelfNotch| notch.reach(DpiScale::from_dots_per_inch(96), &FRAME).iter().map(|part| part.bottom).fold(0.0, f32::max);
    assert_eq!(foot(&notch), 32.0);
    let device = RenderDevice::new().expect("a render device");
    notch.open(&holding(2), (Catalog::english(), &device.text_core().measure_context()), now);
    assert!(foot(&notch) >= 215.0);
    notch.fold(now);
    assert_eq!(foot(&notch), 32.0);
    assert!(notch.lie_flat(false, now) && foot(&notch) >= 39.0);
}

#[test]
fn its_window_holds_the_card_whatever_its_springs_do_and_clicks_reach_it_on_its_shape_alone() {
    let device = RenderDevice::new().expect("a render device");
    let mut notch = ShelfNotch::new(false, LogicalSize { width: 1365.0, height: 32.0 });
    let mut now = Instant::now();
    notch.open(&holding(9), (Catalog::english(), &device.text_core().measure_context()), now);
    while let Some(wait) = notch.wait(now, false) {
        now += wait;
        notch.step(now);
        let reach = notch.reach(DpiScale::from_dots_per_inch(144), &FRAME);
        let foot = reach.iter().map(|part| part.bottom).fold(0.0, f32::max);
        assert!(foot <= ShelfNotch::window_height(), "{foot}");
    }
    let reach = notch.reach(DpiScale::from_dots_per_inch(144), &FRAME);
    let within = |x: f32, y: f32| reach.iter().any(|part| part.contains(LogicalPoint { x, y }));
    assert!(within(1365.0 / 2.0, 200.0) && !within(200.0, 100.0) && !within(1365.0 / 2.0, 217.0));
}

#[test]
fn only_files_that_answer_have_their_icons_asked_for() {
    let mut content = holding(3);
    content.slots[1].icon = None;
    let (mut notch, now) = opened(&content, 1024.0, MotionScale::Off);
    let scale = DpiScale::from_dots_per_inch(144);
    let asked = notch.icon_requests(scale);
    assert_eq!((asked.len(), asked[0].pixels), (2, 72));
    assert!(notch.draws_any(&[asked[1].key], scale) && !notch.draws_any(&[7], scale));
    notch.fold(now);
    assert!(notch.icon_requests(scale).is_empty(), "none while it is closed");
}

#[test]
fn a_file_asks_for_its_icon_and_its_thumbnail_and_a_changed_file_for_another() {
    let requests = |written, bytes| {
        let mut content = holding(1);
        content.slots[0].thumbnail = Some(IconOf::Thumbnail { path: "C:\\a.png".to_owned(), written, bytes });
        let (notch, _) = opened(&content, 1920.0, MotionScale::Off);
        notch.icon_requests(DpiScale::from_dots_per_inch(144))
    };
    let first = requests(1, 2);
    assert_eq!(first.iter().map(|request| request.pixels).collect::<Vec<_>>(), [72, 72], "at the pixels it is drawn at");
    assert_ne!(first[0].key, first[1].key);
    assert_eq!(requests(1, 2)[1].key, first[1].key);
    assert_ne!(requests(3, 2)[1].key, first[1].key, "written again");
    assert_ne!(requests(1, 4)[1].key, first[1].key, "another size");
}
