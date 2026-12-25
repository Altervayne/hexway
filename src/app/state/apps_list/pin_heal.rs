//! Healing the stored pins, tiles and ring items (`plan_pin_heal`) once a
//! session, on the first complete list of the installed apps, and within a
//! setup import, whose own step it joins (`heal_within`). Only a session that can save plans anything: a file that failed to
//! load, holds undecodable lines or a newer schema, or is read-only is left as
//! it is, and the next session tries again. A save point is pinned first
//! (`before-migration`) and the step is on no history, the save point being
//! the way back. Each rewritten record keeps the trust it had, and the run
//! chip says how many were updated.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::super::AppState;
use super::super::run_chip::LINE_SHOWN_FOR;
use crate::app::windows::pin_heal::{TrustEntry, heal_within, plan_pin_heal};
use crate::config::{BackupPin, StoreOperation, resolve_start_layout};
use crate::ui::Landing;
use crate::ui::copy::{PINS_UPDATED, Phrase};

impl AppState {
    /// A complete list landed: heal, when it is the session's first.
    pub(in crate::app::state) fn heal_pins_on_first_list(&mut self) {
        if first_of_session(&mut self.apps.pins_healed) {
            self.heal_stored_pins();
        }
    }

    /// Add the healing of what `operations` bring to them, so one undo takes
    /// both back, once a complete list is there; the first list heals it
    /// otherwise. Returns the trust the healing carries once they committed.
    pub(in crate::app::state) fn heal_within(&mut self, operations: &mut Vec<StoreOperation>) -> Vec<(TrustEntry, TrustEntry)> {
        let held = self.held_ids();
        heal_within(
            (self.settings.session.store(), operations),
            &self.settings.effective.launcher.entries,
            (&self.windows.lookup, self.apps.is_known()),
            (&mut self.record_ids, &held),
        )
    }

    /// Point every stored pin, tile and ring item of a program an installed
    /// app runs at that app, as one non-undoable step.
    fn heal_stored_pins(&mut self) {
        let can_save = self.settings.session.save_refusal().is_none()
            && self.settings.writer_refusal.is_none()
            && !self.settings_file_read_only();
        if !heal_runs(self.apps.is_known(), can_save) {
            if self.apps.is_known() {
                eprintln!("hexway: stored pins were not updated: settings.ini cannot be saved now");
            }
            return;
        }
        let held = self.held_ids();
        let store = self.settings.session.store();
        let layout = resolve_start_layout(store.start(), &self.settings.effective.launcher.entries);
        let heal = plan_pin_heal(store, &layout, (&self.windows.lookup, true), (&mut self.record_ids, &held));
        if heal.launchers > 0 {
            eprintln!(
                "hexway: {} config.ini launchers run a program an installed app runs; point them at the app by hand",
                heal.launchers
            );
        }
        if heal.operations.is_empty() || !self.leaves_start_alone(&heal.operations) {
            return;
        }
        let pin = Some(BackupPin::BeforeMigration);
        match self.settings.session.commit_operations(&heal.operations, pin) {
            Ok(committed) => self.hand_to_writer(committed),
            Err(refused) => {
                eprintln!("hexway: stored pins were not updated: {refused}");
                return;
            }
        }
        self.carry_healed_trust(&heal.trust);
        self.refresh_window_lists();
        self.refresh_start_layout(Landing::default());
        eprintln!(
            "hexway: {} stored pins, tiles and ring items now open the installed app that runs their program",
            heal.records
        );
        let line = Phrase::counted(PINS_UPDATED, heal.records);
        self.runs.runner.note_line(line, None, LINE_SHOWN_FOR, Instant::now());
        self.after_runner_input(Vec::new());
    }

    /// Whether `settings.ini` is there and read-only, which a save would only
    /// find on its way.
    fn settings_file_read_only(&self) -> bool {
        let paths = self.settings.paths.as_ref();
        paths.is_some_and(|paths| std::fs::metadata(&paths.settings_file).is_ok_and(|metadata| metadata.permissions().readonly()))
    }
}

/// Whether this is the session's first heal, marking it done: a session
/// heals on its first complete list alone.
fn first_of_session(healed: &mut bool) -> bool {
    !std::mem::replace(healed, true)
}

/// Whether a heal plans anything: on a complete list, in a session whose
/// file can be saved.
fn heal_runs(apps_known: bool, can_save: bool) -> bool {
    apps_known && can_save
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{first_of_session, heal_runs};

    #[test]
    fn a_second_complete_list_in_a_session_heals_nothing() {
        let mut healed = false;
        assert!(first_of_session(&mut healed), "the first list heals");
        assert!(!first_of_session(&mut healed), "the second does not");
        assert!(!first_of_session(&mut healed));
    }

    #[test]
    fn a_session_that_cannot_save_or_an_incomplete_list_plans_nothing() {
        assert!(heal_runs(true, true));
        assert!(!heal_runs(true, false), "a refused save: tried next session");
        assert!(!heal_runs(false, true), "no complete list yet");
    }
}
