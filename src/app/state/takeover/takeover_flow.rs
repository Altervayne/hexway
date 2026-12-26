//! The takeover's flow as the person drives it: the switch unfolding the
//! page, Replace now taking the taskbar's place on a trial, Keep writing the
//! choice, and every way back; and the lines each says. A take waits until
//! any hold nobody gave back is put back and checked, both under the settle
//! lock; a take refused and a give-back each leave one trace line (a refusal
//! by a self-check also its line with the Windows build), the
//! give-back with the hold's counts, and each tells the guardian the take
//! started.

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::super::AppState;
use super::takeover_retry::TakeRefused;
use crate::app::takeover::{
    BY_TAKE, HELD, KeySwitch, Settled, TakeRefusal, TakeoverPhase, WayBack, bring_back, give_back_detail, keep_keys, lock_held_detail,
    may_take, owner_of, refusal_detail, take_over, unix_now, unsettled_detail,
};
use crate::config::{save_shell_kept, save_shell_off};
use crate::locale::TextKey;
use crate::platform::{SettleLock, ShellWorkMark, own_process, say_hold_tally, taskbar_state, trace_start};
use crate::ui::copy::Phrase;
use crate::ui::settings_copy as copy;
use crate::ui::{LineOffer, TaskbarAction};

/// How long a takeover line stays on the run chip.
const LINE_SHOWN: Duration = Duration::from_secs(30);

impl AppState {
    /// Do what the Windows taskbar page asks.
    pub(in crate::app::state) fn act_on_taskbar_action(&mut self, action: TaskbarAction) {
        self.stop_start_retry();
        match action {
            TaskbarAction::OpenFlow => self.takeover.flow_open = true,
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
            TaskbarAction::ChooseWinKey(chosen) => self.choose_win_key(KeySwitch::WinKey, owner_of(&chosen)),
            TaskbarAction::ChooseShortcuts(chosen) => self.choose_win_key(KeySwitch::Shortcuts, owner_of(&chosen)),
        }
        self.refresh_settings_window();
    }

