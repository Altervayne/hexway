//! "Update pin to ..." and "Update tile to ...". A pin or a tile whose
//! stored app left the list, while one listed app's own shortcut runs its
//! program, is offered to point at that app, unless one of that app is there
//! already. Only the person's choice does it, since people keep several
//! versions of an app on purpose; Hexway itself points only a `path:` record
//! at the app that runs its program (`pin_heal`). It is one undoable
//! step changing the record's target keys, its label and icon keys kept, and
//! copying the icon the person chose for the old app to the new one: a pin's
//! on the bar's history, trusted again as a pin made from the menu is, and a
//! tile's on Start's.

// -- Crate Imports --
use super::super::AppState;
use crate::app::windows::grouping::ListSlot;
use crate::app::windows::pin_identity::{pin_update, tile_update};
use crate::config::{EditLabel, StoreOperation, TileTarget, made_pin_trust, resolve_start_layout, retarget_record};
use crate::ui::copy::{Phrase, UPDATE_PIN};
use crate::ui::{FlyoutRow, Landing, MenuAction};

/// A pin or a tile to point at the app now listed for its program.
struct Retarget {
    /// Its record, as `settings.ini` names it.
    section: String,
    from: TileTarget,
    to: TileTarget,
    /// The program it falls back to, the same as before.
    program: String,
    /// The app's name.
    name: String,
}

impl AppState {
    /// The operations that point `retarget`'s record at its app, the icon
    /// chosen for the old app copied along.
    fn retarget_operations(&mut self, retarget: &Retarget) -> Vec<StoreOperation> {
        let held = self.held_ids();
        let store = self.settings.session.store();
        let targets = (&retarget.from, &retarget.to);
        retarget_record(store, &retarget.section, targets, &retarget.program, (&mut self.record_ids, &held))
    }

    /// The id of the slot's pin and how it points at the app now listed for
    /// its program, when it can.
    fn slot_retarget(&self, slot: &ListSlot) -> Option<(String, Retarget)> {
        let pins = self.settings.session.store().pins();
        let pin = slot.pin.and_then(|index| pins.get(index))?;
        let program = pin.target_path.as_deref()?;
        let app = pin_update(pins, &self.shown_of(&pin.target, Some(program)))?;
        let retarget = Retarget {
            section: pin.record_name(),
            from: pin.target.clone(),
            to: TileTarget::App(app.parsing_name.clone()),
            program: program.to_owned(),
            name: app.display_name.clone(),
        };
        Some((pin.id.clone(), retarget))
    }

    /// The menu's "Update pin to ..." row, for a slot whose pin can point at
    /// the app now listed for its program.
    pub(in crate::app::state) fn update_pin_row(&self, slot: &ListSlot) -> Option<FlyoutRow> {
        let (_, retarget) = self.slot_retarget(slot)?;
        Some(FlyoutRow::Action {
            action: MenuAction::UpdatePin,
            label: self.catalog().fill(UPDATE_PIN, [&retarget.name]),
            note: None,
            separated: false,
            confirm: None,
            access: None,
        })
    }

    /// Point the slot's pin at the app now listed for its program, as one
    /// step of the bar's history, and trust it as a pin made from the menu.
    pub(in crate::app::state) fn update_slot_pin(&mut self, slot: &ListSlot) {
        self.close_flyout(true);
        let Some((id, retarget)) = self.slot_retarget(slot) else {
            return;
        };
        let operations = self.retarget_operations(&retarget);
        if self.commit_bar_step(Phrase::new(UPDATE_PIN).with("app", retarget.name), &operations) {
            let trust = made_pin_trust(self.settings.session.store().pins(), &id);
            self.trust_made_pin(trust);
        }
    }

    /// Point the tile `record` at the app now listed for its program, as one
    /// step of Start's history; Start shows its layout again when it cannot.
    pub(in crate::app::state) fn update_tile(&mut self, record: &str) {
        let store = self.settings.session.store();
        let layout = resolve_start_layout(store.start(), &self.settings.effective.launcher.entries);
        let retarget = layout.tiles().find(|tile| tile.record.as_deref() == Some(record)).and_then(|tile| {
            let (from, program) = (tile.target.as_ref()?, tile.target_path.as_deref()?);
            let app = tile_update(&layout, &self.shown_of(from, Some(program)))?;
            Some(Retarget {
                section: record.to_owned(),
                from: from.clone(),
                to: TileTarget::App(app.parsing_name.clone()),
                program: program.to_owned(),
                name: app.display_name.clone(),
            })
        });
        let Some(retarget) = retarget else {
            return self.refresh_start_layout(Landing::default());
        };
        let operations = self.retarget_operations(&retarget);
        let label = EditLabel::UpdateTile(retarget.name);
        self.commit_start_step(operations, None, label, &[], Landing::default());
    }
}
