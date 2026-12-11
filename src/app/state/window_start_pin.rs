//! Start's half of a window button's menu. Pinning a running app to Start:
//! what pinning it to the bar pins (an installed app that runs its program
//! pins as that app), refused alike, as a medium tile on Start's first page,
//! in one undoable edit of Start's own history; the menu offers it only while
//! Start holds no tile opening that target. Choosing the app's icon: Start
//! opens with its picker set to that app, so the choice shows wherever
//! Hexway shows the app, one edit of Start's history as well.

// -- Crate Imports --
use super::AppState;
use super::start_lifecycle::StartSource;
use crate::app::windows::grouping::ListSlot;
use crate::app::windows::identity::program_path;
use crate::app::windows::pin_target::{PinTarget, start_tile};
use crate::config::{
    AppIconTarget, StartTile, TileTarget, resolve_start_layout,
};

impl AppState {
    /// What pinning the slot's app to Start would add, when Start does not
    /// hold it yet.
    pub(super) fn start_pin_target(&self, slot: &ListSlot) -> Option<PinTarget> {
        let pinned = self.slot_pin_target(slot).ok()?;
        let layout = resolve_start_layout(
            self.settings.session.store().start(),
            &self.settings.effective.launcher.entries,
        );
        let text = pinned.target.to_text();
        let held = layout.tiles().any(|tile| same_target(tile, &text));
        (!held).then_some(pinned)
    }

    /// Pin the slot's app to Start's first page, as one undoable edit.
    pub(super) fn pin_slot_to_start(&mut self, slot: &ListSlot) {
        let Some(pinned) = self.start_pin_target(slot) else {
            return;
        };
        let label = self.slot_app_name(slot);
        self.commit_layout_edit(start_tile(pinned, label));
    }
}

impl AppState {
    /// The app or program a slot stands for: its installed app, else its
    /// pin's target, else its window's program.
    pub(super) fn slot_app_icon_target(&self, slot: &ListSlot) -> Option<AppIconTarget> {
        let entry = slot
            .windows
            .first()
            .and_then(|bits| self.windows.model.entry(*bits));
        if let Some(app) = entry.and_then(|entry| self.windows.lookup.app_of(entry)) {
            return Some(AppIconTarget::App(app.parsing_name.clone()));
        }
        let pins = self.settings.session.store().pins();
        if let Some(pin) = slot.pin.and_then(|index| pins.get(index)) {
            return AppIconTarget::of_tile(&pin.target);
        }
        let path = program_path(entry?);
        (!path.is_empty()).then(|| AppIconTarget::of_tile(&TileTarget::Path(path.to_owned())))?
    }

    /// Open Start with its picker set to the slot's app.
    pub(super) fn pick_slot_app_icon(&mut self, slot: &ListSlot) {
        let Some(target) = self.slot_app_icon_target(slot) else {
            return;
        };
        let name = self.slot_app_name(slot);
        self.open_start(StartSource::Hotkey);
        if self.start.visible {
            let outcome = self.start.start.open_app_picker(target, name);
            self.act_on_start_outcome(outcome);
        }
    }
}

/// Whether `tile` opens the target whose text is `text`.
fn same_target(tile: &StartTile, text: &str) -> bool {
    tile.target
        .as_ref()
        .is_some_and(|target| target.to_text().eq_ignore_ascii_case(text))
}
