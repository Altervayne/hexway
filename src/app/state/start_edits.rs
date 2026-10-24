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
    ArrangeRefusal, BackupPin, Edit, EditLabel, EditSaid, LayoutEdit, SettingsEffect, Step,
    StepDirection, StoreOperation, arrange_shown, effect_of, plan_step, resolve_start_layout,
};
use crate::locale::{PluralKey, TemplateKey, TextKey};
use crate::ui::{Landing, layout_notice_words};
use crate::ui::copy::{SENTENCES, edit_label, edit_said};
use crate::ui::settings_copy::edit_refusal_reason;

const STALE: TextKey = TextKey::new("start.refusal.stale");
const LOCKED: TextKey = TextKey::new("start.refusal.locked");
const LAST_PAGE: TextKey = TextKey::new("start.refusal.last_page");
const NO_ROOM: TextKey = TextKey::new("start.refusal.no_room");
const LAUNCHER_NO_ROOM: TextKey = TextKey::new("start.refusal.launcher_no_room");
const TOO_SMALL: TextKey = TextKey::new("start.refusal.too_small");
const NOT_CHANGED: TemplateKey<1> = TemplateKey::new("start.refusal.not_changed", ["reason"]);
const UNDID: TemplateKey<1> = TemplateKey::new("start.history.undid", ["step"]);
const REDID: TemplateKey<1> = TemplateKey::new("start.history.redid", ["step"]);
const KEPT: PluralKey<0> = PluralKey::new("start.history.kept", []);

impl AppState {
    /// Commit one layout edit Start asked for.
    pub(super) fn commit_layout_edit(&mut self, edit: LayoutEdit) {
        let held = self.held_ids();
        let apps = &self.apps;
        let arranged = arrange_shown(
            self.settings.session.store().start(),
            &self.settings.effective.launcher.entries,
            &edit,
            self.start.start.shown_rows(),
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
                    ArrangeRefusal::NoRoom => Some(NO_ROOM),
                    ArrangeRefusal::LauncherNoRoom => Some(LAUNCHER_NO_ROOM),
                    ArrangeRefusal::TooSmall => Some(TOO_SMALL),
                    ArrangeRefusal::NotAllowed => None,
                };
                let landing = Landing {
                    announcement: announcement.map(|key| self.catalog().text(key).to_owned()),
                    refusal: true,
                    ..Landing::default()
                };
                self.refresh_start_layout(landing);
                return;
            }
        };
        let landing = Landing {
            page: arrangement.page,
            focus: arrangement.focus,
            to_name: arrangement.to_name,
            to_name_tab: arrangement.to_name_tab,
            ..Landing::default()
        };
        let (operations, pin, label) = (arrangement.operations, arrangement.pin, arrangement.label);
        self.commit_start_step(operations, pin, label, &arrangement.announcement, landing);
    }

    /// Commit `operations` as one step of Start's history named `label`,
    /// weighed first for Start's reach, then hand Start its layout, landing as
    /// `landing` says, with what the step `said`.
    pub(super) fn commit_start_step(
        &mut self,
        operations: Vec<StoreOperation>,
        pin: Option<BackupPin>,
        label: EditLabel,
        said: &[EditSaid],
        landing: Landing,
    ) {
        if !self.leaves_start_alone(&operations) {
            self.refresh_start_layout(Landing::default());
            return;
        }
        let before = self.settings.session.store().start().clone();
        match self.settings.session.commit_operations(&operations, pin) {
            Ok(mut committed) => {
                let changes = std::mem::take(&mut committed.changes);
                if !changes.is_empty() {
                    self.start_history.record(Step { label, changes });
                }
                self.hand_to_writer(committed);
                self.carry_trust(&before);
                self.resolve_if_settings(&operations);
                self.refresh_start_layout(Landing {
                    announcement: edit_said(said, self.catalog()),
                    offers_redo: false,
                    ..landing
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
            let before = self.settings.session.store().start().clone();
            match self
                .settings
                .session
                .commit_operations(&plan.operations, None)
            {
                Ok(committed) => {
                    self.hand_to_writer(committed);
                    self.carry_trust(&before);
                    self.resolve_if_settings(&plan.operations);
                }
                Err(refused) => eprintln!("hexway: the {walk} was not made: {refused}"),
            }
        }
        self.refresh_start_layout(Landing {
            announcement: Some(announcement),
            offers_redo: undo,
            ..Landing::default()
        });
    }

    /// Carry out what a change from Start asks for (`effect_of`): Start's
    /// own keys resolve the settings again in place, so Start stays open and
    /// in edit mode while its chips follow the file; a change that could move
    /// a bar reconciles, which hides Start only when it must.
    pub(super) fn resolve_if_settings(&mut self, operations: &[StoreOperation]) {
        match effect_of(operations) {
            SettingsEffect::Nothing => {
                // A quick command shows in the settings and editor windows too.
                let command = |operation: &StoreOperation| {
                    operation.subject().get(..8).is_some_and(|class| class.eq_ignore_ascii_case("command."))
                };
                if operations.iter().any(command) {
                    self.refresh_settings_window();
                }
            }
            SettingsEffect::Icons => self.refresh_window_lists(),
            SettingsEffect::Resolve => {
                let screens = self.settings.screens.clone();
                self.refresh_settings(&screens);
                self.sync_hotkeys();
                self.refresh_settings_window();
                self.refresh_window_lists();
            }
            SettingsEffect::Reconcile => self.apply_settings_change(),
        }
    }

    /// Hand Start the layout the records make now, its commands and side
    /// panel as the settings hold them (the side it runs down too), and
    /// where to land.
    pub(super) fn refresh_start_layout(&mut self, landing: Landing) {
        let layout = resolve_start_layout(
            self.settings.session.store().start(),
            &self.settings.effective.launcher.entries,
        );
        let notice = layout.notice;
        if notice != self.start.layout_notice {
            self.start.layout_notice = notice;
            if let Some(words) = layout_notice_words(&notice) {
                self.announce_in_settings(words, None);
            }
        }
        let commands = self.command_content();
        self.push_account_view();
        let side = self.settings.effective.start_side;
        let start = &mut self.start.start;
        start.set_side(side);
        start.show_changes(layout, commands, landing, Instant::now());
        start.set_history(self.start_history.can_undo(), self.start_history.can_redo());
        if self.start.visible {
            self.start.handle.invalidate_all();
            self.arm_start_deadline(self.start.start.deadline());
            self.probe_new_command_paths();
        }
    }
}

impl AppState {
    /// Retry: hand the writer the changes a failed save left unsaved.
    pub(super) fn retry_start_save(&mut self) {
        let committed = self.settings.session.snapshot_unsaved();
        self.hand_to_writer(committed);
    }

    /// Turn Lock Start layout on or off, save it, and resolve the settings
    /// again so every edit reads the lock as it is now.
    pub(super) fn lock_start_layout(&mut self, locked: bool) {
        match self.settings.session.commit(&[Edit::LockLayout(locked)]) {
            Ok(committed) => {
                self.hand_to_writer(committed);
                self.resolve_if_settings(&[Edit::LockLayout(locked).operation()]);
            }
            Err(refused) => eprintln!("hexway: Lock Start layout was not saved: {refused}"),
        }
    }
}
