//! What goes from the staging folders once a run is over: what its undo kept,
//! every old program, or all but a version that can still be put back.

// -- Crate Imports --
use super::facts::{PREVIOUS, REPLACED};
use super::staging::{Staging, file_names};
use super::way_back::WayBack;
use crate::app::install_folder::KEPT_RECORD_NAME;
use crate::app::uninstall::is_link;

impl Staging {
    /// Remove what the undo kept and its emptied folder, best effort.
    pub(super) fn clean_previous(&self) {
        self.clean(self.undo);
    }

    /// Remove every old program: the undo's, and a version kept to go back to.
    pub(super) fn clean_all(&self) {
        [PREVIOUS, REPLACED].iter().for_each(|kept| self.clean(kept));
    }

    /// End a run whose new version did not prove itself yet: the undo's own
    /// files go, a version that can be put back stays, and so do the only
    /// copies an undo that did not land left.
    pub(super) fn keep_way_back(&self) {
        self.unstage();
        if !self.stuck && (self.leaves_kept() || WayBack::kept_in(&self.folder).is_none()) {
            self.clean_previous();
        }
    }

    fn clean(&self, kept: &str) {
        let folder = self.folder.join(kept);
        if std::fs::symlink_metadata(&folder).is_ok_and(|metadata| is_link(&metadata)) {
            return;
        }
        for name in file_names().chain([KEPT_RECORD_NAME]) {
            let _ = std::fs::remove_file(folder.join(name));
        }
        let _ = std::fs::remove_dir(&folder);
    }
}
