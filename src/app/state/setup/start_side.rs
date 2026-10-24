//! The side panel changed from Start: its items edited by the places Start
//! shows (added, taken off, moved, shown as icons or with their names), a
//! file or folder put at its end, a tile copied into it, a new quick command
//! or routine made for its end, and the side of Start it runs down. Each
//! is one step of Start's history, built on the list `settings.ini` holds
//! now. `config.ini` setting the panel refuses every change; a full panel or
//! a full row refuses and says which. An item pinned to Start stays in the
//! panel: the pin is a layout edit of its own.

// -- Crate Imports --
use super::super::AppState;
use crate::config::{
    Anchor, BandEntry, DefaultName, Edit, EditLabel, EditSaid, ItemName, LayoutEdit, PanelSide, SettingKey,
    SideDone, SideEdit, SideSpot, TileTarget, add_path_to_side, apply_side_edit, copy_to_side, shown_entry,
    written_side_items,
};
use super::PathUse;
use crate::ui::copy::item_name;
use crate::ui::{Landing, SideAction};

impl AppState {
    /// Do what a change to the side panel made in Start asks.
    pub(in crate::app::state) fn on_side_action(&mut self, action: SideAction) {
        match action {
            SideAction::Edit(edit) => self.edit_side_list(&edit),
            SideAction::Put(side) => self.put_panel_on(side),
            SideAction::Path(kind) => self.pick_path_for(PathUse::SideItem, kind),
            SideAction::New(what) => self.create_from_start(what, None, true),
            SideAction::Pin { index, entry, page, cell } => self.pin_side_item(index, entry, page, cell),
            SideAction::Copy { target, name, spot } => self.copy_tile_to_side(&target, &name, spot),
        }
    }

    /// A tile copied into the side panel at `spot`: an action running what
    /// it runs, a quick command made for an app, a file, a folder or a link.
    fn copy_tile_to_side(&mut self, target: &TileTarget, name: &str, spot: SideSpot) {
        if self.settings.effective.is_locked(SettingKey::StartSideItems) {
            self.refresh_start_layout(Landing::default());
            return;
        }
        let held = self.held_ids();
        let store = self.settings.session.store();
        let entries = written_side_items(store);
        let shown: Vec<BandEntry> = entries
            .iter()
            .flat_map(|item| item.entries().iter().cloned())
            .filter(|entry| self.side_entry_shown(entry))
            .collect();
        let shows = |entry: &BandEntry| shown.contains(entry);
        match copy_to_side(store, (target, name), spot, &shows, (&mut self.record_ids, &held)) {
            Ok((operations, entry)) => {
                let made = matches!(target, TileTarget::App(_) | TileTarget::Path(_) | TileTarget::Url(_));
                let name = if made { ItemName::Own(name.to_owned()) } else { self.side_entry_name(&entry) };
                let said = [EditSaid::AddedToSide(name.clone())];
                self.commit_start_step(operations, None, EditLabel::AddToSide(name), &said, Landing::default());
            }
            Err(refusal) => self.refuse_side_in_start(refusal),
        }
    }

    /// Make `edit` on the side panel, as Start names its items.
    fn edit_side_list(&mut self, edit: &SideEdit) {
        if self.settings.effective.is_locked(SettingKey::StartSideItems) {
            self.refresh_start_layout(Landing::default());
            return;
        }
        let items = written_side_items(self.settings.session.store());
        let shows = |entry: &BandEntry| self.side_entry_shown(entry);
        let edited = match apply_side_edit(&items, &shows, edit) {
            Ok(edited) => edited,
            Err(refusal) => {
                self.refuse_side_in_start(refusal);
                return;
            }
        };
        let (label, said) = self.side_step(&edited.done);
        let operations = Edit::SideItems(edited.items).operations();
        self.commit_start_step(operations, None, label, &said, Landing::default());
    }

