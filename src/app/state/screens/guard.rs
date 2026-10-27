//! Keep or revert: a change that would leave Start harder to reach (see
//! `funnel`) applies at once and waits 15 s to be kept, said on the settings
//! window's status line and on a chip by the bar it affects; nothing kept,
//! it walks back alone, whatever else changed meanwhile. While it waits, the
//! file only ever receives the settings with it walked back, so a crash or a
//! quit never keeps it. The change is known by its step's id, so an undo and
//! a redo never lose it: undoing it ends the wait, and redoing it is weighed
//! again.

// -- Crate Imports --
use super::super::AppState;
use super::super::timers::KEEP_REVERT_TIMER;
use super::notice_window::NoticeWindow;
use super::start_reach::{GuardMark, walk_back_of};
use crate::config::{Committed, Step};
use crate::ui::copy::Phrase;
use crate::ui::settings_copy as copy;

/// How long a change waits to be kept.
const WAITS: u32 = 15;

/// A change on trial.
pub(in crate::app::state) struct Guard {
    pub(super) mark: GuardMark,
    /// Its step as it was applied, which walks it back.
    pub(super) step: Step<Phrase>,
    pub(super) label: Phrase,
    pub(super) seconds_left: u32,
    /// The screen whose bar the chip floats by, which stays out meanwhile.
    pub(super) device: Option<String>,
    pub(super) chip: Option<NoticeWindow>,
}

impl AppState {
    /// Put the change `mark`, its `step` just applied, on trial: the file
    /// receives the settings with it walked back, and its chip shows by the
    /// bar of `device`, else the main bar, which stays out meanwhile.
    pub(in crate::app::state) fn start_guard(
        &mut self,
        mark: GuardMark,
        step: Step<Phrase>,
        device: Option<&str>,
    ) {
        let device = device
            .map(str::to_owned)
            .or_else(|| self.screen_of_step(&step))
            .or_else(|| {
                self.bars
                    .iter()
                    .find(|bar| bar.spec.is_main)
                    .map(|bar| bar.monitor_device_name.clone())
            });
        self.screens.guard = Some(Guard {
            mark,
            label: step.label.clone(),
            step,
            seconds_left: WAITS,
            device: device.clone(),
            chip: None,
        });
        self.send_trial();
        let index = device.and_then(|device| {
            self.bars
                .iter()
                .position(|bar| bar.monitor_device_name.eq_ignore_ascii_case(&device))
        });
        if let Some(index) = index {
            self.show_popped(index);
        }
        self.show_guard();
        self.follow_pop_out_line();
    }

    /// The screen the change `step` concerns: the one whose bar record it
    /// touches, while that record is in the file and its screen connected.
    fn screen_of_step(&self, step: &Step<Phrase>) -> Option<String> {
        let store = self.settings.session.store();
        step.changes
            .iter()
            .filter_map(|change| change.section().strip_prefix("bar."))
            .find_map(|id| {
                let bar = store.bars().iter().find(|bar| bar.id.eq_ignore_ascii_case(id))?;
                self.settings
                    .screens
                    .iter()
                    .find(|screen| screen.record.as_deref() == Some(bar.screen.as_str()))
                    .map(|screen| screen.monitor.device_name.clone())
            })
    }

    /// Keep the change on trial: the file receives it now.
    pub(in crate::app::state) fn keep_guarded(&mut self) {
        let Some(guard) = self.end_guard() else {
            return;
        };
        let committed = self.settings.session.snapshot_now();
        self.hand_to_writer(committed);
        self.screens.reach_accepted = true;
        let line = Phrase::new(copy::KEPT).with_phrase("step", guard.label);
        self.announce_in_settings(line, None);
    }

    /// Walk the change on trial back, alone: changes made since stay. It is
    /// said only when something was walked back.
    pub(in crate::app::state) fn revert_guarded(&mut self) {
        let Some(guard) = self.end_guard() else {
            return;
        };
        let store = self.settings.session.store();
        let walk_back = walk_back_of(&guard.step, guard.mark, store);
        self.settings_app.history.take_with_id(guard.mark.id);
        let reverted = !walk_back.is_empty()
            && match self.settings.session.commit_operations(&walk_back, None) {
                Ok(committed) => {
                    self.hand_to_writer(committed);
                    true
                }
                Err(refused) => {
                    eprintln!("hexway: a change could not be reverted: {refused}");
                    false
                }
            };
        if !reverted {
            let committed = self.settings.session.snapshot_now();
            self.hand_to_writer(committed);
            self.refresh_settings_window();
            return;
        }
        self.apply_settings_change();
        let line = Phrase::new(copy::REVERTED).with_phrase("step", guard.label);
        self.announce_in_settings(line, None);
        self.refresh_settings_window();
    }

    /// A second of the countdown passed.
    pub(in crate::app::state) fn on_guard_timer(&mut self) {
        let Some(guard) = self.screens.guard.as_mut() else {
            self.host.handle().stop_timer(KEEP_REVERT_TIMER);
            return;
        };
        guard.seconds_left = guard.seconds_left.saturating_sub(1);
        if guard.seconds_left == 0 {
            self.revert_guarded();
        } else {
            self.show_guard();
        }
    }

    /// The trial ends: its countdown stops, its chip goes, and the bar it held
    /// may hide.
    pub(in crate::app::state) fn end_guard(&mut self) -> Option<Guard> {
        let mut guard = self.screens.guard.take()?;
        let chip = guard.chip.take();
        self.let_notice_go(chip);
        self.host.handle().stop_timer(KEEP_REVERT_TIMER);
        if let Some(instance) = self.settings_app.instance.as_mut() {
            instance.view.set_guard(None);
            instance.handle.invalidate_all();
        }
        self.release_pop_holds();
        Some(guard)
    }

    /// Hand the writer the settings with the change on trial walked back.
    pub(in crate::app::state) fn send_trial(&mut self) {
        let Some(guard) = self.screens.guard.as_ref() else {
            return;
        };
        let store = self.settings.session.store();
        let walk_back = walk_back_of(&guard.step, guard.mark, store);
        let committed = self.settings.session.trial_snapshot(&walk_back);
        if let (Some(snapshot), Some(writer)) = (committed.snapshot, &self.workers.settings_writer)
        {
            writer.save(snapshot);
        }
    }

    /// Whether `committed` waits for a change on trial: its snapshot then
    /// never reaches the file, and the trial's goes instead.
    pub(in crate::app::state) fn withheld_for_trial(&mut self, committed: &Committed) -> bool {
        if self.screens.guard_pending {
            return true;
        }
        if self.screens.guard.is_none() || committed.snapshot.is_none() {
            return false;
        }
        self.send_trial();
        true
    }
}
