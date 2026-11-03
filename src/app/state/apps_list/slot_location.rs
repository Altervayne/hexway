//! "Open file location" on a window button's menu: the row, shown for a
//! button whose program is known (`program_location` decides it from the
//! window, else from the pin), and the run, which selects the program in its
//! folder in Explorer. The path is worked out again when the row is chosen,
//! and nothing here looks at the disk: a program removed since is left to
//! Explorer.

// -- Crate Imports --
use super::super::AppState;
use crate::app::windows::grouping::ListSlot;
use crate::app::windows::program_location::{pinned_location, running_location};
use crate::ui::copy::OPEN_FILE_LOCATION;
use crate::ui::{FlyoutRow, MenuAction};

impl AppState {
    /// The program the slot's button stands for, when it names a place
    /// Explorer can show: its window's app while it has one, else its pin.
    fn slot_location(&self, slot: &ListSlot) -> Option<String> {
        if let Some(bits) = slot.windows.first() {
            let entry = self.windows.model.entry(*bits)?;
            return running_location(entry, &self.windows.lookup);
        }
        let pins = self.settings.session.store().pins();
        let pin = slot.pin.and_then(|index| pins.get(index))?;
        let shown = self.shown_of(&pin.target, pin.target_path.as_deref());
        pinned_location(&pin.target, pin.target_path.as_deref(), &shown)
    }

    /// The menu's "Open file location" row, for a slot whose program is known.
    pub(in crate::app::state) fn location_row(&self, slot: &ListSlot) -> Option<FlyoutRow> {
        self.slot_location(slot)?;
        Some(FlyoutRow::Action {
            action: MenuAction::OpenFileLocation,
            label: self.catalog().text(OPEN_FILE_LOCATION).to_owned(),
            note: None,
            separated: false,
            confirm: None,
            access: None,
        })
    }

    /// Show the slot's program in its folder, selected, in Explorer.
    pub(in crate::app::state) fn open_slot_location(&mut self, slot: &ListSlot) {
        let Some(path) = self.slot_location(slot) else {
            return;
        };
        let name = self.slot_app_name(slot);
        self.open_program_folder(path, &name);
    }
}
