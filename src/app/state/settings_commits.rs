//! Changes made in the settings window, as steps of its own history. A change
//! commits as one step and applies live; a change to the same row within a
//! moment joins the step before it, so a burst of clicks is one Undo. Undo
//! and Redo walk the history with compare-and-set: a key changed since by
//! hand, by Start or by the bar is skipped and said, never clobbered. A step
//! the history cannot hold is said too, rather than silently lost. Every
//! change and every walk is weighed for what it does to Start's reach first
//! (see `screens::guard`). Each step touches one file: this history is
//! `settings.ini`'s, and Hexpick's file has one of its own.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::AppState;
use super::hexpick_files::SettingsFile;
use super::settings_window::{LastStep, joins};
use crate::config::{Amended, Applied, BackupPin, History, Step, StoreOperation};
use crate::ui::StepRow;
use crate::ui::copy::Phrase;
use crate::ui::settings_copy::{self as copy, edit_refusal_reason};

impl AppState {
    /// Commit a change named `label`, weighed first for what it does to
    /// Start's reach (see `screens::guard`). Returns the serial of the step
    /// the change is part of, or `None` when it was refused, too large to
    /// undo, or changed nothing.
    pub(super) fn commit_settings_change(
        &mut self,
        label: Phrase,
        operations: Vec<StoreOperation>,
        coalesce: Option<StepRow>,
        pin: Option<BackupPin>,
    ) -> Option<u64> {
        self.commit_checked(label, operations, coalesce, pin, None)
    }

    /// Commit a change named `label`, apply it, and record it as a step of
    /// the settings history, joining the step before it when the `coalesce`
    /// row changed a moment ago. Any older status line loses its Undo, which
    /// would walk back something else now. Returns as `commit_settings_change`.
    pub(super) fn commit_step(
        &mut self,
        label: Phrase,
        operations: Vec<StoreOperation>,
        coalesce: Option<StepRow>,
        (pin, applied): (Option<BackupPin>, Option<Applied>),
    ) -> Option<u64> {
        let now = Instant::now();
        self.settings_app.drop_status_actions();
        let newest = self.settings_app.history.newest_serial();
        let last = self.settings_app.last_step.as_ref();
        let joined = coalesce.and_then(|row| joins(last, row, now, newest));
        let before = self.settings.session.store().start().clone();
        let session = &mut self.settings.session;
        let mut committed = match session.commit_applied(&operations, applied, pin) {
            Ok(committed) => committed,
            Err(refused) => {
                let line = Phrase::new(copy::NOT_CHANGED)
                    .with_phrase("reason", edit_refusal_reason(&refused));
                self.announce_in_settings(line, None);
                return None;
            }
        };
        let changes = std::mem::take(&mut committed.changes);
        self.hand_to_writer(committed);
        self.carry_trust(&before);
        let mut recorded = None;
        if !changes.is_empty() {
            let history = &mut self.settings_app.history;
            let order = &mut self.settings_app.hexpick.order;
            let step = Step {
                label: label.clone(),
                changes,
            };
            let too_large = match joined {
                Some(serial) => match history.amend_newest(serial, step) {
                    Amended::Kept(serial) => {
                        recorded = Some(serial);
                        false
                    }
                    Amended::TooLarge => {
                        order.taken_off(SettingsFile::Hexway);
                        true
                    }
                    Amended::Emptied => {
                        order.taken_off(SettingsFile::Hexway);
                        false
                    }
                    Amended::NotNewest => false,
                },
                None => {
                    let fits = History::fits(&step);
                    recorded = history.record(step);
                    if let (Some(_), Some(id)) = (recorded, history.newest_undo_id()) {
                        order.recorded(SettingsFile::Hexway, id);
                    }
                    !fits
                }
            };
            self.settings_app.last_step = recorded.zip(coalesce).map(|(serial, row)| LastStep {
                row,
                at: now,
                serial,
            });
            if too_large {
                let line = Phrase::new(copy::TOO_LARGE_TO_UNDO).with_phrase("step", label);
                self.announce_in_settings(line, None);
            }
        }
        self.apply_settings_change();
        self.refresh_settings_window();
        recorded
    }

    /// Undo (`undo`) or redo the newest step of the settings history.
    pub(super) fn walk_settings_history(&mut self, undo: bool) {
        let history = &mut self.settings_app.history;
        let before = history.counts();
        let (id, step) = if undo {
            (history.newest_undo_id(), history.take_undo())
        } else {
            (history.newest_redo_id(), history.take_redo())
        };
        if let (Some(id), Some(step)) = (id, step) {
            self.walk_settings_step(step, id, undo);
        }
        self.note_walk(SettingsFile::Hexway, before, undo);
    }

    /// The status line's Undo: walk back the step numbered `serial`, only
    /// while it is still the newest, so a change made since is never undone
    /// in its place.
    pub(super) fn undo_settings_step(&mut self, serial: u64) {
        let before = self.settings_app.history.counts();
        let id = self.settings_app.history.id_of(serial);
        match (id, self.settings_app.history.take_undo_of(serial)) {
            (Some(id), Some(step)) => self.walk_settings_step(step, id, true),
            _ => self.announce_in_settings(Phrase::new(copy::NOT_UNDONE_CHANGED_SINCE), None),
        }
        self.note_walk(SettingsFile::Hexway, before, true);
    }

    /// Say `words` on the status line of the window acting.
    pub(super) fn announce_in_settings(&mut self, words: Phrase, undo: Option<u64>) {
        if let Some(instance) = self.settings_app.acting_mut() {
            instance.view.announce(words, undo, Instant::now());
            instance.handle.invalidate_all();
        }
    }
}
