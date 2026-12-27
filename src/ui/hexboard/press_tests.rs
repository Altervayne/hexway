//! What a press acts on: the item shown as it went down, whatever the list
//! became before it came up, a welcome only once its button has armed, and
//! the line over a history that was turned off.

// -- Std Imports --
use std::sync::Arc;
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::acts::{BoardAct, can_open};
use super::{BoardNotes, BoardPanel};
use super::acts_tests::{arm, asked, middle};
use super::board_harness::{COLOUR, FILE, FILES, IMAGE, LINK, TEXT, item, sample_items};
use super::confirms::AskWhat;
use super::panel_tests::{BARE, enter, fit, panel, pasted, press, row};
use crate::hexboard::{Item, Kind, Listed};
use crate::render::{LogicalPoint, LogicalRect};
use crate::ui::start::{StartKey, StartKeyEvent};
use crate::ui::status::{PanelAction, PanelOutcome, PanelPointer};

const NEW: u64 = 40;

fn list(panel: &mut BoardPanel, items: Vec<Item>) {
    panel.set_listed(Arc::new(Listed::following(&Listed::default(), items)));
}

/// Press `place`, let `meanwhile` happen, and release.
fn press_across(panel: &mut BoardPanel, place: LogicalRect, meanwhile: impl FnOnce(&mut BoardPanel)) -> PanelOutcome {
    let point = middle(panel, place);
    panel.on_pointer(PanelPointer::Pressed(point));
    meanwhile(panel);
    panel.on_pointer(PanelPointer::Released(point))
}

fn copied_meanwhile(panel: &mut BoardPanel) {
    let mut items = sample_items();
    items.insert(0, item(NEW, 0, Kind::Text, "just copied", "notes.exe"));
    list(panel, items);
    assert_eq!(panel.selected, Some(NEW), "the newest is chosen while nobody moved");
}

#[test]
fn the_buttons_act_on_the_item_shown_at_the_press() {
    let layout = panel().layout();
    let cells = layout.cells();
    for (place, wanted) in [
        (layout.paste(), pasted(TEXT, false)),
        (cells[0], pasted(TEXT, true)),
        (cells[1], asked(BoardAct::Copy(TEXT))),
        (cells[2], asked(BoardAct::Pin { id: TEXT, on: true })),
        (cells[3], asked(BoardAct::Delete { id: TEXT, copies: 1 })),
    ] {
        let mut panel = panel();
        assert_eq!(press_across(&mut panel, place, copied_meanwhile).action, wanted);
        let mut panel = self::panel();
        let gone = |panel: &mut BoardPanel| list(panel, sample_items().into_iter().filter(|item| item.id != TEXT).collect());
        assert_eq!(press_across(&mut panel, place, gone).action, None, "gone by then, nothing else goes in its place");
    }
}

#[test]
fn deleting_another_item_leaves_the_one_chosen() {
    let mut panel = panel();
    press(&mut panel, StartKey::Down, BARE);
    assert_eq!(panel.selected, Some(LINK));
    panel.delete_item(Some(COLOUR));
    assert_eq!(panel.selected, Some(LINK));
    assert_eq!(panel.delete_item(Some(COLOUR)).action, None, "once");
}

#[test]
fn enter_and_the_ask_keep_to_what_they_were_pressed_on() {
    let mut panel = panel();
    press(&mut panel, StartKey::Enter, BARE);
    copied_meanwhile(&mut panel);
    assert_eq!(panel.on_board_key(StartKeyEvent::Released(StartKey::Enter)).action, pasted(TEXT, false));
    panel.ask(AskWhat::NeverKeep { program: "chat.exe".to_owned(), app: "Chat".to_owned() }, None);
    arm(&mut panel);
    list(&mut panel, sample_items());
    enter(&mut panel, BARE);
    assert_eq!(panel.take_left_out(), Some(("chat.exe".to_owned(), "Chat".to_owned())));
}

#[test]
fn on_its_way_to_the_buttons_the_pointer_chooses_no_row_it_crosses() {
    let mut panel = panel();
    let from = row(&panel, LINK);
    panel.on_pointer(PanelPointer::Moved(LogicalPoint { x: from.x - 9.0, ..from }));
    panel.on_pointer(PanelPointer::Moved(from));
    for target in [panel.layout().paste(), panel.layout().cells()[3]] {
        let to = middle(&panel, target);
        for step in 1..=20 {
            let share = step as f32 / 20.0;
            let at = LogicalPoint { x: from.x + (to.x - from.x) * share, y: from.y + (to.y - from.y) * share };
            panel.on_pointer(PanelPointer::Moved(at));
            assert_eq!(panel.selected, Some(LINK), "{at:?}");
        }
        panel.on_pointer(PanelPointer::Moved(from));
    }
    let under = row(&panel, IMAGE);
    panel.on_pointer(PanelPointer::Moved(LogicalPoint { x: under.x + 2.0, ..under }));
    assert_eq!(panel.selected, Some(IMAGE), "straight down it chooses");
    panel.on_pointer(PanelPointer::Moved(from));
    let aside = row(&panel, COLOUR);
    panel.on_pointer(PanelPointer::Moved(LogicalPoint { x: aside.x + 60.0, ..aside }));
    assert_eq!(panel.selected, Some(LINK));
    panel.on_pointer(PanelPointer::Moved(LogicalPoint { x: aside.x + 59.0, ..aside }));
    assert_eq!(panel.selected, Some(COLOUR), "turned back, it chooses the row it is on");
}

