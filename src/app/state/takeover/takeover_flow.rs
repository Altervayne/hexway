//! The takeover's flow as the person drives it: the switch unfolding the
//! page, Replace now taking the taskbar's place on a trial, Keep writing the
//! choice, and every way back; the lines each says; what must be on the main
//! bar first, put there by "Add them"; and what the page is told. A take
//! waits until any hold nobody gave back is put back and checked.

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::super::AppState;
use crate::app::takeover::{
    GiveBack, HELD, ShellHands, TakeoverPhase, WayBack, give_back, may_take, original_of, take_over, unix_now,
};
use super::takeover_choices::owner_of;
use crate::config::{BarEdit, BarModule, save_shell_kept, save_shell_off};
use crate::locale::TextKey;
use crate::platform::own_process;
use crate::ui::copy::Phrase;
use crate::ui::settings_copy as copy;
use crate::ui::{LineOffer, TaskbarAction, TaskbarFacts, TaskbarState};

/// How long a takeover line stays on the run chip.
const LINE_SHOWN: Duration = Duration::from_secs(30);
/// What the main bar must show before the taskbar is replaced: what the
/// status net then keeps, and Start.
const CHECKLIST: [BarModule; 5] =
    [BarModule::StartButton, BarModule::Tray, BarModule::QuickSettings, BarModule::Clock, BarModule::Bell];

impl AppState {
    /// Do what the Windows taskbar page asks.
    pub(in crate::app::state) fn act_on_taskbar_action(&mut self, action: TaskbarAction) {
        match action {
            TaskbarAction::OpenFlow => {
                // The choices the flow offers start from what is stored.
                self.takeover.flow_win_keys = self
                    .screens
                    .state
                    .shell
                    .win_keys_here(self.takeover.installation.as_deref());
                self.takeover.flow_open = true;
            }
            TaskbarAction::CloseFlow => {
                self.takeover.flow_open = false;
                self.forget_kept_taskbar();
            }
            TaskbarAction::ReplaceNow => {
                self.replace_taskbar(Some(false));
            }
            TaskbarAction::Keep => self.keep_taskbar(),
            TaskbarAction::BringBack => self.bring_taskbar_back(WayBack::TurnedOff),
            TaskbarAction::AddStatusModules => self.add_checklist_modules(),
            TaskbarAction::ChooseWinKey(chosen) => self.choose_win_key(owner_of(chosen)),
            TaskbarAction::ChooseShortcuts(chosen) => self.choose_shortcuts(owner_of(chosen)),
        }
        self.refresh_settings_window();
    }

    /// Start's "Replace the Windows taskbar": the settings page, its flow
    /// unfolded as the switch unfolds it, unless a lock or a hold says
    /// otherwise. Nothing is hidden from a search result.
    pub(in crate::app::state) fn open_taskbar_flow(&mut self) {
        if !self.takeover.phase.holds() && !self.takeover_barred() {
            self.takeover.flow_win_keys = self
                .screens
                .state
                .shell
                .win_keys_here(self.takeover.installation.as_deref());
            self.takeover.flow_open = true;
        }
        self.open_settings_on(crate::ui::Page::Taskbar);
        self.refresh_settings_window();
    }

    /// The person asked, from the run chip, to hide the Windows taskbar again.
    pub(in crate::app::state) fn hide_taskbar_again(&mut self) {
        if self.replace_taskbar(Some(false)) {
            self.runs.runner.withdraw_line(LineOffer::HideTaskbarAgain);
            self.runs.runner.withdraw_line(LineOffer::RetryTaskbar);
            self.after_runner_input(Vec::new());
        }
    }

    /// Whether Hexway holds the Windows taskbar's place.
    pub(in crate::app::state) fn takeover_holds(&self) -> bool {
        self.takeover.phase.holds()
    }

    /// Whether `config.ini` locks the takeover off, or this PC cannot keep
    /// its note about the taskbar.
    fn takeover_barred(&self) -> bool {
        let side = &self.takeover;
        self.settings.config_file.shell_lock.replace.is_some() || side.record.is_none() || side.installation.is_none()
    }

