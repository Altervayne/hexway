//! The account in Start's footer, driven as a person drives it: its menu's
//! rows and the ones Windows turns off, a click as a press and a release on
//! the control, the keys and the confirm's arming. The rest is in
//! `account_field_tests`.

use super::{AccountView, AvatarPicture, OffReason, PowerRows, SessionRows};
use crate::config::{AccountPicture, TileIcon};
use crate::render::{LogicalPoint, LogicalRect, MotionScale};
use crate::ui::start::start_tests::{opened, press};
use crate::ui::start::{
    Start, StartAction, StartButton, StartKey, StartKeyEvent, StartModifiers, StartOutcome, StartPointerEvent,
    StartRun, Target,
};
use crate::ui::widget::QuickAction;
use std::time::{Duration, Instant};

/// Where the account was drawn, and a point on it and one off it.
const ACCOUNT: LogicalRect = LogicalRect {
    left: 12.0,
    top: 590.0,
    right: 140.0,
    bottom: 622.0,
};
const ON: LogicalPoint = LogicalPoint { x: 40.0, y: 606.0 };
const OFF: LogicalPoint = LogicalPoint { x: 300.0, y: 300.0 };

pub(super) fn with_account(view: AccountView) -> Start {
    let mut start = opened(Vec::new());
    start.set_account(view);
    start.hits = vec![(ACCOUNT, Target::Account)];
    start
}

fn labels(start: &Start) -> Vec<String> {
    let menu = start.arrange.menu.as_ref().expect("a menu");
    menu.rows.iter().map(|row| row.label.clone()).collect()
}

fn pointer(start: &mut Start, at: LogicalPoint, pressed: bool) -> StartOutcome {
    let (button, modifiers) = (StartButton::Primary, StartModifiers::default());
    match pressed {
        true => start.on_pointer(StartPointerEvent::Pressed {
            position: at,
            button,
            modifiers,
            touch: false,
        }),
        false => start.on_pointer(StartPointerEvent::Released {
            position: at,
            button,
            modifiers,
        }),
    }
}

pub(super) fn enter(start: &mut Start) -> StartOutcome {
    let outcome = start.on_key(press(StartKey::Enter, false));
    start.on_key(StartKeyEvent::Released(StartKey::Enter));
    outcome
}

#[test]
fn the_menu_lists_every_row_and_the_windows_rows_only_while_the_persons_own_is_set() {
    let mut start = with_account(AccountView::default());
    start.open_account_menu(false);
    let plain = [
        "Change the name shown",
        "Change the picture shown...",
        "Windows account settings",
        "Switch user",
        "Lock",
        "Sign out",
    ];
    assert_eq!(labels(&start), plain);
    let own = AccountView {
        name: Some("Corridor".to_owned()),
        alias: Some("Corridor".to_owned()),
        picture: AvatarPicture::Own(AccountPicture {
            icon: TileIcon::Glyph("bolt".to_owned()),
            focus: (50, 50),
            zoom: 100,
        }),
        ..AccountView::default()
    };
    start.set_account(own);
    assert_eq!(labels(&start)[1], "Use my Windows name");
    assert_eq!(labels(&start)[3], "Use my Windows picture");
    assert_eq!(labels(&start).len(), 8);
}

#[test]
fn a_row_windows_turns_off_stays_with_its_reason_and_enter_does_nothing() {
    let sessions = SessionRows {
        switch_user: Some(OffReason::RemoteSession),
        lock: Some(OffReason::TurnedOff),
        sign_out: Some(OffReason::TurnedOff),
        control_panel: None,
    };
    let mut start = with_account(AccountView {
        sessions,
        ..AccountView::default()
    });
    start.open_account_menu(true);
    let menu = start.arrange.menu.clone().expect("a menu");
    let notes: Vec<Option<&str>> = menu.rows.iter().map(|row| row.note.as_deref()).collect();
    assert_eq!(notes[3], Some("Not available in a remote session"));
    assert_eq!(notes[4], Some("Turned off on this PC"));
    assert_eq!(notes[5], Some("Turned off on this PC"));
    assert!(menu.rows[3..].iter().all(|row| row.action.is_none()));
    for _ in 0..5 {
        start.on_key(press(StartKey::Down, false));
    }
    assert_eq!(start.arrange.menu.as_ref().and_then(|menu| menu.selected), Some(5), "an off row is selectable");
    let outcome = enter(&mut start);
    assert_eq!(outcome.action, StartAction::None);
    assert!(start.confirm.is_none(), "an off Sign out asks nothing");
}

