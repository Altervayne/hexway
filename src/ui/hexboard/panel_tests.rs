//! What the panel does with keys, with the pointer and with what it is given.

// -- Std Imports --
use std::sync::Arc;

// -- Crate Imports --
use super::board_harness::{CLOCK, COLOUR, FILES, IMAGE, LINK, MISSING, RICH, SIGNATURE, TEXT, item, sample_items, sample_list, sample_panel};
use super::{BoardAct, BoardClock, BoardPanel, BoardPhase, BoardPreview, board_preview_key};
use crate::config::{BarStyle, PanelFilter};
use crate::hexboard::{Kind, Listed};
use crate::locale::Catalog;
use crate::render::{LogicalPoint, LogicalSize};
use crate::ui::copy::BOARD_FILE_GONE;
use crate::ui::start::{StartKey, StartKeyEvent, StartModifiers};
use crate::ui::status::{PanelAction, PanelOutcome, PanelPointer};

pub(super) const BARE: StartModifiers = StartModifiers { shift: false, control: false, alt: false };
pub(super) const SHIFT: StartModifiers = StartModifiers { shift: true, ..BARE };
pub(super) const CONTROL: StartModifiers = StartModifiers { control: true, ..BARE };

pub(super) fn panel() -> BoardPanel {
    let mut panel = sample_panel(BarStyle::Premium, Catalog::english());
    fit(&mut panel);
    panel
}

/// Every letter eight DIPs wide.
pub(super) fn fit(panel: &mut BoardPanel) {
    panel.fit_within(LogicalSize { width: 2000.0, height: 2000.0 });
    panel.fit_text(&|text, _| text.chars().count() as f32 * 8.0);
}

pub(super) fn press(panel: &mut BoardPanel, key: StartKey, modifiers: StartModifiers) -> PanelOutcome {
    panel.on_board_key(StartKeyEvent::Pressed { key, modifiers, repeat: false })
}

pub(super) fn enter(panel: &mut BoardPanel, modifiers: StartModifiers) -> Option<PanelAction> {
    assert_eq!(press(panel, StartKey::Enter, modifiers).action, None, "nothing goes with Enter still held");
    panel.on_board_key(StartKeyEvent::Released(StartKey::Enter)).action
}

pub(super) fn typed(panel: &mut BoardPanel, text: &str) {
    for letter in text.chars() {
        panel.on_board_key(StartKeyEvent::Character(letter));
    }
}

pub(super) fn pasted(id: u64, plain: bool) -> Option<PanelAction> {
    Some(PanelAction::PasteHistoryItem { id, plain })
}

/// The middle of the row of `id`, in the window.
pub(super) fn row(panel: &BoardPanel, id: u64) -> LogicalPoint {
    let line = panel.lines.iter().position(|line| *line == super::lines::Line::Item(id)).expect("listed");
    let place = panel.layout().line_rects(&panel.lines, panel.scroll).nth(line).expect("placed");
    LogicalPoint { x: panel.origin().x + 100.0, y: panel.origin().y + (place.top + place.bottom) / 2.0 }
}

// ########
// # Keys #
// ########

#[test]
fn enter_pastes_the_newest_item_as_it_comes_up_and_shift_its_text_alone() {
    let mut panel = panel();
    assert_eq!(panel.selected, Some(TEXT), "the newest, not the pinned one over it");
    assert_eq!(enter(&mut panel, BARE), pasted(TEXT, false));
    assert_eq!(enter(&mut panel, SHIFT), pasted(TEXT, true));
    let done = {
        press(&mut panel, StartKey::Enter, BARE);
        panel.on_board_key(StartKeyEvent::Released(StartKey::Enter))
    };
    assert!(!done.dismiss, "the application closes it once the paste has the focus to give");
}

#[test]
fn an_enter_that_went_down_elsewhere_or_repeats_pastes_nothing() {
    let mut panel = panel();
    assert_eq!(panel.on_board_key(StartKeyEvent::Released(StartKey::Enter)).action, None, "Start's own Enter");
    panel.on_board_key(StartKeyEvent::Pressed { key: StartKey::Enter, modifiers: BARE, repeat: true });
    assert_eq!(panel.on_board_key(StartKeyEvent::Released(StartKey::Enter)).action, None);
    assert_eq!(enter(&mut panel, CONTROL), None);
}

#[test]
fn an_enter_before_the_list_came_picks_as_it_comes() {
    let mut panel = BoardPanel::new(BoardPhase::Waiting, PanelFilter::All, CLOCK, Catalog::english(), BarStyle::Premium);
    typed(&mut panel, "ridge");
    assert_eq!(enter(&mut panel, BARE), None);
    assert_eq!(panel.set_listed(Arc::new(sample_list())).action, pasted(FILES, false));
    assert_eq!(panel.set_listed(Arc::new(sample_list())).action, None, "once");
}

