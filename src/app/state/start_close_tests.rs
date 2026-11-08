//! Which closes of Start bring back the app in exclusive fullscreen it opened
//! over: only a dismissal (Esc, the hotkey or Win again, Alt+F4, a click
//! outside Start onto the desktop) while no other window holds the
//! foreground. Every other give-back keeps the foreground where it goes, and
//! a hidden Start forgets the app it opened over.

// -- Crate Imports --
use super::start_close::{LostTo, StartClose, brings_back, lost_foreground_close};

/// The source of `name`'s body in `source`: from its signature to the first
/// line that closes it at the method's indent.
fn method_body<'a>(source: &'a str, name: &str) -> &'a str {
    let start = source.find(&format!("fn {name}(")).unwrap_or_else(|| panic!("{name} is defined"));
    let end = source[start..].find("\n    }\n").map_or(source.len(), |end| start + end);
    &source[start..end]
}

#[test]
fn only_a_dismissal_while_start_holds_the_foreground_brings_the_exclusive_app_back() {
    assert!(brings_back(StartClose::Dismiss, true, true), "Esc, the hotkey or Win again, Alt+F4");
    assert!(!brings_back(StartClose::Dismiss, false, true), "another window holds the foreground");
    assert!(!brings_back(StartClose::GiveBack, true, true), "Win+number, a bar or tray press, a chord panel");
    assert!(!brings_back(StartClose::GiveBack, false, true), "the foreground lost to another app");
    assert!(!brings_back(StartClose::HandOver, true, true), "a launch from Start");
    assert!(!brings_back(StartClose::Dismiss, true, false), "Start opened over no exclusive app");
}

#[test]
fn esc_the_hotkey_win_again_and_alt_f4_dismiss_and_every_other_give_back_stays_one() {
    let dismissals = [
        ("Esc", include_str!("start_input.rs"), "StartAction::Close => self.close_start(StartClose::Dismiss)"),
        ("the hotkey", include_str!("start_hotkey.rs"), "self.close_start(StartClose::Dismiss);"),
        ("Win again", include_str!("win_key.rs"), "WinChord::Start => self.on_start_hotkey(),"),
        ("Alt+F4", include_str!("event_handler.rs"), "self.close_start(StartClose::Dismiss);"),
    ];
    for (close, source, call) in dismissals {
        assert!(source.contains(call), "{close}");
    }
    let give_backs = [
        ("Win+number", include_str!("win_key.rs")),
        ("a bar press", include_str!("bar_other_buttons.rs")),
        ("a bar press", include_str!("pointer_input.rs")),
        ("a tray press", include_str!("tray/tray_input.rs")),
        ("a chord panel", include_str!("actions.rs")),
        ("a picked picture", include_str!("pictures.rs")),
        ("a picked path", include_str!("setup/path_picks.rs")),
    ];
    for (close, source) in give_backs {
        assert!(source.contains("StartClose::GiveBack") && !source.contains("StartClose::Dismiss"), "{close}");
    }
    let lost = method_body(include_str!("start_close.rs"), "on_start_lost_foreground");
    assert!(lost.contains("lost_foreground_close(self.start.over_exclusive, lost_to_now())"));
    assert!(!lost.contains("StartClose::Dismiss"), "a lost foreground dismisses only as the choice says");
}

#[test]
fn a_foreground_lost_to_the_desktop_or_to_nothing_dismisses_only_over_an_exclusive_app() {
    assert_eq!(lost_foreground_close(true, LostTo::Desktop), StartClose::Dismiss, "a click outside, on the desktop");
    assert_eq!(lost_foreground_close(true, LostTo::Nothing), StartClose::Dismiss, "no window took it");
    assert_eq!(lost_foreground_close(true, LostTo::Window), StartClose::GiveBack, "Alt+Tab, a click on an app");
    for lost_to in [LostTo::Desktop, LostTo::Nothing, LostTo::Window] {
        assert_eq!(lost_foreground_close(false, lost_to), StartClose::GiveBack, "{lost_to:?}");
    }
    let brings = |lost_to| brings_back(lost_foreground_close(true, lost_to), lost_to != LostTo::Window, true);
    assert!(brings(LostTo::Desktop) && brings(LostTo::Nothing), "the app comes back");
    assert!(!brings(LostTo::Window), "the window chosen stays in front");
}

#[test]
fn a_hidden_start_forgets_the_app_it_opened_over_and_each_open_asks_again() {
    let hide = method_body(include_str!("start_close.rs"), "hide_start_now");
    assert!(hide.contains("self.start.over_exclusive = false;"));
    let open = method_body(include_str!("start_lifecycle.rs"), "open_start");
    let fresh = &open[open.find("if !self.start.visible {").expect("a fresh open")..];
    let fresh = &fresh[..fresh.find("\n        }\n").expect("its end")];
    assert!(fresh.contains("self.start.over_exclusive = exclusive_fullscreen_front();"));
}
