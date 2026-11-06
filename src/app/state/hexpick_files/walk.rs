//! Undo and Redo across the settings files, Hexway's and each side file: the
//! newest step of any is walked, one file at a time. A step of a side file
//! walks with compare-and-set against the file as it is now: a key changed
//! since by hand is skipped and said, never clobbered.

// -- Crate Imports --
use super::SettingsFile;
use super::order::{Counts, Held};
use super::sides::SIDES;
use crate::app::state::AppState;
use crate::app::state::settings_walk::then;
use crate::config::{History, StepDirection};
use crate::ui::copy::Phrase;
use crate::ui::settings_copy as copy;

impl AppState {
    /// The history of `file`.
    fn history_of(&self, file: SettingsFile) -> &History<Phrase> {
        match self.settings_app.side(file) {
            Some(side) => &side.history,
            None => &self.settings_app.history,
        }
    }

    /// Every file's history as the order reads it.
    fn held(&self) -> Vec<Held<'_>> {
        let files = std::iter::once(SettingsFile::Hexway).chain(SIDES);
        files.map(|file| (file, self.history_of(file).counts(), self.history_of(file).ids())).collect()
    }

    /// Undo (`undo`) or redo the newest step made in any file.
    pub(in crate::app::state) fn walk_newest_step(&mut self, undo: bool) {
        let held = self.held();
        let mut order = self.settings_app.hexpick.order.clone();
        order.trim(&held);
        let next = order.next(undo, &held);
        self.settings_app.hexpick.order = order;
        match next {
            Some(SettingsFile::Hexway) => self.walk_settings_history(undo),
            Some(file) => self.walk_side_history(file, undo),
            None => {}
        }
    }

    /// The labels of the steps the next Undo and the next Redo walk.
    pub(in crate::app::state) fn newest_step_labels(&self) -> (Option<Phrase>, Option<Phrase>) {
        let held = self.held();
        let label = |undo: bool| {
            let file = self.settings_app.hexpick.order.next_trimmed(undo, &held)?;
            let history = self.history_of(file);
            if undo { history.undo_label().cloned() } else { history.redo_label().cloned() }
        };
        (label(true), label(false))
    }

    /// A walk of `file`'s history was asked at `before`: when it was done,
    /// not refused and put back, the order follows.
    pub(in crate::app::state) fn note_walk(&mut self, file: SettingsFile, before: Counts, undo: bool) {
        let now = self.history_of(file).counts();
        let done = if undo { now.1 > before.1 } else { now.0 > before.0 };
        if done {
            self.settings_app.hexpick.order.walked(file, undo);
        }
    }

    /// Walk the newest step of the side `file` back (`undo`) or forward.
    fn walk_side_history(&mut self, file: SettingsFile, undo: bool) {
        self.settings_app.drop_status_actions();
        let Some(side) = self.settings_app.side_mut(file) else {
            return;
        };
        side.last_step = None;
        let before = side.history.counts();
        let step = if undo { side.history.take_undo() } else { side.history.take_redo() };
        let (Some(step), Some(session)) = (step, side.session.as_mut()) else {
            return;
        };
        let direction = if undo { StepDirection::Undo } else { StepDirection::Redo };
        let walk = match session.walk(&step, direction) {
            Ok(walk) => walk,
            Err(refused) => {
                if undo {
                    side.history.redone(step);
                } else {
                    side.history.undone(step);
                }
                let reason = copy::edit_refusal_reason(&refused);
                self.announce_in_settings(Phrase::new(copy::NOT_WALKED_BACK).with_phrase("reason", reason), None);
                return;
            }
        };
        let mut line = Phrase::new(if undo { copy::UNDID } else { copy::REDID }).with_phrase("step", step.label.clone());
        if undo {
            side.history.undone(step);
        } else {
            side.history.redone(step);
        }
        if walk.skipped > 0 {
            line = then(line, Phrase::counted(copy::SKIPPED, walk.skipped));
        }
        self.note_walk(file, before, undo);
        self.hand_to_side_writer(file, walk.commit.snapshot, walk.commit.refused);
        self.follow_hexpick_change();
        self.announce_in_settings(line, None);
    }
}
