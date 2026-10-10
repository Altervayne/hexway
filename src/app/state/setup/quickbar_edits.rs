//! The Quickbar changed from Start's edit mode, as steps of Start's history,
//! and an app, file or folder put on it from either surface. Every change
//! writes the whole list over the entries `settings.ini` holds now (or the
//! default list when it holds none), never a list resolved before, so an
//! entry Start does not show (one it cannot read, or one that cannot be
//! undone) keeps its place and no change is ever built on a stale one.
//! `config.ini` setting the Quickbar refuses every change.

// -- Crate Imports --
use super::super::AppState;
use super::PathUse;
use crate::config::{
    BandChange, BandEntry, DefaultName, EditLabel, EditSaid, ItemName, SettingKey,
    add_path_to_quickbar, band_change,
};
use crate::ui::copy::Phrase;
use crate::ui::settings_copy as copy;
use crate::ui::{Landing, QuickbarChange};

impl AppState {
    /// A change to the Quickbar from Start's edit mode.
    pub(in crate::app::state) fn change_quickbar(&mut self, change: QuickbarChange) {
        if self.settings.effective.is_locked(SettingKey::StartBand) {
            self.refresh_start_layout(Landing::default());
            return;
        }
        let change = match change {
            QuickbarChange::AddPath(kind) => {
                self.pick_path_for(PathUse::Quickbar { from_start: true }, kind);
                return;
            }
            QuickbarChange::Remove { entry } => BandChange::Remove(entry),
            QuickbarChange::Add(entry) => BandChange::Add(entry),
        };
        let adds = matches!(change, BandChange::Add(_));
        let Some((operation, entry)) = band_change(self.settings.session.store(), change) else {
            return;
        };
        let name = self.chip_name(&entry);
        let (label, said) = if adds {
            (EditLabel::AddChip(name.clone()), EditSaid::AddedChip(name))
        } else {
            (
                EditLabel::RemoveChip(name.clone()),
                EditSaid::RemovedChip(name),
            )
        };
        self.commit_start_step(vec![operation], None, label, &[said], Landing::default());
    }

    /// Put a quick command opening `path` on the Quickbar: a step of Start's
    /// history when edit mode asked, else a step of the settings history,
    /// announced with its Undo.
    pub(in crate::app::state) fn add_path_chip(&mut self, path: &str, from_start: bool) {
        if self.settings.effective.is_locked(SettingKey::StartBand) {
            return;
        }
        let held = self.held_ids();
        let store = self.settings.session.store();
        let added = add_path_to_quickbar(store, path, &mut self.record_ids, &held);
        let Some((operations, name)) = added else {
            return;
        };
        if from_start {
            let chip = ItemName::Own(name);
            let said = [EditSaid::AddedChip(chip.clone())];
            let label = EditLabel::AddChip(chip);
            self.commit_start_step(operations, None, label, &said, Landing::default());
            return;
        }
        let label = Phrase::new(copy::STEP_BAND_ADDED).with("chip", name);
        if let Some(serial) = self.commit_settings_change(label.clone(), operations, None, None) {
            let line = Phrase::new(copy::STEP_DONE).with_phrase("step", label);
            self.announce_with_undo(line, serial);
        }
    }

    /// A Quickbar entry's name as Start's history keeps it: a built-in
    /// action's follows the language.
    fn chip_name(&self, entry: &BandEntry) -> ItemName {
        let records = self.settings.session.store().start();
        let own = match entry {
            BandEntry::Builtin(token) => {
                return ItemName::Default(DefaultName::Builtin(token.clone()));
            }
            BandEntry::Command(id) => records
                .commands()
                .iter()
                .find(|command| command.id == *id)
                .map(|command| command.name.clone()),
            BandEntry::Routine(id) => records
                .routines()
                .iter()
                .find(|routine| routine.id == *id)
                .map(|routine| routine.name.clone()),
            BandEntry::Unreadable(_) => None,
        };
        ItemName::Own(own.unwrap_or_else(|| entry.text()))
    }
}
