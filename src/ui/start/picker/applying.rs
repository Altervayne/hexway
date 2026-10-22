//! What a pick does: a look applied to the tile, or to its app everywhere,
//! as one edit; Done keeping it; Esc putting back what the tile, or its
//! app, had when the picker opened; and the Open dialog asked for a picture.

// -- Crate Imports --
use super::{PickStatus, PickerSubject};
use crate::config::{LayoutEdit, TileAppearance};
use crate::ui::start::{Start, StartAction, StartOutcome};

impl Start {
    /// Apply `look` to the tile, or to its app everywhere, as one edit.
    pub(super) fn apply_look(&mut self, look: TileAppearance) -> StartOutcome {
        let Some(picker) = self.picker.open.as_mut() else {
            return StartOutcome::unchanged();
        };
        picker.transient = None;
        let edit = self.app_icon_edit(&look).or_else(|| self.hive_icon_edit(&look));
        if let Some(outcome) = edit.or_else(|| self.account_picture_edit(&look)) {
            self.motion.menu_repaint();
            return outcome;
        }
        let Some(PickerSubject::Tile { spot, folder_index }) =
            self.picker.open.as_ref().map(|picker| picker.subject.clone())
        else {
            return StartOutcome::unchanged();
        };
        let address = match spot.inner {
            Some(inner) => self.inner_address(spot.index, inner, folder_index),
            None => self.address_of(spot.index, folder_index),
        };
        let Some(item) = address else {
            return StartOutcome::unchanged();
        };
        self.motion.menu_repaint();
        StartOutcome::action(StartAction::Edit(LayoutEdit::SetAppearance {
            item,
            appearance: look,
        }))
    }

    /// Close the picker, keeping what the tile has.
    pub(super) fn close_picker(&mut self) -> StartOutcome {
        if let Some(outcome) = self.account_picker_kept() {
            return outcome;
        }
        self.picker.open = None;
        self.motion.menu_changed();
        StartOutcome::redraw(true)
    }

    /// Esc: put back what the tile, or its app, had, and close.
    pub(super) fn cancel_picker(&mut self) -> StartOutcome {
        if let Some(outcome) = self.account_picker_cancelled() {
            return outcome;
        }
        let Some(picker) = self.picker.open.as_ref() else {
            return StartOutcome::redraw(true);
        };
        let everywhere = picker.everywhere;
        let original = match (&picker.subject, everywhere) {
            (PickerSubject::App { .. } | PickerSubject::Hive { .. } | PickerSubject::Account { .. }, _) => {
                Some(picker.original.clone())
            }
            (PickerSubject::Tile { .. }, true) => picker.original_app.clone(),
            (PickerSubject::Tile { .. }, false) => Some(picker.original.clone()),
        };
        // A tile showing its app's icon has no look of its own.
        let now = match everywhere {
            true => self.everywhere_look(),
            false => self.picker_tile().map(|tile| match tile.appearance.from_app {
                true => TileAppearance::default(),
                false => tile.appearance,
            }),
        };
        let unchanged = match (&original, &now, everywhere) {
            (Some(was), Some(is), true) => was.icon == is.icon && was.shape == is.shape,
            (was, is, _) => was == is,
        };
        let outcome = match original {
            Some(look) if !unchanged => self.apply_look(look),
            _ => StartOutcome::redraw(true),
        };
        self.picker.open = None;
        self.motion.menu_changed();
        outcome
    }

    /// The system's Open dialog is about to ask for a picture.
    pub(super) fn choose_picture(&mut self) -> StartOutcome {
        if let Some(picker) = self.picker.open.as_mut() {
            picker.status = PickStatus::Idle;
        }
        StartOutcome::action(StartAction::PickPicture)
    }
}
