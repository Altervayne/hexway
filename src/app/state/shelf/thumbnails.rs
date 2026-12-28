//! The thumbnails asked for the shelf's files. One is kept under its file's
//! path, write time, size and drawn size; it is held in memory alone, at most
//! the device's image budget, and freed once its file leaves the shelf or is
//! seen to have changed.

// -- Std Imports --
use std::path::{Path, PathBuf};

// -- Crate Imports --
use super::super::AppState;
use super::super::imagery_work::{ImageryJob, ImageryWork};
use crate::platform::{PathPresence, SeenFile};
use crate::ui::{IconOf, IconRequest};

/// Each thumbnail asked for and not freed: its key and what it is of.
#[derive(Default)]
pub(super) struct Thumbnails(Vec<(u64, IconOf)>);

impl Thumbnails {
    /// Note the thumbnails among `wanted`.
    fn note(&mut self, wanted: &[IconRequest]) {
        for request in wanted.iter().filter(|request| matches!(request.of, IconOf::Thumbnail { .. })) {
            if !self.holds(request.key) {
                self.0.push((request.key, request.of.clone()));
            }
        }
    }

    fn holds(&self, key: u64) -> bool {
        self.0.iter().any(|(held, _)| *held == key)
    }

    /// Let go of those whose file is no longer among `shelf`, or that `seen`
    /// finds changed or gone, and return their keys. A file nothing answered
    /// for keeps its own.
    fn free(&mut self, shelf: &[PathBuf], seen: &[(PathBuf, SeenFile)]) -> Vec<u64> {
        let over = |of: &IconOf| {
            let IconOf::Thumbnail { path, written, bytes } = of else {
                return true;
            };
            let path = Path::new(path);
            let changed = seen.iter().find(|(looked, _)| looked == path).is_some_and(|(_, seen)| match seen.presence {
                PathPresence::Present => (seen.written, seen.bytes) != (Some(*written), Some(*bytes)),
                PathPresence::Missing | PathPresence::Folder => true,
                PathPresence::DriveUnavailable | PathPresence::Unknown => false,
            });
            changed || !shelf.iter().any(|kept| kept == path)
        };
        let gone = self.0.iter().filter(|(_, of)| over(of)).map(|(key, _)| *key).collect();
        self.0.retain(|(_, of)| !over(of));
        gone
    }
}

impl AppState {
    /// Ask for what the open card shows, after freeing the thumbnails whose
    /// files left or changed.
    pub(super) fn follow_shelf_images(&mut self) {
        let paths = self.shelf.paths();
        let gone = self.shelf.thumbnails.free(&paths, &self.shelf.seen);
        self.retire_window_icons(&gone);
        self.request_shelf_icons();
    }

    pub(super) fn request_shelf_icons(&mut self) {
        let wanted = self.shelf.notch.as_ref().map(|instance| instance.notch.icon_requests(crate::render::DpiScale::from_dots_per_inch(instance.dpi)));
        if let Some(wanted) = wanted.filter(|wanted| !wanted.is_empty()) {
            self.shelf.thumbnails.note(&wanted);
            self.request_icons(wanted);
        }
    }

    /// Free every thumbnail: the notch is taken away.
    pub(super) fn free_shelf_thumbnails(&mut self) {
        let gone = self.shelf.thumbnails.free(&[], &[]);
        self.retire_window_icons(&gone);
    }

    /// Whether `job` is a thumbnail freed while it was out, whose pixels are
    /// of no use.
    pub(in crate::app::state) fn thumbnail_freed(&self, job: &ImageryJob) -> bool {
        matches!(job.work, ImageryWork::Thumbnail { .. }) && !self.shelf.thumbnails.holds(job.key)
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{IconOf, IconRequest, PathBuf, PathPresence, SeenFile, Thumbnails};

    fn request(key: u64, path: &str) -> IconRequest {
        let of = IconOf::Thumbnail { path: path.to_owned(), written: 1, bytes: 9 };
        IconRequest { key, of, pixels: 48 }
    }

    #[test]
    fn a_thumbnail_is_freed_when_its_file_leaves_or_changes_and_kept_while_nothing_answers() {
        let asked = [request(1, r"C:\a.png"), request(2, r"C:\b.png"), request(3, r"C:\c.png")];
        let mut held = Thumbnails::default();
        held.note(&asked);
        let shelf: Vec<PathBuf> = [r"C:\a.png", r"C:\b.png"].map(PathBuf::from).to_vec();
        let seen = |presence, written| SeenFile { presence, bytes: Some(9), written };
        let unanswered = [(shelf[0].clone(), seen(PathPresence::Unknown, None)), (shelf[1].clone(), seen(PathPresence::Present, Some(1)))];
        assert_eq!(held.free(&shelf, &unanswered), [asked[2].key], "off the shelf");
        let changed = [(shelf[1].clone(), seen(PathPresence::Present, Some(2)))];
        assert_eq!(held.free(&shelf, &changed), [asked[1].key]);
        assert!(held.holds(asked[0].key) && !held.holds(asked[1].key));
        assert_eq!(held.free(&[], &[]), [asked[0].key]);
    }
}
