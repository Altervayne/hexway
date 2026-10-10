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
use crate::locale::{PluralKey, TemplateKey, TextKey};
use crate::ui::Landing;
use crate::ui::copy::{SENTENCES, edit_label, edit_said};
use crate::ui::settings_copy::edit_refusal_reason;

const STALE: TextKey = TextKey::new("start.refusal.stale");
const LOCKED: TextKey = TextKey::new("start.refusal.locked");
const LAST_PAGE: TextKey = TextKey::new("start.refusal.last_page");
const NOT_CHANGED: TemplateKey<1> = TemplateKey::new("start.refusal.not_changed", ["reason"]);
const UNDID: TemplateKey<1> = TemplateKey::new("start.history.undid", ["step"]);
const REDID: TemplateKey<1> = TemplateKey::new("start.history.redid", ["step"]);
const KEPT: PluralKey<0> = PluralKey::new("start.history.kept", []);

impl AppState {
    /// Commit one layout edit Start asked for.
    pub(super) fn commit_layout_edit(&mut self, edit: LayoutEdit) {
        let held = self.held_ids();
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
                    ArrangeRefusal::Stale => Some(STALE),
                    ArrangeRefusal::Locked => Some(LOCKED),
                    ArrangeRefusal::LastPage => Some(LAST_PAGE),
                    ArrangeRefusal::NotAllowed => None,
                };
                let landing = Landing {
                    announcement: announcement.map(|key| self.catalog().text(key).to_owned()),
                    ..Landing::default()
                };
                self.refresh_start_layout(landing);
                return;
            }
        };
        if !self.leaves_start_alone(&arrangement.operations) {
            self.refresh_start_layout(Landing::default());
            return;
        }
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
                    announcement: edit_said(&arrangement.announcement, self.catalog()),
                    offers_redo: false,
                });
            }
            Err(refused) => {
                eprintln!("hexway: the change to Start was not made: {refused}");
                let catalog = self.catalog();
                let reason = edit_refusal_reason(&refused).render(catalog);
                self.refresh_start_layout(Landing {
                    announcement: Some(catalog.fill(NOT_CHANGED, [&reason])),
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
        let walk = if undo { "undo" } else { "redo" };
        let catalog = self.catalog();
        let walked = if undo { UNDID } else { REDID };
        let mut announcement = catalog.fill(walked, [&edit_label(&step.label, catalog)]);
        if undo {
            self.start_history.undone(step);
        } else {
            self.start_history.redone(step);
        }
        if plan.skipped > 0 {
            let kept = catalog.count(KEPT, plan.skipped, []);
            announcement = catalog.fill(SENTENCES, [&announcement, &kept]);
        }
        if !plan.operations.is_empty() && self.leaves_start_alone(&plan.operations) {
            match self
                .settings
                .session
                .commit_operations(&plan.operations, None)
            {
                Ok(committed) => self.hand_to_writer(committed),
                Err(refused) => eprintln!("hexway: the {walk} was not made: {refused}"),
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
