//! The Windows key switches from a click on the page to what the page shows
//! next, over the app's own state and a `state.ini` that only records: in
//! the flow, through the trial, after Keep, and after a start that finds the
//! takeover kept, each switch flips and shows what holds, and Keep writes
//! what the trial showed. A choice `state.ini` does not take leaves the
//! switch as it was.

// -- Std Imports --
use std::path::Path;
use std::time::Duration;

// -- Crate Imports --
use super::TakeoverPhase;
use super::win_key_choice::{KeyChoice, KeySwitch, KeysNotWritten, chosen_keys, key_switch, owner_of};
use crate::config::{ShellChoice, ShellWinKeys, WinKeyOwner};
use crate::ui::{SettingsAction, SettingsView, TaskbarAction, TaskbarFacts, TaskbarState};

const HERE: &str = "5d1f0c8a93b7e214";
const BUILD: Option<u32> = Some(26200);

/// The app's side of the switches, as `AppState` keeps it.
struct App {
    phase: TakeoverPhase,
    flow_open: bool,
    pending: ShellWinKeys,
    /// `[shell]` as Hexway holds it.
    stored: ShellChoice,
    /// `[shell]` as the next start reads it.
    disk: ShellChoice,
    installation: Option<&'static str>,
    /// `state.ini` refuses every write.
    refuses: bool,
}

impl App {
    /// A first start: nothing stored.
    fn fresh() -> App {
        App {
            phase: TakeoverPhase::Beside,
            flow_open: false,
            pending: ShellWinKeys::default(),
            stored: ShellChoice::default(),
            disk: ShellChoice::default(),
            installation: Some(HERE),
            refuses: false,
        }
    }

    /// The next start: what `state.ini` holds, the takeover taken again as
    /// kept, or on a trial after a Windows update; no flow open, so the
    /// trial tries on the stored keys.
    fn restarted(&self, updated: bool) -> App {
        let mut app = App { stored: self.disk.clone(), disk: self.disk.clone(), ..App::fresh() };
        app.phase = if updated { TakeoverPhase::trial(Duration::ZERO, true) } else { TakeoverPhase::Kept };
        app.pending = app.disk.win_keys_here(app.installation);
        app
    }

    fn chosen(&self) -> ShellWinKeys {
        chosen_keys(self.phase, self.flow_open, self.pending, &self.stored, self.installation)
    }

    fn facts(&self) -> TaskbarFacts {
        let state = match self.phase {
            TakeoverPhase::Beside if self.flow_open => TaskbarState::Flow,
            TakeoverPhase::Beside => TaskbarState::Beside,
            TakeoverPhase::Trial { updated, .. } => TaskbarState::Trial { seconds: 15, updated },
            TakeoverPhase::Kept => TaskbarState::Kept,
        };
        let chosen = self.chosen();
        TaskbarFacts {
            state,
            win_key: key_switch(chosen.win_key, None),
            shortcuts: key_switch(chosen.shortcuts, None),
            ..TaskbarFacts::default()
        }
    }

    /// Do what the page asked.
    fn act(&mut self, action: SettingsAction) -> Result<(), KeysNotWritten> {
        let (switch, owner) = match action {
            SettingsAction::Taskbar(TaskbarAction::ChooseWinKey(asked)) => (KeySwitch::WinKey, owner_of(&asked)),
            SettingsAction::Taskbar(TaskbarAction::ChooseShortcuts(asked)) => (KeySwitch::Shortcuts, owner_of(&asked)),
            other => panic!("the switch asked for {other:?}"),
        };
        let (disk, refuses) = (&mut self.disk, self.refuses);
        let mut choice = KeyChoice {
            phase: self.phase,
            flow_open: self.flow_open,
            pending: &mut self.pending,
            stored: &mut self.stored,
            installation: self.installation,
            state_path: Some(Path::new("state.ini")),
        };
        choice.choose(switch, owner, |_, installation, keys| {
            if refuses {
                return Err("the disk is full".to_owned());
            }
            disk.note_win_keys(installation, *keys);
            Ok(())
        })
    }

    /// The switch unfolds the flow, which starts from what is stored.
    fn open_flow(&mut self) {
        self.pending = self.stored.win_keys_here(self.installation);
        self.flow_open = true;
    }

    /// Replace now, from the flow.
    fn replace_now(&mut self) {
        self.phase = TakeoverPhase::trial(Duration::ZERO, false);
        self.flow_open = false;
    }

    /// Keep: the choice and the pending keys written, and held as written.
    fn keep(&mut self) {
        assert!(self.phase.keep());
        let installation = self.installation.expect("an installation");
        self.disk.note_kept(installation, BUILD, self.pending);
        self.stored.note_kept(installation, BUILD, self.pending);
    }
}

/// Click a switch and redraw: it must flip, and show what holds.
fn click(app: &mut App, view: &mut SettingsView, shortcuts: bool) {
    view.show_taskbar_facts(app.facts());
    let before = view.win_key_switch_on(shortcuts);
    let outcome = view.click_win_key_switch(shortcuts);
    app.act(outcome.action).expect("the choice lands");
    view.show_taskbar_facts(app.facts());
    assert_eq!(view.win_key_switch_on(shortcuts), !before, "the switch flips (shortcuts: {shortcuts})");
}

fn shown(app: &App, view: &mut SettingsView) -> (bool, bool) {
    view.show_taskbar_facts(app.facts());
    (view.win_key_switch_on(false), view.win_key_switch_on(true))
}

fn keys(win_key: WinKeyOwner, shortcuts: WinKeyOwner) -> ShellWinKeys {
    ShellWinKeys { win_key, shortcuts }
}

