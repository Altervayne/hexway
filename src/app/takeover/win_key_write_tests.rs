//! The Windows key switches when `state.ini` will not take a write, and what
//! Keep writes: a refusal is said on its row and the next click tries again,
//! in every phase the switch is left as it was, and Keep writes the person's
//! choice through the app's own write, never a default.

// -- Std Imports --
use std::time::Duration;

// -- Crate Imports --
use super::TakeoverPhase;
use super::win_key_choice::{KeySwitch, KeysNotWritten};
use super::win_key_choice_tests::{App, HERE, click, shown};
use crate::config::{ShellChoice, WinKeyOwner};
use crate::ui::SettingsView;

#[test]
fn a_choice_state_ini_does_not_take_leaves_the_switch_as_it_was() {
    let full = KeysNotWritten::Refused("the disk is full".to_owned());
    let cases = [(true, Some(HERE), full), (false, None, KeysNotWritten::NoInstallation)];
    for (refuses, installation, why) in cases {
        for (phase, flow_open) in [
            (TakeoverPhase::Beside, false),
            (TakeoverPhase::Beside, true),
            (TakeoverPhase::trial(Duration::ZERO, false), false),
            (TakeoverPhase::Kept, false),
        ] {
            let mut app = App { phase, flow_open, refuses, installation, ..App::fresh() };
            let mut view = SettingsView::with_taskbar_facts(app.facts());
            let before = shown(&app, &mut view);
            let outcome = view.click_win_key_switch(false);
            assert_eq!(app.act(outcome.action), Err(why.clone()), "the failure is said");
            assert_eq!(shown(&app, &mut view), before, "the switch shows what holds");
            assert_eq!(app.disk, ShellChoice::default());
            assert_eq!(app.stored, ShellChoice::default(), "Keep would not write it either");
        }
    }
}

#[test]
fn a_refused_write_is_said_on_its_row_and_the_next_click_tries_again() {
    let mut app = App { refuses: true, ..App::fresh() };
    let mut view = SettingsView::with_taskbar_facts(app.facts());
    let outcome = view.click_win_key_switch(true);
    assert!(app.act(outcome.action).is_err());
    view.show_taskbar_facts(app.facts());
    assert_eq!(app.refused, Some(KeySwitch::Shortcuts), "the refused row says so");
    assert!(view.win_key_switch_live(true), "and its switch stays live");
    assert!(view.win_key_switch_live(false));
    app.refuses = false;
    click(&mut app, &mut view, true);
    assert_eq!(app.refused, None, "a write that lands clears it");
    assert_eq!(app.disk.win_keys_here(Some(HERE)).shortcuts, WinKeyOwner::Hexway);
}

#[test]
fn keep_writes_the_person_s_choice_never_a_default() {
    for keys_chosen in [(false, true), (true, false), (true, true)] {
        let mut app = App::fresh();
        let mut view = SettingsView::with_taskbar_facts(app.facts());
        if keys_chosen.0 {
            click(&mut app, &mut view, false);
        }
        app.open_flow();
        if keys_chosen.1 {
            click(&mut app, &mut view, true);
        }
        app.replace_now();
        let shown_before = shown(&app, &mut view);
        app.keep();
        assert_eq!(shown_before, keys_chosen);
        assert_eq!(app.restarted(false).chosen(), app.chosen(), "the disk holds what showed");
        assert_eq!(shown(&app, &mut view), keys_chosen, "Keep reverts nothing");
        assert!(app.disk.kept_here(Some(HERE)));
    }
}
