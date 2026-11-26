//! Handing `config.ini` over. Its settings and launcher tiles are copied into
//! `settings.ini` as one step of the settings history, after a check that the
//! result looks the same without `config.ini`; nothing is written when it
//! would not. Only once that step is saved is `config.ini` renamed, on the
//! `setup-io` worker, to `config.before-handover.ini` or, when that name is
//! taken, a dated one, never replacing a file, and only while it still holds
//! what was checked. A rename that fails walks the step back. Undo renames
//! the file back first, and walks the step only once it has; Redo checks
//! again that the result looks the same before it renames. A launcher a
//! handover already copied (one whose rename never ran) is not copied twice.

// -- Std Imports --
use std::path::PathBuf;

// -- Crate Imports --
use super::super::AppState;
use super::super::live_settings::resolve_live;
use super::setup_io::SetupIoJob;
use crate::config::{
    BackupPin, ConfigFile, HandoverRefusal, Step, StepDirection, default_config_path, left_behind,
    plan_handover, plan_step, resolve_start_layout, same_settings, same_start,
};
use crate::ui::HandoverFacts;
use crate::ui::copy::Phrase;
use crate::ui::settings_copy as copy;

/// The handover's step, and where its renames stand.
#[derive(Debug, Default)]
pub(in crate::app::state) struct HandoverState {
    /// The step the last handover is, and the launcher tiles it rewrote.
    pub(super) step: Option<(u64, Vec<String>)>,
    /// The revision whose save lets the rename run.
    pub(super) pending: Option<u64>,
    /// The name `config.ini` took, while the step stands.
    pub(super) renamed: Option<PathBuf>,
    /// A rename handed to the worker and not yet back.
    pub(super) moving: bool,
    /// The bytes of `config.ini` the last look-the-same check read: the
    /// rename runs only while the file still holds exactly these.
    pub(super) checked: Option<Vec<u8>>,
    /// An Undo asked for while a rename was on its way, run once it lands.
    pub(super) undo_waiting: bool,
    /// The step changed nothing, so only the rename ran: no Undo to offer.
    pub(super) rename_only: bool,
}

impl HandoverState {
    /// An Undo of the handover's step: while a rename is on its way it
    /// waits for it, which this answers.
    pub(super) fn undo_waits(&mut self) -> bool {
        if self.moving {
            self.undo_waiting = true;
        }
        self.moving
    }

    /// The rename aside landed: whether an Undo asked meanwhile runs now.
    pub(super) fn aside_landed(&mut self) -> bool {
        self.moving = false;
        std::mem::take(&mut self.undo_waiting)
    }

    /// The rename back landed, `back` when it renamed: the Undo it served
    /// is done with, so nothing waits any longer.
    pub(super) fn back_landed(&mut self, back: bool) {
        self.moving = false;
        self.undo_waiting = false;
        if back {
            self.renamed = None;
        }
    }
}

impl AppState {
    /// Hand `config.ini` over, after its inline confirm.
    pub(in crate::app::state) fn hand_over(&mut self) {
        if self.settings_app.handover.moving {
            return;
        }
        let held = self.held_ids();
        let store = self.settings.session.store();
        let config_file = &self.settings.config_file;
        let locks = self.settings.effective.locks().to_vec();
        let planned = plan_handover(store, config_file, &locks, &mut self.record_ids, &held);
        let handover = match planned {
            Ok(handover) => handover,
            Err(HandoverRefusal::ScreenSections) => {
                self.announce_in_settings(Phrase::new(copy::HANDOVER_SCREENS), None);
                return;
            }
            Err(HandoverRefusal::NothingToHand) => return,
        };
        if !self.looks_the_same(&handover.operations, &handover.already) {
            self.announce_in_settings(Phrase::new(copy::HANDOVER_NOT_SAME), None);
            return;
        }
        let checked = self.settings.config_file_bytes.clone();
        let unchanged = store
            .with_operations(&handover.operations)
            .is_ok_and(|(after, _)| after.line_texts() == store.line_texts());
        if unchanged {
            // A handover whose rename never ran: everything is copied
            // already, so only the rename is left.
            let state = &mut self.settings_app.handover;
            state.step = None;
            state.renamed = None;
            state.checked = checked;
            state.rename_only = true;
            self.rename_aside();
            return;
        }
        let revision = self.settings.session.next_revision();
        let label = Phrase::new(copy::STEP_HANDOVER);
        let pin = Some(BackupPin::BeforeHandover);
        let Some(serial) = self.commit_settings_change(label, handover.operations, None, pin)
        else {
            return;
        };
        let step = self.settings_app.history.id_of(serial).unwrap_or(serial);
        let state = &mut self.settings_app.handover;
        state.step = Some((step, handover.tiles));
        state.pending = Some(revision);
        state.renamed = None;
        state.checked = checked;
        state.rename_only = false;
    }

    /// What a handover would move, for its row; `None` with no `config.ini`
    /// or nothing in it to move.
    pub(in crate::app::state) fn handover_facts(&self) -> Option<HandoverFacts> {
        let bytes = self.settings.config_file_bytes.as_ref()?;
        let config_file = &self.settings.config_file;
        let facts = HandoverFacts {
            settings: self.settings.effective.locks().len(),
            launchers: config_file.launcher.entries.len(),
            screens: !config_file.screens.is_empty(),
            stays: left_behind(bytes),
        };
        (facts.settings + facts.launchers > 0 || facts.screens).then_some(facts)
    }

