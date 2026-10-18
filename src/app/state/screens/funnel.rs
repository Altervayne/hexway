//! The one place every settings change is weighed for what it does to
//! Start's reach before it applies: applied, applied on trial (see `guard`)
//! when it would leave only the hotkey, or refused when it would leave no
//! way to Start at all, or while a change waits to be kept, when it would
//! strand Start even with that change walked back. Changes the bar and
//! Start make are weighed too, and refused rather than put on trial.

// -- Std Imports --
use std::time::Duration;

// -- Crate Imports --
use super::super::AppState;
use super::super::timers::KEEP_REVERT_TIMER;
use super::start_reach::{GuardMark, ReachModel, Verdict, walk_back_of};
use crate::config::{Applied, BackupPin, DockEdge, SettingsStore, StartNet, StoreOperation};
use crate::platform::windows_taskbar_edges;
use crate::ui::StepRow;
use crate::ui::copy::Phrase;
use crate::ui::screen_number;
use crate::ui::settings_copy as copy;

impl AppState {
    /// Whether a Start hotkey reaches Start: registered, or still being
    /// tried at startup.
    pub(in crate::app::state) fn start_hotkey_held(&self) -> bool {
        self.hotkey.is_some() || self.hotkey_failures_quiet()
    }

    /// Say what the net did, once each time it changes: the bar it showed
    /// so Start stays reachable, or that only the hotkey reaches Start, unless
    /// the person kept that or a change waits.
    pub(in crate::app::state) fn say_start_net(&mut self, before: StartNet) {
        let net = self.settings.net;
        if net == before {
            return;
        }
        let line = match net {
            StartNet::Clear => {
                self.screens.reach_accepted = false;
                return;
            }
            StartNet::ShowedMain(index) => {
                let device = self
                    .settings
                    .screens
                    .get(index)
                    .map(|screen| screen.monitor.device_name.clone())
                    .unwrap_or_default();
                let number = screen_number(&device, index + 1);
                eprintln!("hexway: showing the bar on display {number} so Start stays reachable");
                Phrase::new(copy::NET_SHOWED).with("number", number.to_string())
            }
            StartNet::ShowedStatus(index) => {
                let device = self.settings.screens.get(index).map(|screen| screen.monitor.device_name.clone()).unwrap_or_default();
                let number = screen_number(&device, index + 1);
                eprintln!("hexway: showing the bar on display {number} so the tray, quick settings and the clock stay reachable");
                Phrase::new(copy::NET_STATUS_SHOWED).with("number", number.to_string())
            }
            StartNet::HotkeyOnly => {
                if self.screens.guard.is_some() || self.screens.reach_accepted {
                    return;
                }
                eprintln!(
                    "hexway: no bar shows a Start button you can reach; only the hotkey does"
                );
                Phrase::new(copy::NET_HOTKEY_ONLY)
            }
        };
        self.announce_in_settings(line, None);
    }

    /// What becomes of `operations` made on `store` now.
    pub(in crate::app::state) fn weigh(
        &self,
        store: &SettingsStore,
        operations: &[StoreOperation],
    ) -> Verdict {
        match Applied::of(store, operations) {
            Ok(applied) => self.weigh_applied(store, &applied, operations),
            Err(_) => Verdict::Apply,
        }
    }

    /// What becomes of `operations`, already `applied` to `store`.
    fn weigh_applied(
        &self,
        store: &SettingsStore,
        applied: &Applied,
        operations: &[StoreOperation],
    ) -> Verdict {
        let taskbars: Vec<Vec<DockEdge>> = self
            .settings
            .screens
            .iter()
            .map(|screen| windows_taskbar_edges(screen.monitor.bounds))
            .collect();
        let model = ReachModel {
            config_file: &self.settings.config_file,
            screens: &self.settings.screens,
            main: self.main_screen.as_ref(),
            taskbar_edges: &taskbars,
            hotkey_held: self.hotkey.is_some(),
            status_net: self.settings.status_net,
        };
        let walk_back = self
            .screens
            .guard
            .as_ref()
            .map(|guard| walk_back_of(&guard.step, guard.mark, store));
        model.verdict_of(store, applied, operations, walk_back.as_deref())
    }

    /// Whether `operations`, made by the bar or Start rather than the
    /// settings window, leave Start's reach alone. Such a change has no trial
    /// of its own, so one that would not is refused.
    pub(in crate::app::state) fn leaves_start_alone(&self, operations: &[StoreOperation]) -> bool {
        let leaves = self.weigh(self.settings.session.store(), operations) == Verdict::Apply;
        if !leaves {
            eprintln!("hexway: a change was not made: it would leave Start out of reach");
        }
        leaves
    }

    /// Commit a change as one settings step, weighed first: applied, applied
    /// on trial, or refused with the reason said. `device` names the screen
    /// whose bar a trial's chip floats by. Returns the step's serial.
    pub(in crate::app::state) fn commit_checked(
        &mut self,
        label: Phrase,
        operations: Vec<StoreOperation>,
        coalesce: Option<StepRow>,
        pin: Option<BackupPin>,
        device: Option<&str>,
    ) -> Option<u64> {
        // Applied once: weighed on that, and committed as it is.
        let store = self.settings.session.store();
        let applied = self.settings.session.apply(&operations).ok();
        let verdict = match &applied {
            Some(applied) => self.weigh_applied(store, applied, &operations),
            None => Verdict::Apply,
        };
        if matches!(verdict, Verdict::Apply | Verdict::Guard) {
            self.language.follow_choice(&operations);
        }
        match verdict {
            Verdict::Apply => self.commit_step(label, operations, coalesce, (pin, applied)),
            Verdict::Guard => {
                if !self.start_countdown() {
                    self.refuse_change(Verdict::Guard);
                    return None;
                }
                self.screens.guard_pending = true;
                let serial = self.commit_step(label.clone(), operations, None, (pin, applied));
                self.screens.guard_pending = false;
                let history = &self.settings_app.history;
                let id = serial.and_then(|serial| history.id_of(serial));
                let step = id
                    .and_then(|id| history.step_with_id(id))
                    .map(|(step, _)| step.clone());
                match (id, step) {
                    (Some(id), Some(step)) => {
                        self.start_guard(GuardMark { id, forward: true }, step, device);
                    }
                    _ => self.write_without_trial(),
                }
                serial
            }
            refused => {
                self.refuse_change(refused);
                None
            }
        }
    }

    /// Say why a change was not made.
    pub(in crate::app::state) fn refuse_change(&mut self, verdict: Verdict) {
        let reason = match verdict {
            Verdict::RefuseUntilKept => copy::KEEP_FIRST,
            Verdict::RefuseNowhere => copy::START_UNREACHABLE,
            Verdict::RefuseStatus => copy::STATUS_NET_REFUSED,
            Verdict::Guard | Verdict::Apply => copy::GUARD_IMPOSSIBLE,
        };
        self.announce_in_settings(Phrase::new(reason), None);
    }

    /// Start the countdown's tick. Returns whether it runs.
    pub(in crate::app::state) fn start_countdown(&mut self) -> bool {
        self.host
            .handle()
            .start_interval_timer(KEEP_REVERT_TIMER, Duration::from_secs(1))
            .is_ok()
    }

    /// A change meant for trial could not be recorded, so nothing could walk
    /// it back: the file receives it as it is.
    fn write_without_trial(&mut self) {
        self.host.handle().stop_timer(KEEP_REVERT_TIMER);
        let committed = self.settings.session.snapshot_now();
        self.hand_to_writer(committed);
    }
}
