//! What is asked before the history is cleared or an app is left out: only an
//! input that began once the ask had armed says yes.

// -- Std Imports --
use std::sync::Arc;

// -- Crate Imports --
use super::acts::BoardAct;
use super::acts_tests::{arm, asked, choose, click, hold};
use super::board_harness::{COLOUR, SIGNATURE, sample_items};
use super::item_menu::Entry;
use super::panel_tests::{BARE, CONTROL, enter, fit, panel, press, row};
use crate::hexboard::Listed;
use crate::ui::start::{StartKey, StartKeyEvent, StartModifiers};
use crate::ui::status::PanelPointer;

const CONTROL_SHIFT: StartModifiers = StartModifiers { shift: true, ..CONTROL };

#[test]
fn a_clear_is_done_by_an_enter_pressed_once_its_ask_has_armed() {
    let mut panel = panel();
    assert_eq!(hold(&mut panel, StartKey::Delete, CONTROL_SHIFT).action, None);
    assert!(panel.acts.ask.is_none(), "a key held down asks nothing");
    assert_eq!(press(&mut panel, StartKey::Delete, CONTROL_SHIFT).action, None);
    fit(&mut panel);
    assert_eq!(enter(&mut panel, BARE), None, "it has not armed");
    press(&mut panel, StartKey::Enter, BARE);
    arm(&mut panel);
    assert_eq!(panel.on_board_key(StartKeyEvent::Released(StartKey::Enter)).action, None, "that Enter began too early");
    hold(&mut panel, StartKey::Enter, BARE);
    assert_eq!(panel.on_board_key(StartKeyEvent::Released(StartKey::Enter)).action, None, "nor does one held down count");
    panel.on_board_key(StartKeyEvent::Character(' '));
    assert_eq!(enter(&mut panel, BARE), asked(BoardAct::Clear { pinned: true }), "with the pins ticked");
    press(&mut panel, StartKey::Delete, CONTROL_SHIFT);
    arm(&mut panel);
    assert_eq!(enter(&mut panel, BARE), asked(BoardAct::Clear { pinned: false }), "never ticked by itself");
}

#[test]
fn escape_cancels_an_ask_and_a_click_does_it_only_once_armed() {
    let mut panel = panel();
    let [_, _, more] = panel.layout().head_icons();
    click(&mut panel, more);
    assert_eq!(choose(&mut panel, Entry::Everything).action, None);
    fit(&mut panel);
    let accept = panel.ask_layout().expect("measured").accept;
    assert_eq!(click(&mut panel, accept).action, None);
    let held = hold(&mut panel, StartKey::Escape, BARE);
    assert!(!held.dismiss && panel.acts.ask.is_some());
    let cancelled = press(&mut panel, StartKey::Escape, BARE);
    assert!(!cancelled.dismiss && panel.acts.ask.is_none());
    click(&mut panel, more);
    choose(&mut panel, Entry::Everything);
    arm(&mut panel);
    assert_eq!(panel.pin_chosen().action, None);
    let accept = panel.ask_layout().expect("measured").accept;
    assert_eq!(click(&mut panel, accept).action, asked(BoardAct::ClearEverything));
}

#[test]
fn the_question_follows_its_choice_and_nothing_under_it_moves() {
    let mut panel = panel();
    press(&mut panel, StartKey::Delete, CONTROL_SHIFT);
    fit(&mut panel);
    let asked = |panel: &super::BoardPanel| {
        let layout = panel.ask_layout().expect("measured");
        let title: Vec<String> = layout.title.into_iter().map(|(words, _)| words).collect();
        (title.join(" "), (layout.plate, layout.tick.expect("offered").1, layout.accept))
    };
    let (title, places) = asked(&panel);
    assert_eq!(title, "Clear the history? Pinned items stay.");
    panel.on_board_key(StartKeyEvent::Character(' '));
    assert_eq!(asked(&panel), ("Clear the history, pinned items too?".to_owned(), places));
    panel.on_board_key(StartKeyEvent::Character(' '));
    assert_eq!(asked(&panel).0, title);
    assert!(panel.is_asking());
}

#[test]
fn an_app_is_left_out_by_name_and_its_items_are_counted_pinned_ones_too() {
    let mut panel = panel();
    let mut items = sample_items();
    items.iter_mut().filter(|item| item.id == SIGNATURE).for_each(|item| item.source = Some("PAINTWORKS.EXE".to_owned()));
    panel.set_listed(Arc::new(Listed::following(&Listed::default(), items)));
    let at = row(&panel, COLOUR);
    panel.on_pointer(PanelPointer::Menu(at));
    choose(&mut panel, Entry::NeverKeep);
    arm(&mut panel);
    let layout = panel.ask_layout().expect("measured");
    let (words, tick) = layout.tick.expect("offered");
    assert_eq!(words, "Also remove its 3 items");
    click(&mut panel, tick);
    assert_eq!(click(&mut panel, layout.accept).action, asked(BoardAct::NeverKeep { remove: true }));
    assert_eq!(panel.take_left_out(), Some(("Paintworks.exe".to_owned(), "Paintworks".to_owned())));
}
