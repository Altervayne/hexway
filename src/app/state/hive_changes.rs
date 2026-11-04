//! Changing a hive that exists: taking a window out of it, saving where its
//! open windows stand now, its name, colour and mode from the naming
//! popover, and deleting it. None of these touches a window; saving is
//! always asked for, never automatic, and keeps a closed member's last place.
//! Each is one step of the bar's history, said on the chip with Undo.

// -- Crate Imports --
use super::AppState;
use super::hive_state::{candidates_of, expanded_path};
use super::hive_words::{
    DELETED, HISTORY_ARRANGEMENT, HISTORY_DELETE, HISTORY_EDIT, HISTORY_REMOVE, NOT_DELETED,
    NOT_SAVED, REMOVED, SAVED, SAVED_ARRANGEMENT, SUGGESTED_NAME, hive_phrase, unreadable_reason,
};
use crate::config::{
    CapturedPlace, HiveMode, HiveRecord, delete_hive, remove_from_hive, save_arrangement,
    set_hive_look,
};
use crate::platform::snapshot_windows;
use crate::ui::MenuAction;
use crate::ui::copy::{Phrase, routine_phrase};

impl AppState {
    /// A window menu's "Add to" (which binds a guess, `add_or_bind`) or
    /// "Remove from" a hive, for the window the menu showed while it is
    /// still that window.
    pub(super) fn change_membership(&mut self, choice: MenuAction) {
        let (MenuAction::AddToHive {
            hive,
            window,
            process,
        }
        | MenuAction::RemoveFromHive {
            hive,
            window,
            process,
        }) = choice
        else {
            return;
        };
        let shown = self
            .windows
            .model
            .entry(window)
            .filter(|entry| entry.window().process_id() == process)
            .map(|entry| entry.bits());
        let (Some(hive), Some(bits)) = (self.hive_of_key(hive), shown) else {
            return;
        };
        if matches!(choice, MenuAction::AddToHive { .. }) {
            self.add_or_bind(&hive, bits);
        } else {
            self.remove_window_from_hive(&hive, bits);
        }
    }

    /// Take the window `bits` out of `hive`: the member bound to it live
    /// goes; a guess takes nothing out.
    pub(super) fn remove_window_from_hive(&mut self, hive: &HiveRecord, bits: isize) {
        let member = {
            let candidates = candidates_of(&self.windows.model, &self.windows.net);
            let window = candidates.iter().find(|candidate| candidate.window.bits() == bits);
            window.and_then(|window| self.hives.bindings.live_member(&hive.id, window)).map(str::to_owned)
        };
        let Some(member) = member else {
            return;
        };
        let title = self
            .windows
            .model
            .entry(bits)
            .map(|entry| entry.reading.title.clone())
            .unwrap_or_default();
        let operations = remove_from_hive(hive, &member);
        let line = Phrase::new(REMOVED)
            .with("window", title)
            .with_phrase("hive", hive_phrase(hive.name.as_deref()));
        self.commit_hive_edit(HISTORY_REMOVE, &operations, line);
    }

    /// Save where `hive`'s open windows stand now, ranked by the z-order.
    pub(super) fn save_hive_arrangement(&mut self, hive: &HiveRecord) {
        self.reconcile_windows();
        let screens = self.hive_screens();
        let snapshots = snapshot_windows();
        let bound: Vec<(String, isize)> = {
            let candidates = candidates_of(&self.windows.model, &self.windows.net);
            let spots = self.hive_spots(hive, &candidates);
            self.hives
                .bindings
                .bind(hive, &candidates, &expanded_path, &spots)
                .into_iter()
                .filter_map(|(member, at)| at.map(|at| (member, candidates[at].window.bits())))
                .collect()
        };
        let mut open: Vec<(String, CapturedPlace, usize)> = bound
            .iter()
            .filter_map(|(member, bits)| {
                let entry = self.windows.model.entry(*bits)?;
                let captured = self.captured_window(entry, &screens, &snapshots)?;
                let rank = snapshots
                    .iter()
                    .position(|snapshot| snapshot.window == entry.window())
                    .unwrap_or(usize::MAX);
                Some((member.clone(), captured.place, rank))
            })
            .collect();
        if open.is_empty() {
            return;
        }
        open.sort_by_key(|(_, _, rank)| *rank);
        for (index, (_, _, rank)) in open.iter_mut().enumerate() {
            *rank = index + 1;
        }
        match self.capture_with(&screens, |context| save_arrangement(context, hive, &open)) {
            Ok(operations) => {
                let line = Phrase::new(SAVED_ARRANGEMENT)
                    .with_phrase("hive", hive_phrase(hive.name.as_deref()));
                self.commit_hive_edit(HISTORY_ARRANGEMENT, &operations, line);
            }
            Err(unreadable) => {
                let reason = unreadable_reason(&unreadable);
                self.note_hive_line(Phrase::new(NOT_SAVED).with_phrase("reason", reason), None);
            }
        }
    }

    /// Give `hive` this name, colour and mode.
    pub(super) fn apply_hive_look(
        &mut self,
        hive: &HiveRecord,
        name: &str,
        color: Option<&str>,
        mode: Option<HiveMode>,
    ) {
        let name = if name.trim().is_empty() {
            hive.name_or(self.catalog().text(SUGGESTED_NAME))
        } else {
            name
        };
        let operations = set_hive_look(hive, name, color, mode);
        let line = Phrase::new(SAVED).with("hive", name.trim());
        self.commit_hive_edit(HISTORY_EDIT, &operations, line);
    }

    /// Delete `hive`, refused while a routine brings it forward. Its
    /// windows stay exactly as they are.
    pub(super) fn delete_hive_record(&mut self, hive: &HiveRecord) {
        match delete_hive(self.settings.session.store(), &hive.id) {
            Ok(operations) => {
                if self.hives.active.as_deref() == Some(hive.id.as_str()) {
                    self.hives.active = None;
                }
                let line =
                    Phrase::new(DELETED).with_phrase("hive", hive_phrase(hive.name.as_deref()));
                self.commit_hive_edit(HISTORY_DELETE, &operations, line);
            }
            Err(refusal) => {
                let line = Phrase::new(NOT_DELETED)
                    .with_phrase("hive", hive_phrase(hive.name.as_deref()))
                    .with_phrase("routine", routine_phrase(&refusal.0));
                self.note_hive_line(line, None);
            }
        }
    }
}