#[test]
fn letters_search_and_escape_clears_before_it_closes() {
    let mut panel = panel();
    typed(&mut panel, "FIELDNOTES");
    assert_eq!((panel.selected, panel.lines.len()), (Some(LINK), 1), "no group is named over what was found");
    let cleared = press(&mut panel, StartKey::Escape, BARE);
    assert!(!cleared.dismiss && panel.query.is_empty() && panel.selected == Some(TEXT));
    let held = panel.on_board_key(StartKeyEvent::Pressed { key: StartKey::Escape, modifiers: BARE, repeat: true });
    assert!(!held.dismiss, "held, it stops at the cleared search");
    assert!(press(&mut panel, StartKey::Escape, BARE).dismiss);
}

#[test]
fn the_arrows_pages_and_ends_move_over_the_items_alone() {
    let mut panel = panel();
    let mut to = |key| {
        press(&mut panel, key, BARE);
        panel.selected
    };
    assert_eq!(to(StartKey::Up), Some(SIGNATURE));
    assert_eq!(to(StartKey::Up), Some(SIGNATURE), "stops at the end");
    assert_eq!(to(StartKey::PageDown), Some(MISSING));
    assert_eq!(to(StartKey::Home), Some(SIGNATURE));
    assert_eq!(to(StartKey::End), Some(MISSING));
    assert_eq!(to(StartKey::PageUp), Some(SIGNATURE));
    typed(&mut panel, "r");
    let chosen = panel.selected;
    press(&mut panel, StartKey::Home, BARE);
    assert_eq!(panel.selected, chosen, "Home moves the caret in what is typed");
}

#[test]
fn tab_goes_through_the_filters_and_the_search_stays() {
    let mut panel = panel();
    typed(&mut panel, "o");
    press(&mut panel, StartKey::Tab, BARE);
    assert_eq!((panel.filter(), panel.query.text()), (PanelFilter::Text, "o"));
    press(&mut panel, StartKey::Tab, SHIFT);
    press(&mut panel, StartKey::Tab, SHIFT);
    assert_eq!((panel.filter(), panel.selected), (PanelFilter::Pinned, Some(SIGNATURE)));
}

#[test]
fn an_image_or_files_have_no_text_alone_and_files_that_are_gone_are_said_to_be() {
    let mut panel = panel();
    for id in [IMAGE, FILES] {
        panel.select(Some(id));
        assert_eq!(enter(&mut panel, SHIFT), None);
        assert_eq!(enter(&mut panel, BARE), pasted(id, false));
    }
    for id in [LINK, COLOUR, RICH] {
        panel.select(Some(id));
        assert_eq!(enter(&mut panel, SHIFT), pasted(id, true));
    }
    panel.select(Some(MISSING));
    assert_eq!(enter(&mut panel, BARE), None);
    assert_eq!(panel.said.as_ref().map(|(words, _)| words.as_str()), Some(Catalog::english().text(BOARD_FILE_GONE)));
    assert!((0..3).all(|_| !panel.tick(CLOCK)) && panel.tick(CLOCK) && panel.said.is_none(), "for a moment");
}

// ###############
// # The welcome #
// ###############

#[test]
fn the_welcome_starts_nothing_by_itself() {
    let mut panel = BoardPanel::new(BoardPhase::Waiting, PanelFilter::All, CLOCK, Catalog::english(), BarStyle::Premium);
    panel.show_welcome();
    fit(&mut panel);
    typed(&mut panel, "yes ");
    assert!(panel.query.is_empty());
    assert_eq!(panel.on_board_key(StartKeyEvent::Released(StartKey::Enter)).action, None, "Start's own Enter agrees to nothing");
    assert_eq!(enter(&mut panel, SHIFT), None);
    assert_eq!(enter(&mut panel, BARE), Some(PanelAction::StartKeeping { win_v: None }));
    let left = press(&mut panel, StartKey::Escape, BARE);
    assert!(left.dismiss && left.action.is_none());
    let [not_now, start] = panel.welcome_buttons();
    let mut click = |place: crate::render::LogicalRect| {
        let origin = panel.origin();
        let at = LogicalPoint { x: origin.x + place.left + 4.0, y: origin.y + place.top + 4.0 };
        panel.on_pointer(PanelPointer::Pressed(at));
        panel.on_pointer(PanelPointer::Released(at))
    };
    assert_eq!(click(not_now).action, Some(PanelAction::Board(BoardAct::NotNow)));
    assert_eq!(click(start).action, Some(PanelAction::StartKeeping { win_v: None }));
}

// ###############
// # The pointer #
// ###############

#[test]
fn moving_onto_a_row_chooses_it_and_a_click_pastes_it() {
    let mut panel = panel();
    let (link, colour) = (row(&panel, LINK), row(&panel, COLOUR));
    panel.on_pointer(PanelPointer::Moved(link));
    assert_eq!(panel.selected, Some(TEXT), "a pointer that was already there chooses nothing");
    panel.on_pointer(PanelPointer::Moved(colour));
    assert_eq!(panel.selected, Some(COLOUR));
    panel.on_pointer(PanelPointer::Pressed(colour));
    assert_eq!(panel.on_pointer(PanelPointer::Released(link)).action, None, "it slid off");
    panel.on_pointer(PanelPointer::Pressed(link));
    assert_eq!(panel.on_pointer(PanelPointer::Released(link)).action, pasted(LINK, false));
}