    /// A quick command opening `path`, put at the end of the side panel.
    pub(in crate::app::state) fn add_path_item(&mut self, path: &str) {
        if self.settings.effective.is_locked(SettingKey::StartSideItems) {
            return;
        }
        let held = self.held_ids();
        let store = self.settings.session.store();
        match add_path_to_side(store, path, &mut self.record_ids, &held) {
            Ok((operations, name)) => {
                let name = ItemName::Own(name);
                let said = [EditSaid::AddedToSide(name.clone())];
                self.commit_start_step(operations, None, EditLabel::AddToSide(name), &said, Landing::default());
            }
            Err(refusal) => self.refuse_side_in_start(refusal),
        }
    }

    /// Pin what the side panel's item at `index` (its icon `entry`) runs as
    /// a medium tile on `page`, at `cell` or the first free one.
    fn pin_side_item(
        &mut self,
        index: usize,
        entry: Option<usize>,
        page: usize,
        cell: Option<Anchor>,
    ) {
        let items = written_side_items(self.settings.session.store());
        let shows = |held: &BandEntry| self.side_entry_shown(held);
        let Some(held) = shown_entry(&items, &shows, index, entry) else {
            return;
        };
        let target = match &held {
            BandEntry::Builtin(token) => TileTarget::Builtin(token.clone()),
            BandEntry::Command(id) => TileTarget::Command(id.clone()),
            BandEntry::Routine(id) => TileTarget::Routine(id.clone()),
            BandEntry::Unreadable(_) => return,
        };
        let label = item_name(&self.side_entry_name(&held), self.catalog());
        self.commit_layout_edit(LayoutEdit::Pin { target, target_path: None, label, page, cell });
    }

    /// Run the side panel down `side` of Start.
    fn put_panel_on(&mut self, side: PanelSide) {
        let effective = &self.settings.effective;
        if effective.is_locked(SettingKey::StartSide) || effective.start_side == side {
            self.refresh_start_layout(Landing::default());
            return;
        }
        let operations = vec![Edit::StartSide(side).operation()];
        self.commit_start_step(operations, None, EditLabel::PanelSide, &[], Landing::default());
    }

    /// The step an edit of the side panel makes, and what it says: an item
    /// added or taken off says so, an icon row taken off says where its
    /// icons went, and a move says nothing.
    fn side_step(&self, done: &SideDone) -> (EditLabel, Vec<EditSaid>) {
        let name = |entry: &BandEntry| self.side_entry_name(entry);
        match done {
            SideDone::Added(entry) => (EditLabel::AddToSide(name(entry)), vec![EditSaid::AddedToSide(name(entry))]),
            SideDone::AddedRow => (EditLabel::AddIconRow, Vec::new()),
            SideDone::AddedDivider => (EditLabel::AddSideDivider, Vec::new()),
            SideDone::Removed(entry) => {
                (EditLabel::RemoveFromSide(name(entry)), vec![EditSaid::RemovedFromSide(name(entry))])
            }
            SideDone::RemovedRow(0) => (EditLabel::RemoveIconRow, Vec::new()),
            SideDone::RemovedRow(count) => (EditLabel::RemoveIconRow, vec![EditSaid::RemovedIconRow(*count)]),
            SideDone::RemovedDivider => (EditLabel::RemoveDivider, vec![EditSaid::RemovedDivider]),
            SideDone::Moved(Some(entry)) => (EditLabel::MoveInSide(name(entry)), Vec::new()),
            SideDone::Moved(None) => (EditLabel::MoveInSide(ItemName::Default(DefaultName::Divider)), Vec::new()),
            SideDone::MovedRow => (EditLabel::MoveInSide(ItemName::Default(DefaultName::IconRow)), Vec::new()),
            SideDone::AsIcon(entry) => (EditLabel::ShowAsIcon(name(entry)), Vec::new()),
            SideDone::WithName(entry) => (EditLabel::ShowWithName(name(entry)), Vec::new()),
        }
    }
}