#[test]
fn a_click_is_a_press_and_a_release_on_the_account() {
    let mut start = with_account(AccountView::default());
    pointer(&mut start, ON, true);
    pointer(&mut start, OFF, false);
    assert!(start.arrange.menu.is_none(), "released elsewhere: nothing");
    pointer(&mut start, ON, true);
    pointer(&mut start, ON, false);
    assert!(start.arrange.menu.as_ref().is_some_and(|menu| menu.is_account()));
    assert_eq!(start.arrange.menu.as_ref().and_then(|menu| menu.selected), None);
    // The account is inside its own menu: its press closes on release.
    pointer(&mut start, ON, true);
    assert!(start.arrange.menu.is_some());
    pointer(&mut start, ON, false);
    assert!(start.arrange.menu.is_none());
}

#[test]
fn a_press_outside_only_closes_the_menu_and_a_keyboard_menu_gives_the_focus_back() {
    let mut start = with_account(AccountView::default());
    start.focus = Some(Target::Account);
    enter(&mut start);
    assert_eq!(start.arrange.menu.as_ref().and_then(|menu| menu.selected), Some(0));
    let pressed = pointer(&mut start, OFF, true);
    assert_eq!(pressed.action, StartAction::None);
    assert!(start.arrange.menu.is_none());
    assert_eq!(start.focus, Some(Target::Account));
}

#[test]
fn esc_takes_the_confirm_first_then_the_menu_and_the_focus_goes_back() {
    let mut start = with_account(AccountView::default());
    start.focus = Some(Target::Account);
    enter(&mut start);
    for _ in 0..5 {
        start.on_key(press(StartKey::Down, false));
    }
    enter(&mut start);
    assert!(start.confirm.is_some(), "Sign out asks first");
    start.on_key(press(StartKey::Escape, false));
    assert!(start.confirm.is_none());
    assert!(start.arrange.menu.is_some());
    start.on_key(press(StartKey::Escape, false));
    assert!(start.arrange.menu.is_none());
    assert_eq!(start.focus, Some(Target::Account));
}

#[test]
fn sign_out_clicked_arms_only_after_the_double_click_time() {
    let mut start = with_account(AccountView::default());
    start.set_motion(MotionScale::Full, None, Duration::from_millis(500));
    start.open_account_menu(false);
    let opened_at = Instant::now();
    start.activate_target(Target::ContextRow(5), opened_at);
    let confirm = start.confirm.as_ref().expect("a confirm");
    assert!(!confirm.is_armed(opened_at + Duration::from_millis(400)), "a slow double click");
    assert!(confirm.is_armed(opened_at + Duration::from_millis(600)));
    let accepted = start.accept_confirm(opened_at + Duration::from_millis(600));
    assert_eq!(accepted.action, StartAction::Run(StartRun::Quick(QuickAction::SignOut)));
}

#[test]
fn the_opening_enter_and_its_repeats_never_run_a_row() {
    let mut start = with_account(AccountView::default());
    start.focus = Some(Target::Account);
    start.on_key(press(StartKey::Enter, false));
    assert!(start.arrange.menu.is_some());
    for repeat in [true, false] {
        let repeated = start.on_key(press(StartKey::Enter, repeat));
        assert_eq!(repeated.action, StartAction::None);
    }
    assert!(start.arrange.name.is_none(), "the first row did not run");
}

#[test]
fn a_confirm_goes_when_its_menus_rows_change_under_it() {
    let mut start = with_account(AccountView::default());
    start.open_account_menu(false);
    start.activate_target(Target::ContextRow(5), Instant::now());
    assert!(start.confirm.is_some(), "Sign out asks first");
    let sessions = SessionRows {
        sign_out: Some(OffReason::TurnedOff),
        ..SessionRows::default()
    };
    start.set_account(AccountView { sessions, ..AccountView::default() });
    assert!(start.confirm.is_none());
    let mut start = with_account(AccountView::default());
    start.toggle_power_menu();
    start.activate_target(Target::MenuRow(1), Instant::now());
    assert!(start.confirm.is_some(), "Restart asks first");
    let power = PowerRows { sleep: None, hibernate: true };
    start.set_account(AccountView { power, ..AccountView::default() });
    assert!(start.confirm.is_none(), "the row is Hibernate now");
}
