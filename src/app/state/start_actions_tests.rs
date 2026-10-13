//! The tests of `build_start_actions`: Hexway's settings rank before
//! Windows', and the actions that cannot be undone ask first.

use super::start_actions::build_start_actions;
use crate::locale::Catalog;
use crate::ui::QuickAction;

#[test]
fn hexways_settings_come_before_windows_settings() {
    let actions = build_start_actions(Catalog::english(), false);
    let position =
        |wanted| actions.iter().position(|entry| entry.action == wanted).expect("offered");
    assert!(position(QuickAction::OpenHexwaySettings) < position(QuickAction::OpenSettings));
}

#[test]
fn signing_out_restarting_and_shutting_down_ask_first() {
    let asks: Vec<String> = build_start_actions(Catalog::english(), false)
        .into_iter()
        .filter(|entry| entry.confirm.is_some())
        .map(|entry| entry.label)
        .collect();
    assert_eq!(asks, ["Sign out", "Restart", "Shut down"]);
}

#[test]
fn the_tray_icons_are_offered_only_while_hexway_holds_the_tray() {
    let offered = |held| build_start_actions(Catalog::english(), held).iter().any(|entry| entry.action == QuickAction::TrayIcons);
    assert!(!offered(false));
    assert!(offered(true));
}
