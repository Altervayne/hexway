//! What the panel asks to be done with items and with the history: by key, by
//! its buttons and by its menus, each clear behind its ask.

// -- Std Imports --
use std::sync::Arc;
use std::time::Duration;

// -- Crate Imports --
use super::acts::{BoardAct, BoardPause};
use super::board_harness::{CLOCK, COLOUR, FILE, FILES, IMAGE, LINK, MISSING, SIGNATURE, TEXT, sample_items};
use super::head_lines::HeadLine;
use super::item_menu::Entry;
use super::panel_tests::{BARE, CONTROL, enter, fit, panel, pasted, press, row, typed};
use super::pointer::Target;
use super::{BoardNotes, BoardPanel, BoardPaused};
use crate::hexboard::{Item, Listed};
use crate::render::{LogicalPoint, LogicalRect};
use crate::ui::start::{StartKey, StartKeyEvent, StartModifiers};
use crate::ui::status::{PanelAction, PanelOutcome, PanelPointer};

pub(super) fn asked(act: BoardAct) -> Option<PanelAction> {
    Some(PanelAction::Board(act))
}

pub(super) fn hold(panel: &mut BoardPanel, key: StartKey, modifiers: StartModifiers) -> PanelOutcome {
    panel.on_board_key(StartKeyEvent::Pressed { key, modifiers, repeat: true })
}

fn click_at(panel: &mut BoardPanel, point: LogicalPoint) -> PanelOutcome {
    panel.on_pointer(PanelPointer::Pressed(point));
    panel.on_pointer(PanelPointer::Released(point))
}

pub(super) fn middle(panel: &BoardPanel, place: LogicalRect) -> LogicalPoint {
    let origin = panel.origin();
    LogicalPoint { x: origin.x + (place.left + place.right) / 2.0, y: origin.y + (place.top + place.bottom) / 2.0 }
}

pub(super) fn click(panel: &mut BoardPanel, place: LogicalRect) -> PanelOutcome {
    let point = middle(panel, place);
    click_at(panel, point)
}

/// Let the open ask arm.
pub(super) fn arm(panel: &mut BoardPanel) {
    fit(panel);
    let ask = panel.acts.ask.as_mut().expect("asks");
    ask.arming = ask.arming.aged(Duration::from_secs(5));
}

/// Click the line `entry` of the open menu.
pub(super) fn choose(panel: &mut BoardPanel, entry: Entry) -> PanelOutcome {
    let menu = panel.acts.menu.expect("open");
    let lines = panel.menu_lines(menu.of);
    let index = lines.iter().position(|line| line.entry == entry).expect("offered");
    let place = panel.menu_layout(&menu, &lines).1[index];
    click(panel, place)
}

fn entries(panel: &BoardPanel) -> Vec<(Entry, bool)> {
    let menu = panel.acts.menu.expect("open");
    panel.menu_lines(menu.of).into_iter().map(|line| (line.entry, line.enabled)).collect()
}

// ########
// # Keys #
// ########

#[test]
fn ctrl_c_copies_the_item_until_some_of_the_search_is_selected() {
    let mut panel = panel();
    assert_eq!(press(&mut panel, StartKey::Copy, CONTROL).action, asked(BoardAct::Copy(TEXT)));
    assert_eq!(hold(&mut panel, StartKey::Copy, CONTROL).action, None);
    typed(&mut panel, "fieldnotes");
    press(&mut panel, StartKey::SelectAll, CONTROL);
    assert_eq!(press(&mut panel, StartKey::Copy, CONTROL).action, asked(BoardAct::CopyField));
    assert_eq!(panel.take_copied().as_deref(), Some("fieldnotes"));
    assert_eq!(press(&mut panel, StartKey::Cut, CONTROL).action, asked(BoardAct::CopyField));
    assert_eq!((panel.take_copied().as_deref(), panel.query.text(), panel.selected), (Some("fieldnotes"), "", Some(TEXT)));
    assert_eq!(press(&mut panel, StartKey::Paste, CONTROL).action, asked(BoardAct::PasteField));
    panel.paste_text("field\r\nnotes");
    assert_eq!(panel.query.text(), "field notes");
}

#[test]
fn delete_takes_the_item_off_the_list_and_the_one_in_its_place_is_chosen() {
    let mut panel = panel();
    assert_eq!(press(&mut panel, StartKey::Delete, BARE).action, asked(BoardAct::Delete { id: TEXT, copies: 1 }));
    assert_eq!(panel.selected, Some(LINK));
    assert_eq!(hold(&mut panel, StartKey::Delete, BARE).action, None, "held down it deletes one");
    panel.set_undo(Some(1.0));
    assert_eq!(press(&mut panel, StartKey::Undo, CONTROL).action, asked(BoardAct::Undo));
    panel.put_back(TEXT);
    assert_eq!((panel.selected, panel.acts.undo), (Some(TEXT), None));
    assert_eq!(press(&mut panel, StartKey::Undo, CONTROL).action, None, "the search's own undo again");
}

