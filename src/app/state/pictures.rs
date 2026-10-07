//! Picking a picture for a tile. The system's Open dialog is modal to Start
//! and pumps messages, so it runs outside every handler; while it is up Start
//! stays, refusing every hide but the app's exit, since hiding a dialog's
//! owner would strand the dialog. When it closes, Start hides if another
//! window took the foreground meanwhile; otherwise the picked file goes to
//! the imagery worker to be checked, shrunk and stored, and the picker puts
//! the stored picture on the tile.

// -- Std Imports --
use std::rc::Rc;
use std::time::Instant;

// -- Crate Imports --
use super::AppState;
use super::imagery_work::{ImageryJob, ImageryWork};
use crate::platform::{SystemEvent, pick_picture};

/// The longest side a picture is stored at, and at for a large tile's fill.
const STORED_SIDE: u32 = 512;
const STORED_SIDE_LARGE: u32 = 1024;

impl AppState {
    /// Show the Open dialog over Start, outside the handler.
    pub(super) fn pick_picture(&mut self) {
        if self.runs.dialog_open.get() {
            return;
        }
        let owner = self.start.handle;
        let open = Rc::clone(&self.runs.dialog_open);
        let slot = Rc::clone(&self.runs.picked);
        let poster = self.host.handle().worker_poster();
        open.set(true);
        let scheduled = self.host.handle().run_outside_handler(move || {
            let picked = pick_picture(owner).map_err(|error| error.to_string());
            open.set(false);
            *slot.borrow_mut() = Some(picked);
            let _ = poster.post_signal(SystemEvent::WorkResultsReady);
        });
        if let Err(error) = scheduled {
            self.runs.dialog_open.set(false);
            eprintln!("hexway: the Open dialog could not be shown: {error}");
        }
    }

    /// The Open dialog closed: import what it picked.
    pub(super) fn drain_picked(&mut self) {
        let picked = self.runs.picked.borrow_mut().take();
        let Some(picked) = picked else {
            return;
        };
        if self.start.visible && !self.start.handle.is_foreground() {
            self.hide_start_now();
            return;
        }
        let path = match picked {
            Ok(Some(path)) => path,
            Ok(None) => return,
            Err(error) => {
                eprintln!("hexway: {error}");
                self.on_picture_imported(Err("The Open dialog could not be shown.".to_owned()));
                return;
            }
        };
        let Some(folder) = self.runs.images_folder.clone() else {
            self.on_picture_imported(Err(
                "Pictures have no folder to go to (APPDATA is unset).".to_owned()
            ));
            return;
        };
        let longest_side = if self.start.start.picker_wants_large() {
            STORED_SIDE_LARGE
        } else {
            STORED_SIDE
        };
        let job = ImageryJob {
            key: 0,
            work: ImageryWork::Import {
                path,
                folder,
                longest_side,
            },
        };
        let sent = self
            .workers
            .imagery
            .as_ref()
            .is_some_and(|imagery| imagery.worker.request(job));
        if !sent {
            self.on_picture_imported(Err("Pictures cannot be read right now.".to_owned()));
            return;
        }
        if self.start.start.picture_preparing() && self.start.visible {
            self.start.handle.invalidate_all();
        }
    }

    /// A picked picture is stored, or was refused: the picker shows it.
    pub(super) fn on_picture_imported(&mut self, imported: Result<String, String>) {
        if let Err(reason) = &imported {
            eprintln!("hexway: the picture was not used: {reason}");
        }
        if !self.start.visible {
            return;
        }
        let outcome = self.start.start.picture_imported(imported, Instant::now());
        self.act_on_start_outcome(outcome);
    }
}
