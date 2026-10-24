//! The side panel changed from a result's menu, as steps of Start's
//! history, an app, file or folder put at its end from Settings, and a
//! record made from its "+ Add" put at its end in the step that makes it. Every change writes the whole list over the items
//! `settings.ini` holds now (or the default list when it holds none), never
//! a list resolved before, so an item Start does not show (one it cannot
//! read, or one that cannot be undone) keeps its place and no change is ever
//! built on a stale one. `config.ini` setting the side panel refuses every
//! change; a full panel or a full row refuses and says which.

// -- Crate Imports --
use super::super::AppState;
use crate::config::{
    BandEntry, DefaultName, Edit, EditLabel, EditSaid, ItemName, SettingKey, SideEdit, SideEntryChange, SideItem,
    SideRefusal, StoreOperation, TileTarget, add_path_to_side, apply_side_edit, side_entry_change,
    written_side_items,
};
use crate::locale::TextKey;
use crate::ui::copy::Phrase;
use crate::ui::settings_copy as copy;
use crate::ui::{Landing, SideChange};

/// The side panel holds as many items as an edit makes.
const PANEL_FULL: TextKey = TextKey::new("start.side.panel_full");
/// The icon row holds as many icons as an edit makes.
const ROW_FULL: TextKey = TextKey::new("start.side.row_full");
/// The entry is on the panel already.
const HELD: TextKey = TextKey::new("start.side.held");
/// A `config.ini` launcher stays on the grid.
const LAUNCHER: TextKey = TextKey::new("start.side.launcher");
/// Sign out, Restart and Shut down stay in their menus.
const ENDS_SESSION: TextKey = TextKey::new("start.side.ends_session");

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
                self.refuse_side_in_start(refusal);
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

    /// Put a quick command opening `path` at the end of the side panel from
    /// Settings: a step of the settings history, announced with its Undo.
    pub(in crate::app::state) fn add_path_from_settings(&mut self, path: &str) {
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

    /// The operations putting the record `created` (`command.<id>` or
    /// `routine.<id>`), just made from the panel's "+ Add", at the side
    /// panel's end; none while `config.ini` sets the panel, and none, said
    /// on the status line, when the panel is full.
    pub(super) fn side_item_for(&mut self, created: &str) -> Vec<StoreOperation> {
        let entry = match created.split_once('.') {
            Some(("command", id)) => BandEntry::Command(id.to_owned()),
            Some(("routine", id)) => BandEntry::Routine(id.to_owned()),
            _ => return Vec::new(),
        };
        if self.settings.effective.is_locked(SettingKey::StartSideItems) {
            return Vec::new();
        }
        let items = written_side_items(self.settings.session.store());
        let edit = SideEdit::Insert { at: items.len(), item: SideItem::Action(entry) };
        match apply_side_edit(&items, &|_| true, &edit) {
            Ok(edited) => Edit::SideItems(edited.items).operations(),
            Err(refusal) => {
                if let Some(key) = refusal_words(refusal) {
                    self.announce_in_settings(Phrase::new(key), None);
                }
                Vec::new()
            }
        }
    }

    /// Start shows its panel as it is, saying why a change was refused.
    pub(super) fn refuse_side_in_start(&mut self, refusal: SideRefusal) {
        let landing = Landing {
            announcement: refusal_words(refusal).map(|key| self.catalog().text(key).to_owned()),
            refusal: true,
            ..Landing::default()
        };
        self.refresh_start_layout(landing);
    }

    /// A side panel entry's name as Start's history keeps it: a built-in
    /// action's follows the language.
    pub(in crate::app::state) fn side_entry_name(&self, entry: &BandEntry) -> ItemName {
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
        SideRefusal::Held => Some(HELD),
        SideRefusal::Launcher => Some(LAUNCHER),
        SideRefusal::EndsSession => Some(ENDS_SESSION),
    }
}