#[test]
fn delete_edits_the_search_while_the_caret_stands_in_it() {
    let mut panel = panel();
    typed(&mut panel, "o");
    press(&mut panel, StartKey::Home, CONTROL);
    press(&mut panel, StartKey::Left, BARE);
    assert_eq!(press(&mut panel, StartKey::Delete, BARE).action, None);
    assert!(panel.query.is_empty() && panel.acts.out.is_empty());
}

#[test]
fn a_deleted_item_stays_off_until_the_list_drops_it_or_it_is_copied_again() {
    let mut panel = panel();
    press(&mut panel, StartKey::Delete, BARE);
    let listed = |items: Vec<Item>| Arc::new(Listed::following(&Listed::default(), items));
    panel.set_listed(listed(sample_items()));
    assert!(!panel.lines.contains(&super::lines::Line::Item(TEXT)), "the store lists it still");
    let mut again = sample_items();
    again.iter_mut().filter(|item| item.id == TEXT).for_each(|item| item.copies += 1);
    panel.set_listed(listed(again));
    assert!(panel.lines.contains(&super::lines::Line::Item(TEXT)) && panel.acts.out.is_empty());
}

#[test]
fn a_pin_is_asked_for_or_taken_away_and_a_refusal_says_why_for_a_while() {
    let mut panel = panel();
    assert_eq!(panel.pin_chosen().action, asked(BoardAct::Pin { id: TEXT, on: true }));
    let before = panel.layout().body().top;
    panel.refuse_pin();
    assert_eq!((panel.head_lines(), panel.layout().body().top - before), (vec![HeadLine::PinFull], 29.0));
    while !panel.head_lines().is_empty() {
        panel.tick(CLOCK);
    }
    panel.select(Some(SIGNATURE));
    assert_eq!(panel.pin_chosen().action, asked(BoardAct::Pin { id: SIGNATURE, on: false }));
}

// ############
// # The menu #
// ############

#[test]
fn a_right_click_opens_the_menu_of_the_item_under_it_with_what_that_can_do() {
    let mut panel = panel();
    let at = row(&panel, LINK);
    panel.on_pointer(PanelPointer::Menu(at));
    assert_eq!(panel.selected, Some(LINK));
    let every = |list: &[Entry]| list.iter().map(|entry| (*entry, true)).collect::<Vec<_>>();
    use Entry::{Copy, Delete, NeverKeep, Open, Paste, Pin, Plain};
    assert_eq!(entries(&panel), every(&[Paste, Plain, Copy, Pin, Delete, Open, NeverKeep]));
    assert_eq!(choose(&mut panel, Open).action, asked(BoardAct::Open { id: LINK, folder: false }));
    assert!(panel.acts.menu.is_none());

    let at = row(&panel, IMAGE);
    panel.on_pointer(PanelPointer::Menu(at));
    assert_eq!(entries(&panel)[1], (Plain, false), "text only");
    assert_eq!(choose(&mut panel, Plain).action, None);
    let menu = panel.acts.menu.expect("open");
    let line = middle(&panel, panel.menu_layout(&menu, &panel.menu_lines(menu.of)).1[2]);
    panel.on_pointer(PanelPointer::Menu(line));
    assert_eq!(panel.selected, Some(IMAGE), "a right click on the menu reaches nothing under it");
    let head = panel.origin();
    panel.on_pointer(PanelPointer::Menu(LogicalPoint { x: head.x + 20.0, y: head.y + 20.0 }));
    assert_eq!(panel.acts.menu, None, "beside every item it closes");
}

#[test]
fn nothing_under_an_open_menu_is_reached_and_the_keys_stay_in_it() {
    let mut panel = panel();
    press(&mut panel, StartKey::ContextMenu, BARE);
    assert_eq!(panel.selected, Some(TEXT));
    let under = row(&panel, MISSING);
    panel.on_pointer(PanelPointer::Moved(row(&panel, COLOUR)));
    panel.on_pointer(PanelPointer::Moved(under));
    assert_eq!(panel.selected, Some(TEXT), "the pointer moves no selection");
    typed(&mut panel, "x");
    assert!(panel.query.is_empty());
    assert_eq!(enter(&mut panel, BARE), pasted(TEXT, false), "the first line is lit");
    press(&mut panel, StartKey::ContextMenu, BARE);
    press(&mut panel, StartKey::Up, BARE);
    press(&mut panel, StartKey::Up, BARE);
    assert_eq!(enter(&mut panel, BARE), asked(BoardAct::Delete { id: TEXT, copies: 1 }));
    press(&mut panel, StartKey::ContextMenu, BARE);
    let closed = press(&mut panel, StartKey::Escape, BARE);
    assert!(!closed.dismiss && panel.acts.menu.is_none(), "Esc closes the menu alone");
    press(&mut panel, StartKey::ContextMenu, BARE);
    assert_eq!(click_at(&mut panel, under).action, None, "a click beside it only closes it");
    assert!(panel.acts.menu.is_none());
}

