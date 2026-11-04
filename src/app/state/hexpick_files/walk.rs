//! Undo and Redo across the two settings files: the newest step of either
//! is walked, one file at a time. A step of Hexpick's file walks with
//! compare-and-set against the file as it is now: a key changed since by
//! hand is skipped and said, never clobbered.

// -- Crate Imports --
use super::SettingsFile;
use super::order::Counts;
use crate::app::state::AppState;
use crate::app::state::settings_walk::then;
use crate::config::StepDirection;
use crate::ui::copy::Phrase;
use crate::ui::settings_copy as copy;

impl AppState {
    /// Undo (`undo`) or redo the newest step made in either file.
    pub(in crate::app::state) fn walk_newest_step(&mut self, undo: bool) {
        let (hexway, hexpick) = (self.settings_app.history.counts(), self.settings_app.hexpick.history.counts());
        let (own, theirs) = (&self.settings_app.history, &self.settings_app.hexpick.history);
        let (own_ids, their_ids) = (own.ids(), theirs.ids());
        self.settings_app.hexpick.order.trim(own_ids, their_ids);
        match self.settings_app.hexpick.order.next(undo, hexway, hexpick) {
            Some(SettingsFile::Hexway) => self.walk_settings_history(undo),
            Some(SettingsFile::Hexpick) => self.walk_hexpick_history(undo),
            None => {}
        }
    }

    /// The labels of the steps the next Undo and the next Redo walk.
    pub(in crate::app::state) fn newest_step_labels(&self) -> (Option<Phrase>, Option<Phrase>) {
        let (hexway, hexpick) = (&self.settings_app.history, &self.settings_app.hexpick.history);
        let label = |undo: bool| {
            let order = &self.settings_app.hexpick.order;
            let file = order.next_trimmed(undo, (hexway.counts(), hexway.ids()), (hexpick.counts(), hexpick.ids()))?;
            let history = if file == SettingsFile::Hexway { hexway } else { hexpick };
            if undo { history.undo_label().cloned() } else { history.redo_label().cloned() }
        };
        (label(true), label(false))
    }

    /// A walk of `file`'s history was asked at `before`: when it was done,
    /// not refused and put back, the order follows.
    pub(in crate::app::state) fn note_walk(&mut self, file: SettingsFile, before: Counts, undo: bool) {
        let now = if file == SettingsFile::Hexway {
            self.settings_app.history.counts()
        } else {
            self.settings_app.hexpick.history.counts()
        };
        let done = if undo { now.1 > before.1 } else { now.0 > before.0 };
        if done {
            self.settings_app.hexpick.order.walked(file, undo);
        }
    }

    /// Walk the newest step of Hexpick's file back (`undo`) or forward.
    fn walk_hexpick_history(&mut self, undo: bool) {
        self.settings_app.drop_status_actions();
        self.settings_app.hexpick.last_step = None;
        let side = &mut self.settings_app.hexpick;
        let before = side.history.counts();
        let step = if undo { side.history.take_undo() } else { side.history.take_redo() };
        let (Some(step), Some(session)) = (step, side.session.as_mut()) else {
            return;
        };
        let direction = if undo { StepDirection::Undo } else { StepDirection::Redo };
        let walked = session.walk(&step, direction);
        let walk = match walked {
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
        self.note_walk(SettingsFile::Hexpick, before, undo);
        self.hand_to_hexpick_writer(walk.commit.snapshot, walk.commit.refused);
        self.follow_hexpick_change();
        self.announce_in_settings(line, None);
    }
}