    /// Whether `operations`, with `config.ini` gone, leave the settings and
    /// Start as they are now; the launchers in `already` were handed over
    /// before, so their locked tiles count as nothing.
    fn looks_the_same(
        &self,
        operations: &[crate::config::StoreOperation],
        already: &[String],
    ) -> bool {
        let store = self.settings.session.store();
        let Ok((after, _)) = store.with_operations(operations) else {
            return false;
        };
        let none = ConfigFile::default();
        let hotkey_held = self.start_hotkey_held();
        let main = self.main_screen.as_ref();
        let facts = (hotkey_held, self.settings.status_net, self.settings.system_uses_light);
        let resolved = resolve_live(&none, &after, &self.settings.screens, main, facts);
        let launchers = &self.settings.config_file.launcher.entries;
        let left: Vec<_> = launchers
            .iter()
            .filter(|launcher| !already.contains(&launcher.section_name.to_ascii_lowercase()))
            .cloned()
            .collect();
        let before_start = resolve_start_layout(store.start(), launchers);
        let after_start = resolve_start_layout(after.start(), &[]);
        same_settings(&self.settings.effective, &resolved.settings)
            && same_start(&before_start, &left, &after_start)
    }

    /// A save landed: a handover waiting for it renames `config.ini` now, if
    /// its step still stands done; a step a refused Redo left undone renames
    /// nothing.
    pub(in crate::app::state) fn after_save(&mut self, revision: u64) {
        let state = &mut self.settings_app.handover;
        if state.pending.is_none_or(|owed| revision < owed) {
            return;
        }
        state.pending = None;
        let Some((step, _)) = state.step.clone() else {
            return;
        };
        let done = self
            .settings_app
            .history
            .step_with_id(step)
            .is_some_and(|(_, done)| done);
        if done {
            self.rename_aside();
        }
    }

    /// Whether the history step `id`, `step`, may be walked now. Undoing the
    /// handover first hands the rename back to the worker and walks nothing;
    /// its outcome walks the step. Redoing it checks again that the result
    /// looks the same, then renames once the step is saved.
    pub(in crate::app::state) fn handover_lets_walk(
        &mut self,
        id: u64,
        undo: bool,
        step: &Step<Phrase>,
    ) -> bool {
        let state = &self.settings_app.handover;
        if state.step.as_ref().is_none_or(|(held, _)| *held != id) {
            return true;
        }
        if state.moving {
            // The rename on its way lands first; an Undo then runs, said so.
            if undo && self.settings_app.handover.undo_waits() {
                self.announce_in_settings(Phrase::new(copy::HANDOVER_UNDO_WAITS), None);
            }
            return false;
        }
        if !undo {
            let store = self.settings.session.store();
            let plan = plan_step(step, store, StepDirection::Redo);
            let same = self.settings.config_file_bytes.is_some()
                && self.looks_the_same(&plan.operations, &[]);
            if !same {
                self.announce_in_settings(Phrase::new(copy::HANDOVER_NOT_SAME), None);
                return false;
            }
            let state = &mut self.settings_app.handover;
            state.checked = self.settings.config_file_bytes.clone();
            state.pending = Some(self.settings.session.next_revision());
            return true;
        }
        let renamed = state.renamed.clone();
        self.settings_app.handover.pending = None;
        let (Some(from), Some(to)) = (renamed, default_config_path()) else {
            return true;
        };
        if self.run_setup_io(SetupIoJob::HandBack { from, to }) {
            self.settings_app.handover.moving = true;
        } else {
            self.announce_in_settings(Phrase::new(copy::HANDOVER_BACK_FAILED), None);
        }
        false
    }

    /// Take the step `id` back out of the history and walk it back, as if
    /// it had never been made.
    pub(super) fn take_step_back(&mut self, id: u64) {
        let Some(step) = self.settings_app.history.take_with_id(id) else {
            return;
        };
        let store = self.settings.session.store();
        let plan = plan_step(&step, store, StepDirection::Undo);
        if plan.operations.is_empty() {
            return;
        }
        match self
            .settings
            .session
            .commit_operations(&plan.operations, None)
        {
            Ok(committed) => self.hand_to_writer(committed),
            Err(refused) => eprintln!("hexway: the handover could not be taken back: {refused}"),
        }
        self.apply_settings_change();
        self.refresh_settings_window();
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::HandoverState;

    #[test]
    fn an_undo_that_waited_for_a_rename_back_never_runs_again_later() {
        let mut state = HandoverState {
            renamed: Some("config.before-handover.ini".into()),
            moving: true,
            ..HandoverState::default()
        };
        assert!(
            state.undo_waits(),
            "a second Undo waits for the rename back"
        );
        state.back_landed(true);
        assert_eq!(state.renamed, None);
        state.moving = true;
        assert!(!state.aside_landed(), "a later Redo's rename runs no Undo");
    }

    #[test]
    fn an_undo_asked_during_the_rename_aside_runs_once_it_lands() {
        let mut state = HandoverState {
            moving: true,
            ..HandoverState::default()
        };
        assert!(state.undo_waits());
        assert!(state.aside_landed());
        assert!(!state.aside_landed());
        assert!(
            !state.undo_waits(),
            "nothing on its way: the Undo walks at once"
        );
    }
}
