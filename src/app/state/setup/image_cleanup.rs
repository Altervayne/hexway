//! Unused pictures moved aside and put back, from the Pictures rows. The
//! names in use are gathered from everything that lives in memory (the
//! settings as they are now, `config.ini`, and every step any history could
//! walk), and the worker adds what the files of the settings folder and the
//! save points name before it moves anything. A picture named while the
//! sweep ran, by a pick or an undo, comes back as soon as the sweep reports.
//! Nothing happens at startup: only the person's press moves a picture, or
//! deletes one held past its days, and every line says how many went.

// -- Crate Imports --
use super::super::AppState;
use super::setup_io::SetupIoJob;
use crate::config::{
    ImageRestore, ImageSweep, default_config_path, default_held_images_folder, image_places, used_image_names,
};
use crate::ui::copy::Phrase;
use crate::ui::settings_copy as copy;

impl AppState {
    /// Move the pictures nothing uses aside, on the worker.
    pub(in crate::app::state) fn remove_unused_pictures(&mut self) {
        let (Some(images), Some(held)) = (self.runs.images_folder.clone(), default_held_images_folder())
        else {
            self.announce_in_settings(Phrase::new(copy::PICTURES_NOT_MOVED), None);
            return;
        };
        let job = SetupIoJob::RemoveUnusedImages {
            images,
            held,
            used: self.pictures_in_use(),
            places: image_places(self.settings.paths.as_ref(), default_config_path()),
        };
        if !self.run_setup_io(job) {
            self.announce_in_settings(Phrase::new(copy::PICTURES_NOT_MOVED), None);
        }
    }

    /// Put the removed pictures back, on the worker.
    pub(in crate::app::state) fn restore_pictures(&mut self) {
        self.restore_pictures_named(None);
    }

    /// Put back every removed picture, or those of `only`.
    fn restore_pictures_named(&mut self, only: Option<Vec<String>>) {
        let (Some(images), Some(held)) = (self.runs.images_folder.clone(), default_held_images_folder())
        else {
            self.announce_in_settings(Phrase::new(copy::PICTURES_NOT_MOVED), None);
            return;
        };
        if !self.run_setup_io(SetupIoJob::RestoreImages { images, held, only }) {
            self.announce_in_settings(Phrase::new(copy::PICTURES_NOT_MOVED), None);
        }
    }

    /// Every picture the settings, `config.ini` as it applied and every
    /// history step name.
    fn pictures_in_use(&self) -> Vec<String> {
        let histories = [
            self.start_history.held_image_names(),
            self.windows.bar_history.held_image_names(),
            self.settings_app.history.held_image_names(),
        ];
        used_image_names(
            self.settings.session.store(),
            self.settings.config_file_bytes.as_deref(),
            &histories,
        )
    }

    /// The worker moved the unused pictures aside, or could not. Any it moved
    /// that something names by now goes straight back.
    pub(in crate::app::state) fn on_images_removed(&mut self, swept: Result<ImageSweep, String>) {
        let sweep = match swept {
            Ok(sweep) => sweep,
            Err(error) => {
                eprintln!("hexway: unused pictures were not moved: {error}");
                self.announce_in_settings(Phrase::new(copy::PICTURES_NOT_MOVED), None);
                return;
            }
        };
        let in_use = self.pictures_in_use();
        let (named, moved): (Vec<String>, Vec<String>) =
            sweep.moved.into_iter().partition(|name| in_use.contains(name));
        let line = if moved.is_empty() {
            Phrase::new(copy::PICTURES_NONE_UNUSED)
        } else {
            Phrase::counted(copy::PICTURES_MOVED, moved.len())
        };
        self.announce_in_settings(with_expired(line, sweep.expired), None);
        if !named.is_empty() {
            self.restore_pictures_named(Some(named));
        }
    }

    /// The worker put the removed pictures back, or could not. Pictures the
    /// sweep's own check brought back say nothing unless one stayed aside.
    pub(in crate::app::state) fn on_images_restored(
        &mut self,
        restored: Result<ImageRestore, String>,
        asked: bool,
    ) {
        let restore = match restored {
            Ok(restore) => restore,
            Err(error) => {
                eprintln!("hexway: removed pictures were not put back: {error}");
                self.announce_in_settings(Phrase::new(copy::PICTURES_NOT_MOVED), None);
                return;
            }
        };
        if !asked && restore.kept == 0 && restore.failed == 0 {
            return;
        }
        let line = if restore.failed > 0 {
            Phrase::counted(copy::PICTURES_NOT_RESTORED, restore.failed)
        } else if restore.kept > 0 {
            Phrase::counted(copy::PICTURES_KEPT_ASIDE, restore.kept)
        } else if restore.restored > 0 {
            Phrase::counted(copy::PICTURES_RESTORED, restore.restored)
        } else {
            Phrase::new(copy::PICTURES_NONE_HELD)
        };
        self.announce_in_settings(with_expired(line, restore.expired), None);
    }
}

/// `line`, followed by how many held pictures were deleted when any were.
fn with_expired(line: Phrase, expired: usize) -> Phrase {
    if expired == 0 {
        return line;
    }
    Phrase::counted(copy::PICTURES_EXPIRED, expired).with_phrase("line", line)
}
