//! The tests of `build_start_actions`: Hexway's settings rank before
//! Windows', the actions that cannot be undone ask first, and the actions
//! bound to a state show and are named as that state says.

use super::start_actions::{StartOffers, build_start_actions};
use crate::locale::Catalog;
use crate::ui::{QuickAction, StartActionEntry};

fn actions(offers: &StartOffers) -> Vec<StartActionEntry> {
    build_start_actions(Catalog::english(), offers)
}

fn label_of(offers: &StartOffers, action: QuickAction) -> Option<String> {
    actions(offers).into_iter().find(|entry| entry.action == action).map(|entry| entry.label)
}

#[test]
fn hexways_settings_come_before_windows_settings() {
    let actions = actions(&StartOffers::default());
    let position =
        |wanted| actions.iter().position(|entry| entry.action == wanted).expect("offered");
    assert!(position(QuickAction::OpenHexwaySettings) < position(QuickAction::OpenSettings));
}

#[test]
fn signing_out_restarting_and_shutting_down_ask_first() {
    let asks: Vec<String> = actions(&StartOffers::default())
        .into_iter()
        .filter(|entry| entry.confirm.is_some())
        .map(|entry| entry.label)
        .collect();
    assert_eq!(asks, ["Sign out", "Restart", "Shut down"]);
}

#[test]
fn the_tray_icons_are_offered_only_while_hexway_holds_the_tray() {
    let offered = |tray_held| label_of(&StartOffers { tray_held, ..StartOffers::default() }, QuickAction::TrayIcons).is_some();
    assert!(!offered(false));
    assert!(offered(true));
}

#[test]
fn bring_back_shows_only_while_hexway_holds_the_taskbar_and_replace_only_while_it_does_not() {
    let beside = StartOffers::default();
    assert_eq!(label_of(&beside, QuickAction::BringBackTaskbar), None, "nothing to bring back");
    assert_eq!(label_of(&beside, QuickAction::ReplaceTaskbar).as_deref(), Some("Replace the Windows taskbar"));
    let held = StartOffers { taskbar_held: true, ..StartOffers::default() };
    assert_eq!(label_of(&held, QuickAction::BringBackTaskbar).as_deref(), Some("Bring back the Windows taskbar"));
    assert_eq!(label_of(&held, QuickAction::ReplaceTaskbar), None);
    assert!(actions(&held).iter().all(|entry| entry.confirm.is_none() || entry.action != QuickAction::BringBackTaskbar), "the safe way never asks");
}

#[test]
fn quiet_mode_and_focus_are_named_by_whether_they_run() {
    let off = StartOffers::default();
    assert_eq!(label_of(&off, QuickAction::QuietMode).as_deref(), Some("Turn on quiet mode"));
    assert_eq!(label_of(&off, QuickAction::FocusSession).as_deref(), Some("Start a focus session"));
    let on = StartOffers { quiet_on: true, focus_on: true, ..StartOffers::default() };
    assert_eq!(label_of(&on, QuickAction::QuietMode).as_deref(), Some("Turn off quiet mode"));
    assert_eq!(label_of(&on, QuickAction::FocusSession).as_deref(), Some("End focus"));
    let quiet_only = StartOffers { quiet_on: true, ..StartOffers::default() };
    assert_eq!(label_of(&quiet_only, QuickAction::FocusSession).as_deref(), Some("Start a focus session"), "each follows its own state");
}

#[test]
fn each_tray_icon_is_found_by_its_tooltip_while_hexway_holds_the_tray() {
    let icons = vec![(7, "VPN: connected".to_owned()), (9, "  ".to_owned()), (11, "Sync".to_owned())];
    let held = StartOffers { tray_held: true, tray_icons: icons.clone(), ..StartOffers::default() };
    let found: Vec<(QuickAction, String)> = actions(&held)
        .into_iter()
        .filter(|entry| matches!(entry.action, QuickAction::TrayIcon(_)))
        .map(|entry| (entry.action, entry.label))
        .collect();
    assert_eq!(
        found,
        [(QuickAction::TrayIcon(7), "VPN: connected".to_owned()), (QuickAction::TrayIcon(11), "Sync".to_owned())],
        "an icon with no words has nothing to be found by"
    );
    let beside = StartOffers { tray_icons: icons, ..StartOffers::default() };
    assert!(!actions(&beside).iter().any(|entry| matches!(entry.action, QuickAction::TrayIcon(_))), "no tray, no icons");
}
