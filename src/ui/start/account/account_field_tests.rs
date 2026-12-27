//! The account's name field, the page bar line it leaves, its place in the
//! Tab order, Letters from the alias alone, the power menu's Sleep and
//! Hibernate, the side panel's Lock under its policy, and words that never
//! carry a name.

use super::account_field::account_name_change;
use super::account_tests::{enter, with_account};
use super::{AccountView, OffReason, PowerRows, SessionRows};
use crate::config::{EditLabel, EditSaid};
use crate::locale::Catalog;
use crate::ui::copy::{edit_label, edit_said};
use crate::ui::start::commands::{SideSlot, SideTarget};
use crate::ui::start::start_tests::press;
use crate::ui::start::{Start, StartAction, StartKey, StartKeyEvent, StartRun, Target};
use crate::ui::widget::QuickAction;
use std::time::Instant;

#[test]
fn the_name_field_writes_only_on_a_change_and_empty_means_the_windows_name() {
    assert_eq!(account_name_change("", ""), None);
    assert_eq!(account_name_change("", "   "), None);
    assert_eq!(account_name_change("Corridor", " Corridor "), None);
    assert_eq!(account_name_change("", "Night  shift"), Some(Some("Night shift".to_owned())));
    assert_eq!(account_name_change("Corridor", ""), Some(None));
    let mut start = with_account(AccountView::default());
    start.begin_account_name(true);
    assert_eq!(start.arrange.name.as_ref().map(|field| field.text.text().to_owned()), Some(String::new()));
    assert_eq!(enter(&mut start).action, StartAction::None, "opened empty, kept empty: nothing");
    start.begin_account_name(true);
    for character in "Night".chars() {
        start.on_key(StartKeyEvent::Character(character));
    }
    assert_eq!(enter(&mut start).action, StartAction::AccountName(Some("Night".to_owned())));
    assert_eq!(start.focus, Some(Target::Account));
}

#[test]
fn the_windows_name_shown_never_fills_the_field_or_is_written() {
    let mut start = with_account(AccountView {
        name: Some("Windows Person".to_owned()),
        alias: None,
        ..AccountView::default()
    });
    start.begin_account_name(true);
    assert_eq!(start.arrange.name.as_ref().map(|field| field.text.text().to_owned()), Some(String::new()));
    assert_eq!(enter(&mut start).action, StartAction::None);
}

#[test]
fn the_field_holds_the_alias_selected_and_stops_at_sixty_four_characters() {
    let mut start = with_account(AccountView {
        alias: Some("Corridor".to_owned()),
        name: Some("Corridor".to_owned()),
        ..AccountView::default()
    });
    start.begin_account_name(false);
    let field = start.arrange.name.as_ref().expect("a field");
    assert!(field.text.selects_all());
    assert_eq!(field.text.text(), "Corridor");
    start.paste(&format!("{}\nsecond line", "x".repeat(70)));
    assert_eq!(start.arrange.name.as_ref().map(|field| field.text.text().chars().count()), Some(64));
    assert!(!start.on_key(StartKeyEvent::Character('y')).redraw, "typing past the cap does nothing");
    start.on_key(press(StartKey::Escape, false));
    assert!(start.arrange.name.is_none());
    assert_eq!(start.focus, Some(Target::Account), "Esc puts back and gives the focus to the account");
}

#[test]
fn the_page_bar_line_leaves_the_account_alone_and_the_focus_never_goes_to_undo() {
    let mut start = with_account(AccountView::default());
    start.focus = Some(Target::Account);
    start.announce("Name changed.".to_owned(), Instant::now());
    for _ in 0..8 {
        start.on_key(press(StartKey::Tab, false));
        assert_ne!(start.focus, Some(Target::FooterChip), "Ctrl+Z reaches Undo, Tab never does");
    }
    assert!(start.arrange.footer.is_some(), "the line under the grid stays its five seconds");
    start.focus = Some(Target::Account);
    enter(&mut start);
    assert!(start.arrange.menu.as_ref().is_some_and(|menu| menu.is_account()), "Enter opens the menu at once");
}

