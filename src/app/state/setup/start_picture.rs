//! The Start button's own picture: handed to every bar as the settings
//! resolve, its pixels asked for once a frame has placed the button, and a
//! new one picked from Settings. The pick goes through the shipped Open
//! dialog, imagery worker and image store: the file is stored and read back
//! first, then one settings step names it, choosing Icon when the logo was
//! shown. After each frame of the main bar, its Start button as laid out goes
//! to the Start button page's preview.

// -- Crate Imports --
use super::super::AppState;
use super::super::bar_parts::main_showing;
use super::super::imagery::Priority;
use super::super::imagery_work::{ImageryJob, ImageryWork};
use super::super::picture_words::{NO_FOLDER, NOT_NOW};
use super::super::settings_window::Pane;
use crate::config::{BarModule, Edit, StartButtonMode, TileIcon};
use crate::render::DpiScale;
use crate::ui::{StartPicture, StartSlice};
use crate::ui::copy::Phrase;
use crate::ui::settings_copy as copy;

/// The imagery job key a Start button picture's import travels under;
/// Start's own picker imports under 0.
pub(in crate::app::state) const START_BUTTON_IMPORT: u64 = 1;
/// The longest side the picture is stored at: a fill at 400 percent zoom
/// still has pixels to spare.
const STORED_SIDE: u32 = 512;

impl AppState {
    /// Give every bar the picture the settings name for the Start button.
    pub(in crate::app::state) fn apply_start_picture(&mut self) {
        let picture = StartPicture::of(&self.settings.effective.look.start_button);
        for bar_instance in &self.bars {
            if bar_instance.bar.set_start_picture(picture.clone()) {
                bar_instance.handle.invalidate_all();
            }
        }
    }

    /// After a frame of bar `index`: the pictures its status elements placed
    /// are asked for; a bar that drew without the Start button's current
    /// picture (one just built) draws again with it; otherwise the pixels of
    /// the picture the frame placed are asked for.
    pub(in crate::app::state) fn follow_bar_pictures(&mut self, index: usize) {
        self.request_bar_images(index);
        self.follow_tray_drawn(index);
        let picture = StartPicture::of(&self.settings.effective.look.start_button);
        let Some(bar_instance) = self.bars.get(index) else {
            return;
        };
        if bar_instance.bar.set_start_picture(picture) {
            bar_instance.handle.invalidate_all();
            return;
        }
        self.follow_start_slice(index);
        let Some(bar_instance) = self.bars.get(index) else {
            return;
        };
        let scale = DpiScale::from_dots_per_inch(bar_instance.dpi);
        let bar = &bar_instance.bar;
        let requests: Vec<_> = [bar.wanted_start_picture(scale), bar.grown_start_picture(scale)].into_iter().flatten().collect();
        if requests.is_empty() {
            return;
        }
        for request in &requests {
            if !self.windows.bar_icon_keys.contains(&request.key) {
                self.windows.bar_icon_keys.push(request.key);
            }
        }
        self.request_icons(requests);
    }

    /// The main bar's Start button as it last laid it out, or, while the bar
    /// is popped out and hidden, as it lays it out now without painting.
    pub(in crate::app::state) fn main_start_slice(&self) -> Option<StartSlice> {
        let main = &self.bars[main_showing(&self.bars, BarModule::StartButton)?];
        if main.pop.as_ref().is_some_and(|pop| pop.is_hidden()) {
            main.bar.laid_out_start_slice()
        } else {
            main.bar.start_slice()
        }
    }

    /// After a frame of bar `index`, or its turn while hidden: when it is the
    /// main bar, the Start button page's preview follows its Start button,
    /// and Settings draws again only when that changed.
    pub(in crate::app::state) fn follow_start_slice(&mut self, index: usize) {
        if main_showing(&self.bars, BarModule::StartButton) != Some(index) {
            return;
        }
        let slice = self.main_start_slice();
        let Some(instance) = self.settings_app.pane_mut(Pane::Settings) else {
            return;
        };
        if instance.view.set_start_slice(slice) {
            instance.handle.invalidate_all();
        }
    }

    /// A picture was picked for the Start button: store it on the worker.
    pub(in crate::app::state) fn import_start_button_picture(&mut self, path: std::path::PathBuf) {
        let Some(folder) = self.runs.images_folder.clone() else {
            self.announce_in_settings(Phrase::new(NO_FOLDER), None);
            return;
        };
        let job = ImageryJob {
            key: START_BUTTON_IMPORT,
            work: ImageryWork::Import {
                path,
                folder,
                longest_side: STORED_SIDE,
            },
        };
        let sent = self.workers.imagery.as_mut().is_some_and(|imagery| imagery.ask(job, Priority::Bar));
        if !sent {
            self.announce_in_settings(Phrase::new(NOT_NOW), None);
        }
    }

    /// The Start button's picture is stored, or was refused: name it in one
    /// step, or say why not.
    pub(in crate::app::state) fn on_start_button_imported(&mut self, imported: Result<String, Phrase>) {
        let name = match imported {
            Ok(name) => name,
            Err(reason) => {
                self.announce_in_settings(reason, None);
                return;
            }
        };
        let mut edits = vec![Edit::StartButtonIcon(TileIcon::Image(name))];
        if self.settings.effective.look.start_button.mode == StartButtonMode::Logo {
            edits.push(Edit::StartButton(StartButtonMode::Icon));
        }
        let label = Phrase::new(copy::STEP_START_BUTTON_PICTURE);
        let operations = edits.iter().map(Edit::operation).collect();
        if let Some(serial) = self.commit_settings_change(label.clone(), operations, None, None) {
            let line = Phrase::new(copy::STEP_DONE).with_phrase("step", label);
            self.announce_with_undo(line, serial);
        }
    }
}