#[test]
fn a_file_is_shown_in_its_folder_and_one_that_is_gone_neither_opens_nor_shows() {
    let mut panel = panel();
    panel.select(Some(FILE));
    let folder = panel.layout().cells()[0];
    assert_eq!(click(&mut panel, folder).action, asked(BoardAct::Open { id: FILE, folder: true }));
    panel.select(Some(MISSING));
    press(&mut panel, StartKey::ContextMenu, BARE);
    let gone = entries(&panel);
    assert!(gone.contains(&(Entry::Open, false)) && gone.contains(&(Entry::Folder, false)));
    press(&mut panel, StartKey::Escape, BARE);
    panel.select(Some(FILES));
    press(&mut panel, StartKey::ContextMenu, BARE);
    let several = entries(&panel);
    assert!(several.contains(&(Entry::Folder, true)) && several.iter().all(|(entry, _)| *entry != Entry::Open));
}

#[test]
fn the_buttons_under_the_preview_do_what_the_keys_do() {
    let mut panel = panel();
    let cells = panel.layout().cells();
    assert_eq!(click(&mut panel, cells[0]).action, pasted(TEXT, true));
    assert_eq!(click(&mut panel, cells[1]).action, asked(BoardAct::Copy(TEXT)));
    assert_eq!(click(&mut panel, cells[2]).action, asked(BoardAct::Pin { id: TEXT, on: true }));
    assert_eq!(click(&mut panel, cells[3]).action, asked(BoardAct::Delete { id: TEXT, copies: 1 }));
    panel.set_undo(Some(0.8));
    let (_, undo) = panel.undo_boxes().expect("offered");
    let over = middle(&panel, undo);
    panel.on_pointer(PanelPointer::Moved(LogicalPoint { x: 0.0, y: 0.0 }));
    panel.on_pointer(PanelPointer::Moved(over));
    assert!(panel.rests_on_undo());
    assert_eq!(click(&mut panel, undo).action, asked(BoardAct::Undo));
}

// ############
// # The head #
// ############

#[test]
fn the_head_pauses_hides_and_resumes_and_pauses_nothing_while_off() {
    let mut panel = panel();
    let [pause, eye, _] = panel.layout().head_icons();
    click(&mut panel, pause);
    assert_eq!(choose(&mut panel, Entry::PauseFor(BoardPause::Hour)).action, asked(BoardAct::Pause(BoardPause::Hour)));
    assert_eq!(click(&mut panel, eye).action, asked(BoardAct::ToggleHidden));
    panel.set_notes(BoardNotes { paused: Some(BoardPaused::Until(CLOCK.now + 3_600_000)), ..BoardNotes::default() });
    fit(&mut panel);
    assert_eq!(panel.line_words(HeadLine::Paused), "Paused until 16:30", "in local time");
    assert_eq!(click(&mut panel, pause).action, asked(BoardAct::Resume));
    let resume = panel.line_boxes()[0].buttons[0];
    assert_eq!(resume.0, Target::Resume);
    assert_eq!(click(&mut panel, resume.1).action, asked(BoardAct::Resume));
    panel.set_notes(BoardNotes { off: true, ..BoardNotes::default() });
    assert!(click(&mut panel, pause).action.is_none() && panel.acts.menu.is_none());
}

#[test]
fn an_unfinished_setup_is_said_first_and_gives_way_to_nothing() {
    let mut panel = panel();
    let notes = BoardNotes { off: true, setup_unfinished: true, withheld: true, ..BoardNotes::default() };
    panel.set_notes(BoardNotes { unsaved: true, key_lost: true, held: 34, ..notes });
    assert_eq!(panel.head_lines()[0], HeadLine::SetupUnfinished);
    assert_eq!(panel.line_words(HeadLine::SetupUnfinished), "Setup did not finish, so copies are not kept. Run Setup again.");
}

#[test]
fn at_most_three_lines_show_and_a_word_about_the_last_copy_gives_way() {
    let mut panel = panel();
    let paused = Some(BoardPaused::UntilResumed);
    panel.set_notes(BoardNotes { list_left: true, ..BoardNotes::default() });
    let words: Vec<String> = panel.head_lines().into_iter().map(|line| panel.line_words(line)).collect();
    assert_eq!(words, ["Items erased, but not the old list yet."], "no item's file is in use");
    panel.set_notes(BoardNotes { paused, withheld: true, unsaved: true, held: 34, ..BoardNotes::default() });
    fit(&mut panel);
    assert_eq!(panel.head_lines(), [HeadLine::Paused, HeadLine::Unsaved, HeadLine::Held]);
    let held = panel.line_boxes().pop().expect("shown").buttons;
    let words: Vec<String> = held.iter().map(|(target, _)| panel.line_button_words(*target)).collect();
    assert_eq!(words, ["Keep them", "Remove 34"], "from the right");
    assert_eq!(click(&mut panel, held[1].1).action, asked(BoardAct::AnswerHeld { remove: true }));
    assert_eq!(click(&mut panel, held[0].1).action, asked(BoardAct::AnswerHeld { remove: false }));
}