    /// Take the Windows taskbar's place: on a trial when `trial` says so
    /// (and whether a Windows feature update asks again), else kept at once.
    /// Returns whether it was taken.
    pub(in crate::app::state) fn replace_taskbar(&mut self, trial: Option<bool>) -> bool {
        if self.takeover.phase.holds() || self.takeover_barred() {
            return false;
        }
        if !may_take(self.settle_taskbar_record()) {
            eprintln!("hexway: an earlier hold of the Windows taskbar is not settled, so it is not hidden");
            self.say_taskbar_line(copy::TASKBAR_NOT_HIDDEN, Some(LineOffer::RetryTaskbar));
            return false;
        }
        let hold = match take_over(self, own_process(), unix_now()) {
            Ok(hold) => hold,
            Err(refusal) => {
                // The take gave back what it changed: nothing is held.
                HELD.take();
                eprintln!("hexway: the Windows taskbar was not hidden: {refusal:?}");
                self.say_taskbar_line(copy::TASKBAR_NOT_HIDDEN, Some(LineOffer::RetryTaskbar));
                return false;
            }
        };
        let side = &mut self.takeover;
        side.hold = Some(hold);
        side.flow_open = false;
        side.unclean = false;
        side.phase = match trial {
            Some(updated) => TakeoverPhase::trial(side.clock(), updated),
            None => TakeoverPhase::Kept,
        };
        self.watch_taskbar();
        self.follow_status_net();
        self.after_taskbar_changed();
        self.show_takeover_chip();
        self.sync_win_key_hook();
        true
    }

    /// Keep the trial: the choice is written for this installation and build.
    fn keep_taskbar(&mut self) {
        if !self.takeover.phase.keep() {
            return;
        }
        self.close_takeover_chip();
        let side = &self.takeover;
        // No place for the choice, or no installation to bind it to: it cannot
        // be kept, and the Windows taskbar comes back.
        let keys = self.takeover.flow_win_keys;
        let saved = match (self.screens.state_path.as_deref(), side.installation.as_deref()) {
            (Some(path), Some(installation)) => save_shell_kept(path, installation, side.build, &keys),
            _ => Err(String::new()),
        };
        match saved {
            Ok(()) => {
                self.screens.state.shell.kept = true;
                self.screens.state.shell.installation = self.takeover.installation.clone();
                self.screens.state.shell.kept_on_build = self.takeover.build;
                self.announce_in_settings(Phrase::new(copy::REPLACE_KEPT), None);
            }
            Err(error) => {
                eprintln!("hexway: replacing the Windows taskbar could not be kept: {error}");
                self.bring_taskbar_back(WayBack::TurnedOff);
            }
        }
    }

    /// Give the Windows taskbar back as `way`. Turning it off and Reset all
    /// also forget the choice, held or not. A hold the restore guard already
    /// gave back, after a panic, only leaves the app's own state to follow.
    pub(in crate::app::state) fn bring_taskbar_back(&mut self, way: WayBack) {
        if matches!(way, WayBack::TurnedOff | WayBack::ResetAll) {
            self.forget_kept_taskbar();
        }
        if way == WayBack::ResetAll {
            self.forget_win_keys();
        }
        let held = HELD.take();
        if held.is_none() && !self.takeover.phase.holds() {
            return;
        }
        self.close_takeover_chip();
        self.takeover.watch = None;
        let back = match held {
            Some(held) => {
                let live = crate::platform::taskbar_state();
                give_back(self, Some(original_of(&held.hold, live)), way.last_end())
            }
            None => {
                self.give_back_tray();
                GiveBack { put_back: true, recorded: true }
            }
        };
        let side = &mut self.takeover;
        side.phase = TakeoverPhase::Beside;
        side.hold = None;
        side.flow_open = false;
        self.follow_status_net();
        self.after_taskbar_changed();
        self.sync_win_key_hook();
        if !back.put_back {
            eprintln!("hexway: the Windows taskbar's auto-hide could not be put back");
            self.say_taskbar_line(copy::TASKBAR_NOT_PUT_BACK, None);
        } else if way == WayBack::ResetAll {
            self.announce_in_settings(Phrase::new(copy::RESET_ALL_TASKBAR_BACK), None);
        } else if matches!(way, WayBack::TurnedOff | WayBack::TrialRanOut) {
            self.announce_in_settings(Phrase::new(copy::TASKBAR_BACK_LINE), None);
        } else if matches!(way, WayBack::TrayLost | WayBack::Panic) {
            self.say_taskbar_line(copy::TASKBAR_FAILED, Some(LineOffer::RetryTaskbar));
        }
    }