#[test]
fn the_wheel_scrolls_and_the_selection_stays() {
    let mut panel = panel();
    let many = (1..=60).map(|id| item(id, id, Kind::Text, "a line", "notes.exe")).collect();
    panel.set_listed(Arc::new(Listed::following(&Listed::default(), many)));
    let (chosen, at) = (panel.selected, row(&panel, 3));
    assert!(panel.on_pointer(PanelPointer::Wheel { position: at, delta: -240 }).redraw);
    assert_eq!((panel.scroll, panel.selected), (160.0, chosen));
    panel.on_pointer(PanelPointer::Wheel { position: at, delta: 2400 });
    assert_eq!(panel.scroll, 0.0);
}

#[test]
fn the_text_cursor_shows_over_the_field_alone() {
    let panel = panel();
    let origin = panel.origin();
    let at = |x: f32, y: f32| panel.takes_text_at(LogicalPoint { x: origin.x + x, y: origin.y + y });
    assert!(at(200.0, 24.0) && !at(200.0, 60.0) && !at(690.0, 24.0));
}

// ####################
// # What it is given #
// ####################

#[test]
fn a_new_copy_takes_the_selection_only_from_one_nobody_moved() {
    let newer = || {
        let mut items = sample_items();
        items.insert(0, item(40, 0, Kind::Text, "just copied", "notes.exe"));
        Arc::new(Listed::following(&Listed::default(), items))
    };
    let mut still = panel();
    still.set_listed(newer());
    assert_eq!(still.selected, Some(40));
    let mut moved = panel();
    press(&mut moved, StartKey::Down, BARE);
    moved.set_listed(newer());
    assert_eq!(moved.selected, Some(LINK));
    moved.set_listed(Arc::new(Listed::following(&Listed::default(), sample_items().into_iter().filter(|item| item.id != LINK).collect())));
    assert_eq!(moved.selected, Some(TEXT), "the one chosen is gone");
}

#[test]
fn it_asks_for_the_images_in_view_and_the_one_preview_it_lacks() {
    let mut panel = panel();
    let wants = panel.wants(|_| false);
    assert_eq!((wants.thumbs, wants.preview), (vec![IMAGE], Some(TEXT)));
    panel.set_preview(TEXT, BoardPreview::Text { start: "Meeting".to_owned(), lines: 1 });
    assert_eq!(panel.wants(|_| false).preview, None);
    panel.select(Some(IMAGE));
    panel.set_preview(TEXT, BoardPreview::Nothing);
    assert_eq!(panel.wants(|_| false).preview, Some(IMAGE), "an answer for another item is no preview of this one");
    panel.set_preview(IMAGE, BoardPreview::Image);
    assert_eq!(panel.wants(|key| key == board_preview_key(IMAGE)).preview, None);
    assert_eq!(panel.wants(|_| false).preview, Some(IMAGE), "the device lost it");
    panel.set_hidden(true, true);
    let hidden = panel.wants(|_| false);
    assert_eq!((hidden.thumbs, hidden.preview), (Vec::new(), None));
}

#[test]
fn a_long_text_ends_in_dots_and_keeps_the_room_at_its_lines_start() {
    let mut panel = panel();
    panel.set_preview(TEXT, BoardPreview::Text { start: "a\n    b\n\n\tc".to_owned(), lines: 4 });
    fit(&mut panel);
    assert_eq!(panel.fitted.preview.as_deref().expect("fitted"), ["a", "\u{a0}\u{a0}\u{a0}\u{a0}b", "", &format!("{}c", "\u{a0}".repeat(8))]);
    panel.select(Some(RICH));
    panel.set_preview(RICH, BoardPreview::Text { start: "Trays\t40\nCompost\t2".to_owned(), lines: 2 });
    fit(&mut panel);
    let columns = [("Trays", 7, "40"), ("Compost", 5, "2")].map(|(first, room, second)| format!("{first}{}{second}", "\u{a0}".repeat(room)));
    assert_eq!(panel.fitted.preview.as_deref().expect("fitted"), columns);
    panel.select(Some(TEXT));
    panel.set_preview(TEXT, BoardPreview::Text { start: "word\n".repeat(15), lines: 900 });
    fit(&mut panel);
    let lines = panel.fitted.preview.clone().expect("fitted");
    assert!(lines.len() <= super::pane::TEXT_LINES && lines.last().is_some_and(|last| last == "word..."), "{lines:?}");
}

#[test]
fn an_age_is_drawn_again_as_the_minute_turns() {
    let mut panel = panel();
    assert!(!panel.tick(CLOCK));
    assert!(panel.tick(BoardClock { now: CLOCK.now + 60_000, ..CLOCK }));
}
