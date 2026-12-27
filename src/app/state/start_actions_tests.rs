//! The tests of `build_start_actions`: Hexway's settings rank before
//! Windows', the actions that cannot be undone ask first, and the actions
//! bound to a state show and are named as that state says.

use super::start_actions::{BoardOffer, StartOffers, build_start_actions};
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
fn the_clipboard_history_says_how_it_stands_and_offers_its_pause_or_its_resume() {
    let bare = StartOffers::default();
    let note = |offers: &StartOffers| actions(offers).into_iter().find(|entry| entry.action == QuickAction::ClipboardHistory).expect("offered").note;
    assert_eq!(note(&bare), None);
    let offers = |note: Option<&str>, act| StartOffers { board: BoardOffer { note: note.map(str::to_owned), act }, ..StartOffers::default() };
    let paused = offers(Some("Paused until 15:30"), Some(QuickAction::ResumeClipboard));
    assert_eq!(note(&paused).as_deref(), Some("Paused until 15:30"));
    assert_eq!(actions(&paused).iter().filter(|entry| entry.note.is_some()).count(), 1, "under its name alone");
    let recording = offers(None, Some(QuickAction::PauseClipboard));
    for (offers, pause, resume) in [(&bare, None, None), (&recording, Some("Pause clipboard history"), None), (&paused, None, Some("Resume clipboard history"))] {
        assert_eq!(label_of(offers, QuickAction::PauseClipboard).as_deref(), pause);
        assert_eq!(label_of(offers, QuickAction::ResumeClipboard).as_deref(), resume);
    }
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

const SNAP_RESULTS: [QuickAction; 6] = [
    QuickAction::SnipRegion,
    QuickAction::SnipWindow,
    QuickAction::SnipScreen,
    QuickAction::SnipAllScreens,
    QuickAction::SnipText,
    QuickAction::SnipVideo,
];

/// The Hexsnap results a query finds in `catalog`'s language, as Start matches
/// names and the words an action is also found by.
fn snap_found(query: &str, catalog: &Catalog, screens: usize) -> Vec<QuickAction> {
    let needle = crate::locale::folded_needle(query);
    let found = |entry: &StartActionEntry| {
        crate::locale::locate(&entry.label, &needle).is_some() || crate::locale::locate(&entry.keywords, &needle).is_some()
    };
    build_start_actions(catalog, &StartOffers { screens, ..StartOffers::default() })
        .into_iter()
        .filter(|entry| SNAP_RESULTS.contains(&entry.action) && found(entry))
        .map(|entry| entry.action)
        .collect()
}

#[test]
fn hexsnap_offers_six_results_named_as_the_mockup_names_them_and_five_on_one_screen() {
    let words = |catalog: &Catalog| -> Vec<String> {
        let offers = StartOffers { screens: 2, ..StartOffers::default() };
        let all = build_start_actions(catalog, &offers);
        SNAP_RESULTS.iter().map(|wanted| all.iter().find(|entry| entry.action == *wanted).expect("offered").label.clone()).collect()
    };
    assert_eq!(
        words(Catalog::english()),
        ["Capture a region", "Capture a window", "Capture the screen", "Capture all screens", "Copy text from the screen", "Record the screen"]
    );
    assert_eq!(
        words(Catalog::bundled("fr").expect("bundled")),
        [
            "Capturer une r\u{e9}gion",
            "Capturer une fen\u{ea}tre",
            "Capturer l'\u{e9}cran",
            "Capturer tous les \u{e9}crans",
            "Copier le texte de l'\u{e9}cran",
            "D\u{e9}marrer une vid\u{e9}o de l'\u{e9}cran",
        ]
    );
    let one = StartOffers { screens: 1, ..StartOffers::default() };
    assert_eq!(label_of(&one, QuickAction::SnipAllScreens), None, "nothing to join on one screen");
    assert_eq!(SNAP_RESULTS.iter().filter(|wanted| label_of(&one, **wanted).is_some()).count(), 5);
    assert!(label_of(&StartOffers { screens: 2, ..StartOffers::default() }, QuickAction::SnipAllScreens).is_some());
}

#[test]
fn typing_snip_or_capture_lists_the_six_and_record_and_text_find_one_each_in_both_languages() {
    let (english, french) = (Catalog::english(), Catalog::bundled("fr").expect("bundled"));
    for query in ["snip", "capture"] {
        assert_eq!(snap_found(query, english, 2), SNAP_RESULTS, "{query}");
    }
    assert_eq!(snap_found("capture", french, 2), SNAP_RESULTS, "capture finds the six in French too");
    assert_eq!(snap_found("capturer", french, 2), SNAP_RESULTS[..4], "the text and video names keep clear of Save");
    assert_eq!(snap_found("record", english, 2), [QuickAction::SnipVideo]);
    assert_eq!(snap_found("video", french, 2), [QuickAction::SnipVideo]);
    assert_eq!(snap_found("text", english, 2), [QuickAction::SnipText]);
    assert_eq!(snap_found("texte", french, 2), [QuickAction::SnipText]);
    assert_eq!(snap_found("snip", english, 1).len(), 5, "five on one screen");
}

#[test]
fn the_six_have_a_token_for_a_tile_a_routine_step_and_a_name_for_the_panel() {
    use crate::app::state::routines::plan::action_named;
    // The one list the tile parser also checks (`config::SNAP_BUILTINS`).
    for (token, wanted) in crate::config::SNAP_BUILTINS.iter().zip(SNAP_RESULTS) {
        assert_eq!(action_named(token), Some(wanted), "{token}");
        assert!(crate::ui::copy::builtin_name(token).is_some(), "{token} has a short name");
    }
}