#[test]
fn the_row_the_pointer_rests_on_is_chosen_after_all() {
    let crossing = || {
        let mut panel = panel();
        let (from, over) = (row(&panel, LINK), row(&panel, COLOUR));
        panel.on_pointer(PanelPointer::Moved(LogicalPoint { x: from.x - 9.0, ..from }));
        panel.on_pointer(PanelPointer::Moved(from));
        panel.on_pointer(PanelPointer::Moved(LogicalPoint { x: over.x + 60.0, ..over }));
        assert!(panel.is_passing() && panel.selected == Some(LINK));
        (panel, Instant::now())
    };
    let (mut panel, now) = crossing();
    assert!(!panel.settle_pointer(now) && panel.is_passing(), "still on its way");
    let rested = now + Duration::from_millis(150);
    assert!(panel.settle_pointer(rested) && !panel.is_passing());
    assert_eq!(press(&mut panel, StartKey::Delete, BARE).action, asked(BoardAct::Delete { id: COLOUR, copies: 1 }), "the row under it goes");

    let (mut panel, _) = crossing();
    press(&mut panel, StartKey::Up, BARE);
    let chosen = panel.selected;
    assert!(!panel.settle_pointer(rested + Duration::from_secs(1)) && panel.selected == chosen, "a key chose since");

    let (mut panel, _) = crossing();
    let paste = middle(&panel, panel.layout().paste());
    panel.on_pointer(PanelPointer::Moved(paste));
    assert!(!panel.is_passing() && panel.selected == Some(LINK), "it got there");
}

#[test]
fn only_links_and_one_file_that_runs_nothing_open() {
    let opens = |id: u64| sample_items().iter().find(|item| item.id == id).is_some_and(can_open);
    assert_eq!([LINK, FILE, FILES, TEXT, IMAGE].map(opens), [true, true, false, false, false]);
    let one = |kind, head: &str, name: &str| Item { names: vec![name.to_owned()], ..item(1, 0, kind, head, "a.exe") };
    for name in ["setup.exe", "setup.EXE.", "do.ps1", "tool.msi", "page.url", "App.lnk"] {
        assert!(!can_open(&one(Kind::Files, "", name)), "{name}");
    }
    assert!(!can_open(&one(Kind::Link, "file:///C:/a.exe", "")), "listed by an older rule");
    assert!(can_open(&one(Kind::Link, "mailto:a@b.example", "")));
}

#[test]
fn a_welcome_in_place_of_a_list_wants_a_new_press_once_it_armed() {
    let mut panel = panel();
    panel.set_double_click(Duration::from_millis(500));
    press(&mut panel, StartKey::Enter, BARE);
    panel.show_welcome();
    fit(&mut panel);
    assert_eq!(panel.on_board_key(StartKeyEvent::Released(StartKey::Enter)).action, None, "that Enter was the list's");
    assert!(panel.is_arming());
    assert_eq!(enter(&mut panel, BARE), None, "a second one right after agrees to nothing");
    let [_, start] = panel.welcome_buttons();
    assert_eq!(press_across(&mut panel, start, |_| {}).action, None);
    press(&mut panel, StartKey::Enter, BARE);
    let arming = panel.acts.welcome.as_mut().expect("arms");
    *arming = arming.aged(Duration::from_millis(517));
    assert!(!panel.is_arming());
    // Down well before the button armed.
    panel.armed.as_mut().expect("down").at -= Duration::from_millis(200);
    assert_eq!(panel.on_board_key(StartKeyEvent::Released(StartKey::Enter)).action, None, "that Enter began too early");
    assert_eq!(enter(&mut panel, BARE), Some(PanelAction::StartKeeping { win_v: None }));
    assert_eq!(press_across(&mut panel, start, |_| {}).action, Some(PanelAction::StartKeeping { win_v: None }));
}

#[test]
fn the_keyboard_reaches_not_now_and_enter_answers_what_it_is_on() {
    let mut panel = panel();
    let welcome = |panel: &mut BoardPanel| {
        panel.show_welcome();
        panel.acts.welcome = None;
    };
    welcome(&mut panel);
    press(&mut panel, StartKey::Tab, BARE);
    assert_eq!(enter(&mut panel, BARE), Some(PanelAction::Board(BoardAct::NotNow)));
    press(&mut panel, StartKey::Left, BARE);
    assert_eq!(enter(&mut panel, BARE), Some(PanelAction::StartKeeping { win_v: None }));
}

#[test]
fn a_history_turned_off_says_so_over_its_list_with_the_way_to_the_ask() {
    let mut panel = panel();
    let told = |panel: &BoardPanel| panel.head_lines().into_iter().map(|line| panel.line_words(line)).collect::<Vec<_>>();
    assert!(told(&panel).is_empty());
    panel.set_notes(BoardNotes { off: true, ..BoardNotes::default() });
    fit(&mut panel);
    assert_eq!(told(&panel), ["Copies are not kept."]);
    let (target, place) = panel.line_boxes()[0].buttons[0];
    assert_eq!(panel.line_button_words(target), "Turn on");
    assert_eq!(press_across(&mut panel, place, |_| {}).action, Some(PanelAction::Board(BoardAct::AskToKeep)));
    panel.set_notes(BoardNotes { off: true, setup_unfinished: true, ..BoardNotes::default() });
    assert!(!told(&panel).contains(&"Copies are not kept.".to_owned()), "Setup's line says why");
}
