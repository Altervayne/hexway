//! Start's layout edits as committed steps: an edit is built against the
//! records and the `config.ini` launchers, committed to the settings session
//! as one step (saved through the writer's debounce), and recorded in Start's
//! own history, apart from the settings history. Undo and redo walk that
//! history with compare-and-set, saying what they kept because it changed
//! since. Start gets its new layout at once, and lands where the edit says. A
//! failed save is retried on request, and Lock Start layout is saved here too.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::AppState;
use crate::config::{
    ArrangeRefusal, Edit, LayoutEdit, Step, StepDirection, arrange, plan_step, resolve_start_layout,
};
use crate::ui::Landing;

impl AppState {
    /// Commit one layout edit Start asked for.
    pub(super) fn commit_layout_edit(&mut self, edit: LayoutEdit) {
        let held = self.start_history.held_ids();
        let apps = &self.apps;
        let arranged = arrange(
            self.settings.session.store().start(),
            &self.settings.effective.launcher.entries,
            &edit,
            &mut self.record_ids,
            &held,
            &|parsing_name| apps.app_name(parsing_name),
        );
        let arrangement = match arranged {
            Ok(arrangement) => arrangement,
            Err(refusal) => {
                let announcement = match refusal {
                    ArrangeRefusal::NothingChanged => None,
                    ArrangeRefusal::Stale => Some("Start changed meanwhile; nothing was moved."),
                    ArrangeRefusal::Locked => {
                        Some("That tile is defined in config.ini; it stays as it is.")
                    }
                    ArrangeRefusal::LastPage => Some("The last page cannot be deleted."),
                    ArrangeRefusal::NotAllowed => None,
                };
                let landing = Landing {
                    announcement: announcement.map(str::to_owned),
                    ..Landing::default()
                };
                self.refresh_start_layout(landing);
                return;
            }
        };
        match self
            .settings
            .session
            .commit_operations(&arrangement.operations, arrangement.pin)
        {
            Ok(mut committed) => {
                let changes = std::mem::take(&mut committed.changes);
                if !changes.is_empty() {
                    self.start_history.record(Step {
                        label: arrangement.label,
                        changes,
                    });
                }
                self.hand_to_writer(committed);
                self.refresh_start_layout(Landing {
                    page: arrangement.page,
                    focus: arrangement.focus,
                    made_folder: arrangement.made_folder,
                    announcement: arrangement.announcement,
                    offers_redo: false,
                });
            }
            Err(refused) => {
                eprintln!("hexway: the change to Start was not made: {refused}");
                self.refresh_start_layout(Landing {
                    announcement: Some(format!("Could not change Start: {refused}.")),
                    ..Landing::default()
                });
            }
        }
    }

    /// Undo (`undo`) or redo the newest step of Start's history.
    pub(super) fn walk_start_history(&mut self, undo: bool) {
        let step = if undo {
            self.start_history.take_undo()
        } else {
            self.start_history.take_redo()
        };
        let Some(step) = step else {
            return;
        };
        let direction = if undo {
            StepDirection::Undo
        } else {
            StepDirection::Redo
        };
        let plan = plan_step(&step, self.settings.session.store(), direction);
        let verb = if undo { "Undo" } else { "Redo" };
        let mut announcement = format!("{verb}: {}.", step.label);
        if undo {
            self.start_history.undone(step);
        } else {
            self.start_history.redone(step);
        }
        match plan.skipped {
            0 => {}
            1 => announcement.push_str(" 1 change kept: it was changed in settings.ini since."),
            count => announcement.push_str(&format!(
                " {count} changes kept: they were changed in settings.ini since."
            )),
        }
        if !plan.operations.is_empty() {
            match self
                .settings
                .session
                .commit_operations(&plan.operations, None)
            {
                Ok(committed) => self.hand_to_writer(committed),
                Err(refused) => eprintln!("hexway: the {verb} was not made: {refused}"),
            }
        }
        self.refresh_start_layout(Landing {
            announcement: Some(announcement),
            offers_redo: undo,
            ..Landing::default()
        });
    }

    /// Hand Start the layout the records make now, and where to land.
    pub(super) fn refresh_start_layout(&mut self, landing: Landing) {
        let layout = resolve_start_layout(
            self.settings.session.store().start(),
            &self.settings.effective.launcher.entries,
        );
        let start = &mut self.start.start;
        start.set_layout(layout, landing, Instant::now());
        start.set_history(self.start_history.can_undo(), self.start_history.can_redo());
        if self.start.visible {
            self.start.handle.invalidate_all();
            self.arm_start_deadline(self.start.start.deadline());
        }
    }
}

impl AppState {
    /// Retry: hand the writer the changes a failed save left unsaved.
    pub(super) fn retry_start_save(&mut self) {
        let committed = self.settings.session.snapshot_unsaved();
        self.hand_to_writer(committed);
    }

    /// Turn Lock Start layout on or off, and save it. Only Start reads it, so
    /// the bars stay as they are.
    pub(super) fn lock_start_layout(&mut self, locked: bool) {
        match self.settings.session.commit(&[Edit::LockLayout(locked)]) {
            Ok(committed) => self.hand_to_writer(committed),
            Err(refused) => eprintln!("hexway: Lock Start layout was not saved: {refused}"),
        }
    }
}
