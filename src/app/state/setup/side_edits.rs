//! The side panel changed from a result's menu, as steps of Start's
//! history, and an app, file or folder put in its first icon row from
//! Settings. Every change writes the whole list over the items
//! `settings.ini` holds now (or the default list when it holds none), never
//! a list resolved before, so an item Start does not show (one it cannot
//! read, or one that cannot be undone) keeps its place and no change is ever
//! built on a stale one. `config.ini` setting the side panel refuses every
//! change; a full panel or a full row refuses and says which.

// -- Crate Imports --
use super::super::AppState;
use crate::config::{
    BandEntry, DefaultName, EditLabel, EditSaid, ItemName, SettingKey, SideEntryChange, SideRefusal, TileTarget,
    add_path_to_side, side_entry_change,
};
use crate::locale::TextKey;
use crate::ui::copy::Phrase;
use crate::ui::settings_copy as copy;
use crate::ui::{Landing, SideChange};

/// The side panel holds as many items as an edit makes.
const PANEL_FULL: TextKey = TextKey::new("start.side.panel_full");
/// The icon row holds as many icons as an edit makes.
const ROW_FULL: TextKey = TextKey::new("start.side.row_full");

impl AppState {
    /// Put a quick command or routine on the side panel, or take it off,
    /// from a result's menu.
    pub(in crate::app::state) fn change_side(&mut self, change: SideChange) {
        if self.settings.effective.is_locked(SettingKey::StartSideItems) {
            self.refresh_start_layout(Landing::default());
            return;
        }
        let entry = |target: &TileTarget| match target {
            TileTarget::Routine(id) => Some(BandEntry::Routine(id.clone())),
            TileTarget::Command(id) => Some(BandEntry::Command(id.clone())),
            _ => None,
        };
        let (change, adds) = match &change {
            SideChange::Add(target) => (entry(target).map(SideEntryChange::Add), true),
            SideChange::Remove(target) => (entry(target).map(SideEntryChange::Remove), false),
        };
        let Some(change) = change else {
            return;
        };
        let (operations, entry) = match side_entry_change(self.settings.session.store(), change) {
            Ok(change) => change,
            Err(refusal) => {
                let landing = Landing {
                    announcement: refusal_words(refusal).map(|key| self.catalog().text(key).to_owned()),
                    refusal: true,
                    ..Landing::default()
                };
                self.refresh_start_layout(landing);
                return;
            }
        };
        let name = self.side_entry_name(&entry);
        let (label, said) = match adds {
            true => (EditLabel::AddToSide(name.clone()), EditSaid::AddedToSide(name)),
            false => (EditLabel::RemoveFromSide(name.clone()), EditSaid::RemovedFromSide(name)),
        };
        self.commit_start_step(operations, None, label, &[said], Landing::default());
    }

    /// Put a quick command opening `path` in the side panel's first icon
    /// row: a step of the settings history, announced with its Undo.
    pub(in crate::app::state) fn add_path_icon(&mut self, path: &str) {
        if self.settings.effective.is_locked(SettingKey::StartSideItems) {
            return;
        }
        let held = self.held_ids();
        let store = self.settings.session.store();
        let (operations, name) = match add_path_to_side(store, path, &mut self.record_ids, &held) {
            Ok(added) => added,
            Err(refusal) => {
                if let Some(key) = refusal_words(refusal) {
                    self.announce_in_settings(Phrase::new(key), None);
                }
                return;
            }
        };
        let label = Phrase::new(copy::STEP_BAND_ADDED).with("chip", name);
        if let Some(serial) = self.commit_settings_change(label.clone(), operations, None, None) {
            let line = Phrase::new(copy::STEP_DONE).with_phrase("step", label);
            self.announce_with_undo(line, serial);
        }
    }

    /// A side panel entry's name as Start's history keeps it: a built-in
    /// action's follows the language.
    fn side_entry_name(&self, entry: &BandEntry) -> ItemName {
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

/// Why a change to the side panel was refused, worded; `None` for one that
/// changes nothing, which says nothing.
fn refusal_words(refusal: SideRefusal) -> Option<TextKey> {
    match refusal {
        SideRefusal::Unchanged => None,
        SideRefusal::PanelFull => Some(PANEL_FULL),
        SideRefusal::RowFull => Some(ROW_FULL),
    }
}