    /// Hexway's tray let the role go on its own, or failed: a taskbar with no
    /// tray is no taskbar, so the Windows taskbar comes back.
    pub(in crate::app::state) fn tray_role_lost(&mut self) {
        if self.takeover.phase.holds() {
            eprintln!("hexway: Hexway's tray stopped, so the Windows taskbar comes back");
            self.bring_taskbar_back(WayBack::TrayLost);
        }
    }

    /// Take the kept choice out of `state.ini`: the person no longer wants
    /// the taskbar replaced, and no start hides it, nor says how the last
    /// hold ended.
    fn forget_kept_taskbar(&mut self) {
        self.takeover.unclean = false;
        if !self.screens.state.shell.kept {
            return;
        }
        if let Some(path) = self.screens.state_path.as_deref() {
            if let Err(error) = save_shell_off(path) {
                eprintln!("hexway: turning off the Windows taskbar's replacement could not be saved: {error}");
            }
        }
        self.screens.state.shell.kept = false;
    }

    /// The status net follows whether Hexway holds the taskbar.
    fn follow_status_net(&mut self) {
        let holds = self.takeover.phase.holds();
        if self.settings.status_net != holds {
            self.settings.status_net = holds;
            self.apply_settings_change();
        }
    }

    /// Say `line` on the run chip, with `offer` when it has one.
    pub(in crate::app::state) fn say_taskbar_line(&mut self, line: TextKey, offer: Option<LineOffer>) {
        self.runs.runner.note_failed_line(Phrase::new(line), offer, LINE_SHOWN, Instant::now());
        self.after_runner_input(Vec::new());
    }

    /// Put what the checklist asks for on the main bar, one change each.
    fn add_checklist_modules(&mut self) {
        let Some(main) = self.settings.effective.screen_bars.iter().find(|bar| bar.is_main) else {
            return;
        };
        let missing: Vec<BarModule> = CHECKLIST.into_iter().filter(|module| !main.lineup.contains(*module)).collect();
        let Some(device) = self.bars.iter().find(|bar| bar.spec.is_main).map(|bar| bar.monitor_device_name.clone()) else {
            return;
        };
        for module in missing {
            let name = match module {
                BarModule::StartButton => copy::MODULE_START_BUTTON.label,
                BarModule::Tray => copy::MODULE_TRAY.label,
                BarModule::QuickSettings => copy::MODULE_QUICK_SETTINGS.label,
                BarModule::Bell => copy::MODULE_BELL.label,
                _ => copy::MODULE_CLOCK.label,
            };
            let label = Phrase::new(copy::STEP_MODULE_SHOWN).with_copy("module", name.unwrap_or(copy::PAGE_TASKBAR));
            self.commit_screen_edit(&device, BarEdit::Module(module, true), label, None);
        }
    }

    /// What the Windows taskbar page shows.
    pub(in crate::app::state) fn taskbar_facts(&self) -> TaskbarFacts {
        let side = &self.takeover;
        let state = match side.phase {
            TakeoverPhase::Beside if side.flow_open => TaskbarState::Flow,
            TakeoverPhase::Beside => TaskbarState::Beside,
            TakeoverPhase::Trial { until, updated } => TaskbarState::Trial {
                seconds: until.saturating_sub(side.clock()).as_secs_f32().ceil() as u32,
                updated,
            },
            TakeoverPhase::Kept => TaskbarState::Kept,
        };
        let main = self.settings.effective.screen_bars.iter().find(|bar| bar.is_main);
        TaskbarFacts {
            state,
            locked: self.settings.config_file.shell_lock.replace.as_ref().map(|line| line.text()),
            unavailable: side.record.is_none() || side.installation.is_none(),
            unclean: side.unclean,
            checklist_met: main.is_some_and(|bar| bar.enabled && CHECKLIST.iter().all(|module| bar.lineup.contains(*module))),
            win_key: self.win_key_switch(true),
            shortcuts: self.win_key_switch(false),
        }
    }
}
