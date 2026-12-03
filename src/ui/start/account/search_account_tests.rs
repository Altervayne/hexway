//! The account in the search row: the empty head and the items moved up, the
//! avatar's place and its menu anchor, the field typed over the query row
//! while the query and its results wait, Esc and Enter on that field, and the
//! account's place among the keyboard's stops.

use super::AccountView;
use super::account_tests::with_account;
use crate::config::AccountLayout;
use crate::render::{LogicalPoint, LogicalRect};
use crate::ui::start::start_tests::press;
use crate::ui::start::{Start, StartAction, StartKey, StartKeyEvent, Target};

fn in_search() -> Start {
    let view = AccountView { name: Some("Ada Lovelace".to_owned()), ..AccountView::default() };
    let mut start = with_account(view);
    start.account.layout = AccountLayout::InSearch;
    start
}

fn typed(start: &mut Start, text: &str) {
    start.type_into_name(text);
}

#[test]
fn the_side_head_is_empty_and_the_items_move_up() {
    let start = in_search();
    let head = start.account_head();
    assert_eq!(head.plate, None);
    assert!(head.name.is_none());
    assert_eq!(start.side_layout().top, 16.0);
}

#[test]
fn the_avatar_takes_the_magnifiers_place_and_answers_a_click() {
    let start = in_search();
    let column = start.geometry().column;
    let head = start.account_head();
    assert_eq!(head.avatar.left, column.left + 16.0);
    assert_eq!((head.avatar.width(), head.avatar.height()), (28.0, 28.0));
    assert_eq!((head.avatar.top + head.avatar.bottom) / 2.0, 28.0, "centred in the 56 row");
    assert_eq!(start.side_place(Target::Account), Some(head.hit));
    assert_eq!(head.hit, head.avatar);
}

#[test]
fn the_menu_opens_down_from_the_avatar() {
    let mut start = in_search();
    let column = start.geometry().column;
    start.open_account_menu(false);
    let anchor = start.arrange.menu.as_ref().expect("a menu").anchor;
    assert_eq!(anchor, LogicalPoint { x: column.left + 12.0, y: 60.0 });
}

#[test]
fn the_rename_field_is_the_query_row_and_the_query_waits() {
    let mut start = in_search();
    let column = start.geometry().column;
    start.query.insert("ab");
    start.after_query_edit(true);
    assert!(start.in_results());
    start.begin_account_name(false);
    assert!(start.renaming_in_search());
    assert!(!start.in_results(), "no results while the name is typed");
    let row = LogicalRect { left: column.left + 48.0, top: 0.0, right: column.right - 16.0, bottom: 56.0 };
    assert_eq!(start.name_field_rect(), Some(row));
    assert_eq!(start.query.text(), "ab", "the query is kept");
}

#[test]
fn escape_closes_the_field_first_and_the_results_come_back() {
    let mut start = in_search();
    start.query.insert("ab");
    start.after_query_edit(true);
    start.begin_account_name(false);
    start.on_key(press(StartKey::Escape, false));
    assert!(start.arrange.name.is_none());
    assert!(start.in_results());
    assert_eq!(start.focus, Some(Target::Account));
}

#[test]
fn enter_keeps_the_typed_name() {
    let mut start = in_search();
    start.begin_account_name(false);
    typed(&mut start, "Ace");
    let outcome = start.on_key(press(StartKey::Enter, false));
    start.on_key(StartKeyEvent::Released(StartKey::Enter));
    assert_eq!(outcome.action, StartAction::AccountName(Some("Ace".to_owned())));
    assert!(start.arrange.name.is_none());
}

#[test]
fn typing_while_the_field_is_open_never_reaches_the_query() {
    let mut start = in_search();
    start.begin_account_name(false);
    start.on_key(StartKeyEvent::Character('Z'));
    assert!(start.query.is_empty());
    assert_eq!(start.arrange.name.as_ref().map(|field| field.text.text()), Some("Z"));
}

#[test]
fn the_account_is_the_first_tab_stop_and_not_a_panel_stop() {
    let mut start = in_search();
    assert_eq!(start.focus_order().first(), Some(&Target::Account));
    assert!(!start.side_stops().contains(&Target::Account));
    start.focus = None;
    start.on_key(press(StartKey::Tab, false));
    assert_eq!(start.focus, Some(Target::Account));
}