#[test]
fn in_the_flow_each_switch_flips_and_nothing_is_written() {
    let mut app = App::fresh();
    app.open_flow();
    let mut view = SettingsView::with_taskbar_facts(app.facts());
    click(&mut app, &mut view, false);
    click(&mut app, &mut view, true);
    assert_eq!(shown(&app, &mut view), (true, true));
    click(&mut app, &mut view, false);
    assert_eq!(shown(&app, &mut view), (false, true));
    assert_eq!(app.disk, ShellChoice::default(), "the flow's choice waits for Keep");
}

#[test]
fn the_trial_tries_on_the_flows_choice_and_a_switch_writes_at_once() {
    let mut app = App::fresh();
    app.open_flow();
    let mut view = SettingsView::with_taskbar_facts(app.facts());
    click(&mut app, &mut view, true);
    app.replace_now();
    assert_eq!(shown(&app, &mut view), (false, true), "what the flow chose holds through the trial");
    assert_eq!(app.chosen(), keys(WinKeyOwner::Windows, WinKeyOwner::Hexway));
    click(&mut app, &mut view, false);
    assert_eq!(shown(&app, &mut view), (true, true));
    assert_eq!(app.disk.win_keys_here(Some(HERE)), keys(WinKeyOwner::Hexway, WinKeyOwner::Hexway));
    click(&mut app, &mut view, true);
    assert_eq!(shown(&app, &mut view), (true, false));
    assert!(!app.disk.kept, "a switch never keeps the takeover");
}

#[test]
fn keep_writes_what_the_trial_showed_and_the_switches_still_flip() {
    let mut app = App::fresh();
    app.open_flow();
    let mut view = SettingsView::with_taskbar_facts(app.facts());
    click(&mut app, &mut view, false);
    app.replace_now();
    let trial = shown(&app, &mut view);
    app.keep();
    assert_eq!(shown(&app, &mut view), trial, "Keep changes no switch");
    assert_eq!(app.disk, app.stored, "what Hexway holds is what was written");
    click(&mut app, &mut view, true);
    click(&mut app, &mut view, false);
    assert_eq!(shown(&app, &mut view), (false, true));
    assert_eq!(app.disk.win_keys_here(Some(HERE)), keys(WinKeyOwner::Windows, WinKeyOwner::Hexway));
    assert!(app.disk.kept_here(Some(HERE)));
}

#[test]
fn after_a_start_with_the_takeover_kept_the_stored_switches_show_and_flip() {
    let mut first = App::fresh();
    first.open_flow();
    let mut view = SettingsView::with_taskbar_facts(first.facts());
    click(&mut first, &mut view, true);
    first.replace_now();
    first.keep();
    let mut app = first.restarted(false);
    assert_eq!(shown(&app, &mut view), (false, true), "the stored keys");
    click(&mut app, &mut view, false);
    click(&mut app, &mut view, true);
    assert_eq!(shown(&app, &mut view), (true, false));
    assert_eq!(app.restarted(false).chosen(), keys(WinKeyOwner::Hexway, WinKeyOwner::Windows));
}

#[test]
fn a_trial_after_a_windows_update_keeps_the_stored_switches() {
    let mut first = App::fresh();
    first.open_flow();
    let mut view = SettingsView::with_taskbar_facts(first.facts());
    click(&mut first, &mut view, false);
    first.replace_now();
    first.keep();
    let mut app = first.restarted(true);
    assert_eq!(shown(&app, &mut view), (true, false), "the trial shows the stored keys");
    app.keep();
    assert_eq!(app.disk.win_keys_here(Some(HERE)), keys(WinKeyOwner::Hexway, WinKeyOwner::Windows), "Keep writes them back");
    click(&mut app, &mut view, true);
    assert_eq!(shown(&app, &mut view), (true, true));
}

#[test]
fn a_choice_state_ini_does_not_take_leaves_the_switch_as_it_was() {
    let full = KeysNotWritten::Refused("the disk is full".to_owned());
    let cases = [(true, Some(HERE), full), (false, None, KeysNotWritten::NoInstallation)];
    for (refuses, installation, why) in cases {
        for phase in [TakeoverPhase::trial(Duration::ZERO, false), TakeoverPhase::Kept] {
            let mut app = App { phase, refuses, installation, ..App::fresh() };
            let mut view = SettingsView::with_taskbar_facts(app.facts());
            let before = shown(&app, &mut view);
            let outcome = view.click_win_key_switch(false);
            assert_eq!(app.act(outcome.action), Err(why.clone()), "the failure is said");
            assert_eq!(shown(&app, &mut view), before, "the switch shows what holds");
            assert_eq!(app.disk, ShellChoice::default());
            assert_eq!(app.pending, ShellWinKeys::default(), "Keep would not write it either");
        }
    }
}

#[test]
fn a_switch_flipped_during_a_trial_on_a_profile_from_another_pc_never_keeps_the_takeover() {
    let copied = ShellChoice {
        kept: true,
        installation: Some("0123456789abcdef".to_owned()),
        kept_on_build: Some(22631),
        win_keys: ShellWinKeys::default(),
    };
    let mut app = App { stored: copied.clone(), disk: copied, ..App::fresh() };
    assert!(!app.disk.kept_here(Some(HERE)), "this PC never kept it");
    app.open_flow();
    let mut view = SettingsView::with_taskbar_facts(app.facts());
    app.replace_now();
    click(&mut app, &mut view, false);
    assert!(!app.disk.kept_here(Some(HERE)), "the next start leaves the Windows taskbar alone");
    assert!(!app.stored.kept_here(Some(HERE)));
    assert_eq!(app.disk.win_keys_here(Some(HERE)).win_key, WinKeyOwner::Hexway);
}
