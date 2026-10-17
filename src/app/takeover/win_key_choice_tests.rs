//! The Windows key switches from a click on the page to what the page shows
//! next, over the app's own state and a `state.ini` that only records:
//! beside the Windows taskbar, in the flow, through the trial, after Keep,
//! and after a start that finds the takeover kept, each switch flips, is
//! written at once and shows what holds; Not now and Bring it back lose
//! nothing, and Keep writes what the trial showed. The app's side kept here
//! serves `win_key_write_tests` too.

// -- Std Imports --
use std::path::Path;
use std::time::Duration;

// -- Crate Imports --
use super::TakeoverPhase;
use super::win_key_choice::{KeyChoice, KeySwitch, KeysNotWritten, keep_keys, key_switch, owner_of};
use crate::config::{ShellChoice, ShellWinKeys, WinKeyOwner};
use crate::ui::{SettingsAction, SettingsView, TaskbarAction, TaskbarFacts, TaskbarState};

pub(super) const HERE: &str = "5d1f0c8a93b7e214";
const BUILD: Option<u32> = Some(26200);

/// The app's side of the switches, as `AppState` keeps it.
pub(super) struct App {
    pub(super) phase: TakeoverPhase,
    pub(super) flow_open: bool,
    /// `[shell]` as Hexway holds it.
    pub(super) stored: ShellChoice,
    /// `[shell]` as the next start reads it.
    pub(super) disk: ShellChoice,
    pub(super) installation: Option<&'static str>,
    /// `state.ini` refuses every write.
    pub(super) refuses: bool,
    /// The switch whose last write was refused.
    pub(super) refused: Option<KeySwitch>,
}

impl App {
    /// A first start: nothing stored.
    pub(super) fn fresh() -> App {
        App {
            phase: TakeoverPhase::Beside,
            flow_open: false,
            stored: ShellChoice::default(),
            disk: ShellChoice::default(),
            installation: Some(HERE),
            refuses: false,
            refused: None,
        }
    }

    /// The next start: what `state.ini` holds, the takeover taken again as
    /// kept, or on a trial after a Windows update.
    pub(super) fn restarted(&self, updated: bool) -> App {
        let mut app = App { stored: self.disk.clone(), disk: self.disk.clone(), ..App::fresh() };
        app.phase = if updated { TakeoverPhase::trial(Duration::ZERO, true) } else { TakeoverPhase::Kept };
        app
    }

    pub(super) fn chosen(&self) -> ShellWinKeys {
        self.stored.win_keys_here(self.installation)
    }

    pub(super) fn facts(&self) -> TaskbarFacts {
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
            win_key_refused: self.refused == Some(KeySwitch::WinKey),
            shortcuts_refused: self.refused == Some(KeySwitch::Shortcuts),
            ..TaskbarFacts::default()
        }
    }

    /// Do what the page asked.
    pub(super) fn act(&mut self, action: SettingsAction) -> Result<(), KeysNotWritten> {
        let (switch, owner) = match action {
            SettingsAction::Taskbar(TaskbarAction::ChooseWinKey(asked)) => (KeySwitch::WinKey, owner_of(&asked)),
            SettingsAction::Taskbar(TaskbarAction::ChooseShortcuts(asked)) => (KeySwitch::Shortcuts, owner_of(&asked)),
            other => panic!("the switch asked for {other:?}"),
        };
        let (disk, refuses) = (&mut self.disk, self.refuses);
        let mut choice = KeyChoice {
            stored: &mut self.stored,
            installation: self.installation,
            state_path: Some(Path::new("state.ini")),
            refused: &mut self.refused,
        };
        choice.choose(switch, owner, |_, installation, keys| {
            if refuses {
                return Err("the disk is full".to_owned());
            }
            disk.note_win_keys(installation, *keys);
            Ok(())
        })
    }

    pub(super) fn open_flow(&mut self) {
        self.flow_open = true;
    }

    /// Not now: the flow folds, nothing hidden.
    pub(super) fn not_now(&mut self) {
        self.flow_open = false;
    }

    /// Replace now, from the flow.
    pub(super) fn replace_now(&mut self) {
        self.phase = TakeoverPhase::trial(Duration::ZERO, false);
        self.flow_open = false;
    }

    /// Bring it back during the trial: only `replace` would go.
    pub(super) fn bring_back(&mut self) {
        self.phase = TakeoverPhase::Beside;
    }

    /// Keep, through the app's own write: the choice written with the keys
    /// stored, and held as written.
    pub(super) fn keep(&mut self) {
        assert!(self.phase.keep());
        let disk = &mut self.disk;
        let here = (self.installation, BUILD);
        keep_keys(&mut self.stored, here, Some(Path::new("state.ini")), |_, installation, build, keys| {
            disk.note_kept(installation, build, *keys);
            Ok(())
        })
        .expect("kept");
    }
}

/// Click a switch and redraw: it must flip, and show what holds.
pub(super) fn click(app: &mut App, view: &mut SettingsView, shortcuts: bool) {
    view.show_taskbar_facts(app.facts());
    let before = view.win_key_switch_on(shortcuts);
    let outcome = view.click_win_key_switch(shortcuts);
    app.act(outcome.action).expect("the choice lands");
    view.show_taskbar_facts(app.facts());
    assert_eq!(view.win_key_switch_on(shortcuts), !before, "the switch flips (shortcuts: {shortcuts})");
}

pub(super) fn shown(app: &App, view: &mut SettingsView) -> (bool, bool) {
    view.show_taskbar_facts(app.facts());
    (view.win_key_switch_on(false), view.win_key_switch_on(true))
}

pub(super) fn keys(win_key: WinKeyOwner, shortcuts: WinKeyOwner) -> ShellWinKeys {
    ShellWinKeys { win_key, shortcuts }
}

#[test]
fn in_every_phase_a_switch_flips_and_is_written_at_once() {
    let mut app = App::fresh();
    let mut view = SettingsView::with_taskbar_facts(app.facts());
    click(&mut app, &mut view, false);
    assert_eq!(app.disk.win_keys_here(Some(HERE)), keys(WinKeyOwner::Hexway, WinKeyOwner::Windows), "beside, written");
    app.open_flow();
    click(&mut app, &mut view, true);
    assert_eq!(app.disk.win_keys_here(Some(HERE)), keys(WinKeyOwner::Hexway, WinKeyOwner::Hexway), "in the flow, written");
    app.replace_now();
    assert_eq!(shown(&app, &mut view), (true, true), "the trial tries on what was written");
    click(&mut app, &mut view, false);
    assert_eq!(app.disk.win_keys_here(Some(HERE)), keys(WinKeyOwner::Windows, WinKeyOwner::Hexway));
    assert!(!app.disk.kept, "a switch never keeps the takeover");
}

#[test]
fn not_now_and_bring_it_back_never_lose_a_choice() {
    let mut app = App::fresh();
    app.open_flow();
    let mut view = SettingsView::with_taskbar_facts(app.facts());
    click(&mut app, &mut view, true);
    app.not_now();
    assert_eq!(shown(&app, &mut view), (false, true), "Not now keeps it");
    app.open_flow();
    click(&mut app, &mut view, false);
    app.replace_now();
    app.bring_back();
    assert_eq!(shown(&app, &mut view), (true, true), "Bring it back keeps it");
    assert_eq!(app.restarted(false).chosen(), keys(WinKeyOwner::Hexway, WinKeyOwner::Hexway), "and so does the disk");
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