    /// Start's "Replace the Windows taskbar": the settings page, its flow
    /// unfolded as the switch unfolds it, unless a lock or a hold says
    /// otherwise. Nothing is hidden from a search result.
    pub(in crate::app::state) fn open_taskbar_flow(&mut self) {
        if !self.takeover.phase.holds() && !self.takeover_barred() {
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
    pub(super) fn takeover_barred(&self) -> bool {
        let side = &self.takeover;
        self.settings.config_file.shell_lock.replace.is_some() || side.record.is_none() || side.installation.is_none()
    }

    /// Take the Windows taskbar's place as the person asks, which ends a
    /// start's tries: on a trial when `trial` says so (and whether a Windows
    /// feature update asks again), else kept at once. Returns whether it was
    /// taken.
    pub(in crate::app::state) fn replace_taskbar(&mut self, trial: Option<bool>) -> bool {
        self.stop_start_retry();
        let taken = self.take_taskbar(trial);
        if let Err(refused) = taken {
            self.say_take_refused(refused, None);
        }
        taken.is_ok()
    }

    /// Take the Windows taskbar's place on a trial as `trial` says. A
    /// refusal is traced and on stderr; its lines are the caller's to say.
    pub(super) fn take_taskbar(&mut self, trial: Option<bool>) -> Result<(), TakeRefused> {
        if self.takeover.phase.holds() || self.takeover_barred() {
            return Err(TakeRefused::Barred);
        }
        let _taking = ShellWorkMark::begin();
        // Held through the settle and the take, so no other process settles
        // the record between them or while the take changes Windows.
        let Some(lock) = SettleLock::take() else {
            eprintln!("hexway: the Windows taskbar is being settled by another process, so it is not hidden");
            trace_start("take refused", || lock_held_detail(BY_TAKE));
            return Err(TakeRefused::Busy);
        };
        let settled = self.settle_taskbar_record(BY_TAKE);
        if !may_take(settled) {
            eprintln!("hexway: an earlier hold of the Windows taskbar is not settled, so it is not hidden");
            trace_start("take refused", || unsettled_detail(settled));
            if settled != (Settled::Restored { checked: false }) {
                return Err(TakeRefused::Before);
            }
            // Explorer has not taken the earlier auto-hide yet: the clock
            // looks again, and a start tries again as for an unread state.
            self.expect_give_back();
            return Err(TakeRefused::Take(TakeRefusal::StateUnread));
        }
        if self.takeover.give_back_due.take().is_some() {
            self.release_guardian();
        }
        let taken = take_over(self, own_process(), unix_now());
        drop(lock);
        let hold = match taken {
            Ok(hold) => hold,
            Err(refusal) => {
                // The take gave back what it changed: nothing is held, and
                // the guardian it started has nothing to watch.
                HELD.take();
                self.expect_give_back();
                self.release_guardian();
                eprintln!("hexway: the Windows taskbar was not hidden: {refusal:?}");
                trace_start("take refused", || refusal_detail(refusal));
                return Err(TakeRefused::Take(refusal));
            }
        };
        self.start_touch_watch();
        self.start_record_watch();
        let side = &mut self.takeover;
        side.hold = Some(hold);
        side.flow_open = false;
        side.unclean = false;
        side.phase = match trial {
            Some(updated) => TakeoverPhase::trial(side.clock(), updated),
            None => TakeoverPhase::Kept,
        };
        self.follow_status_net();
        trace_start("status net followed", String::new);
        self.after_taskbar_changed();
        trace_start("bands after take", String::new);
        self.show_takeover_chip();
        self.sync_win_key_hook();
        trace_start("take followed", String::new);
        Ok(())
    }

    /// Keep the trial: the choice is written for this installation and build,
    /// with the Windows key switches as they are stored.
    fn keep_taskbar(&mut self) {
        if !self.takeover.phase.keep() {
            return;
        }
        self.close_takeover_chip();
        // No place for the choice, or no installation to bind it to: it cannot
        // be kept, and the Windows taskbar comes back.
        let side = &self.takeover;
        let here = (side.installation.as_deref(), side.build);
        let saved = keep_keys(&mut self.screens.state.shell, here, self.screens.state_path.as_deref(), save_shell_kept);
        match saved {
            Ok(()) => {
                self.announce_in_settings(Phrase::new(copy::REPLACE_KEPT), None);
                self.note_kept_badges();
            }
            Err(error) => {
                eprintln!("hexway: replacing the Windows taskbar could not be kept: {error}");
                self.bring_taskbar_back(WayBack::TurnedOff);
            }
        }
    }

    /// Give the Windows taskbar back as `way`. Turning it off and Reset all
    /// also forget the choice, held or not. A hold the restore guard already
    /// gave back, after a panic, has the taskbar shown once more and the tray
    /// let go, and leaves the app's own state to follow.
    pub(in crate::app::state) fn bring_taskbar_back(&mut self, way: WayBack) {
        self.stop_start_retry();
        if matches!(way, WayBack::TurnedOff | WayBack::ResetAll) {
            self.forget_kept_taskbar();
        }
        if way == WayBack::ResetAll {
            self.forget_win_keys();
        }
        let _giving_back = ShellWorkMark::begin();
        let holds = self.takeover.phase.holds();
        let by_guard = !HELD.holds();
        let back = bring_back(self, &HELD, holds, taskbar_state, way);
        // After the give-back's record write, so the guardian reads it.
        self.release_guardian();
        let Some(back) = back else {
            return;
        };
        trace_start("given back", || give_back_detail(way, back, by_guard));
        say_hold_tally();
        if by_guard || !back.recorded {
            self.expect_give_back();
        }
        self.close_takeover_chip();
        let side = &mut self.takeover;
        side.record_watch.stop();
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
        } else if matches!(way, WayBack::TrayLost | WayBack::Panic | WayBack::WindowsChanged(_)) {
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

    /// Tell on the run chip that apps open before the replacement may need a
    /// restart to show their badges, once, as the trial is kept.
    fn note_kept_badges(&mut self) {
        let line = Phrase::new(copy::REPLACE_KEPT_BADGES);
        self.runs.runner.note_line(line, None, LINE_SHOWN, Instant::now());
        self.after_runner_input(Vec::new());
    }
}
