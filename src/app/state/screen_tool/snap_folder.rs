//! "Choose a folder..." on Hexsnap's chip, for a capture that was not
//! saved. The capture is held apart from the chip while the dialog is up,
//! bound to it, so a newer capture's chip or the chip's close neither swaps
//! nor drops it. A folder the products keep their own files in is refused as
//! a written one is, and the chip offers the choice again; a dialog closed
//! with no folder shows the capture's chip again, so it is never lost.

// -- Std Imports --
use std::path::PathBuf;

// -- Crate Imports --
use super::super::AppState;
use super::super::setup::PathUse;
use super::snap_lines::capture_face;
use crate::config::picked_folder;
use crate::ui::copy::SNAP_FOLDER_REFUSED;
use crate::ui::{ChipFace, PathKind};

impl AppState {
    /// The chip's "Choose a folder...": its capture is held for the dialog.
    pub(super) fn choose_capture_folder(&mut self) {
        if self.runs.dialog_open.get() {
            return;
        }
        let Some(kept) = self.screen_tool.snap_chip.kept.take() else {
            return;
        };
        self.screen_tool.snap_chip.choosing = Some(kept);
        self.pick_path_for(PathUse::CaptureFolder, PathKind::Folder);
        if !self.runs.dialog_open.get() {
            self.capture_folder_closed();
        }
    }

    /// The dialog picked `folder` for the capture it was opened for.
    pub(in crate::app::state) fn save_kept_capture_in(&mut self, folder: PathBuf) {
        let Some(kept) = self.screen_tool.snap_chip.choosing.take() else {
            return;
        };
        match picked_folder(&folder) {
            Ok(folder) => self.save_capture_into(kept, folder),
            Err(refusal) => {
                eprintln!("hexway: the folder picked for the capture is not used: {refusal}");
                let mut face = capture_face(&kept.outcome, self.catalog());
                if let ChipFace::Card { detail, .. } = &mut face {
                    *detail = self.catalog().text(SNAP_FOLDER_REFUSED).to_owned();
                }
                self.show_held_capture(kept, face);
            }
        }
    }

    /// The dialog closed with no folder: the capture's chip shows again.
    pub(in crate::app::state) fn capture_folder_closed(&mut self) {
        let Some(kept) = self.screen_tool.snap_chip.choosing.take() else {
            return;
        };
        let face = capture_face(&kept.outcome, self.catalog());
        self.show_held_capture(kept, face);
    }

    fn show_held_capture(&mut self, kept: super::snap_capture::KeptCapture, face: ChipFace) {
        let Some(screen) = self.screen_tool.snap_chip.screen else {
            return eprintln!("hexway: the capture's chip has no screen to show on; it stays on the clipboard");
        };
        self.hide_snap_chip();
        self.screen_tool.snap_chip.kept = Some(kept);
        self.show_snap_chip(face, screen, false);
    }
}