#[test]
fn tab_reaches_the_account_after_the_tiles_then_gear_and_power() {
    let mut start = with_account(AccountView::default());
    start.focus = None;
    let mut seen = Vec::new();
    for _ in 0..4 {
        start.on_key(press(StartKey::Tab, false));
        seen.push(start.focus);
    }
    assert_eq!(seen, [Some(Target::Account), Some(Target::Gear), Some(Target::Power), None]);
}

#[test]
fn letters_come_from_the_alias_alone() {
    let mut start = with_account(AccountView {
        name: Some("Windows Person".to_owned()),
        ..AccountView::default()
    });
    assert_eq!(start.alias_letters(), None, "never the Windows name's");
    start.open_account_picker();
    let picked = start.picker_click(crate::ui::start::picker::PickerHit::Letters);
    assert_eq!(picked.action, StartAction::None);
    start.set_account(AccountView {
        alias: Some("  1-Corridor".to_owned()),
        ..AccountView::default()
    });
    assert_eq!(start.alias_letters().as_deref(), Some("1C"));
}

#[test]
fn sleep_runs_at_once_restart_asks_and_hibernate_shows_only_where_offered() {
    let mut start = with_account(AccountView::default());
    let verbs = |start: &Start| start.power_rows().iter().map(|row| row.action).collect::<Vec<_>>();
    assert_eq!(verbs(&start), [QuickAction::Sleep, QuickAction::Restart, QuickAction::ShutDown]);
    start.focus = Some(Target::Power);
    enter(&mut start);
    assert_eq!(start.focus, Some(Target::MenuRow(0)), "the keyboard opens on Sleep");
    let slept = enter(&mut start);
    assert_eq!(slept.action, StartAction::Run(StartRun::Quick(QuickAction::Sleep)));
    assert!(start.confirm.is_none());
    start.set_account(AccountView {
        power: PowerRows {
            sleep: Some(OffReason::CannotSleep),
            hibernate: true,
        },
        ..AccountView::default()
    });
    assert_eq!(verbs(&start).len(), 4);
    start.toggle_power_menu();
    assert_eq!(start.choose_power_row(0, true).action, StartAction::None, "Sleep off does nothing");
    let hibernated = start.choose_power_row(1, true);
    assert_eq!(hibernated.action, StartAction::Run(StartRun::Quick(QuickAction::Hibernate)));
    start.toggle_power_menu();
    start.choose_power_row(2, true);
    assert!(start.confirm.is_some(), "Restart still asks");
}

#[test]
fn the_side_panels_lock_turned_off_is_dimmed_inert_and_says_why() {
    let mut start = with_account(AccountView {
        sessions: SessionRows {
            lock: Some(OffReason::TurnedOff),
            ..SessionRows::default()
        },
        ..AccountView::default()
    });
    start.runs.commands.side = vec![SideSlot::Action(SideTarget::Action {
        label: "Lock".to_owned(),
        action: QuickAction::Lock,
    })];
    assert!(start.action_off(QuickAction::Lock).is_some());
    assert_eq!(start.activate_side(Target::SideItem(0)).action, StartAction::None);
    assert!(start.arrange.footer.is_some(), "a click says why");
    start.focus = Some(Target::SideItem(0));
    assert_eq!(start.tip_shown(Instant::now()), Some(Target::SideItem(0)), "its reason on keyboard focus");
}

#[test]
fn the_account_steps_and_lines_never_carry_a_name() {
    let catalog = Catalog::english();
    assert_eq!(edit_label(&EditLabel::ChangeNameShown, catalog), "change the name shown");
    assert_eq!(edit_label(&EditLabel::ChangePictureShown, catalog), "change the picture shown");
    let said = edit_said(&[EditSaid::NameChanged], catalog);
    assert_eq!(said.as_deref(), Some("Name changed."));
    let back = edit_said(&[EditSaid::BackToWindowsPicture], catalog);
    assert_eq!(back.as_deref(), Some("Back to your Windows picture."));
}
