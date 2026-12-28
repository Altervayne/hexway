//! The thumbnails asked for the shelf's files. One is kept under its file's
//! path, write time, size and drawn size; it is held in memory alone, at most
//! the device's image budget, and freed once its file leaves the shelf, is
//! seen to have changed, or is far from what the open card shows.

// -- Std Imports --
use std::ops::Range;
use std::path::{Path, PathBuf};

// -- Crate Imports --
use super::super::AppState;
use super::super::imagery_work::{ImageryJob, ImageryWork};
use super::ShelfSide;
use crate::platform::{PathPresence, SeenFile};
use crate::render::DpiScale;
use crate::ui::{FileVersion, IconOf, IconRequest};

/// Each thumbnail asked for and not freed: its key and what it is of,
/// and the places on the shelf they were last asked for.
#[derive(Default)]
pub(super) struct Thumbnails {
    held: Vec<(u64, FileVersion)>,
    near: Option<Range<usize>>,
}

impl Thumbnails {
    /// Note the thumbnails among `wanted`, and return the keys of those they
    /// take the place of: the same file's, at another size or as it was.
    fn note(&mut self, wanted: &[IconRequest]) -> Vec<u64> {
        let mut replaced = Vec::new();
        for request in wanted {
            let IconOf::Thumbnail { file, .. } = &request.of else {
                continue;
            };
            let old = |(key, held): &(u64, FileVersion)| held.path == file.path && *key != request.key;
            replaced.extend(self.held.iter().filter(|held| old(held)).map(|(key, _)| *key));
            self.held.retain(|held| !old(held));
            if !self.holds(request.key) {
                self.held.push((request.key, file.clone()));
            }
        }
        replaced
    }

    fn holds(&self, key: u64) -> bool {
        self.held.iter().any(|(held, _)| *held == key)
    }

    /// Let go of those whose file is not among `shelf`, or that `seen`
    /// finds changed or gone, and return their keys. A file nothing answered
    /// for keeps its own.
    fn free(&mut self, shelf: &[PathBuf], seen: &[(PathBuf, SeenFile)]) -> Vec<u64> {
        let over = |FileVersion { path, written, bytes }: &FileVersion| {
            let path = Path::new(path);
            let changed = seen.iter().find(|(looked, _)| looked == path).is_some_and(|(_, seen)| match seen.presence {
                PathPresence::Present => (seen.written, seen.bytes) != (Some(*written), Some(*bytes)),
                PathPresence::Missing | PathPresence::Folder => true,
                PathPresence::DriveUnavailable | PathPresence::Unknown => false,
            });
            changed || !shelf.iter().any(|kept| kept == path)
        };
        let gone = self.held.iter().filter(|(_, of)| over(of)).map(|(key, _)| *key).collect();
        self.held.retain(|(_, of)| !over(of));
        gone
    }
}

impl ShelfSide {
    /// The places of the files the open card shows, or may next.
    fn files_near(&self) -> Option<Range<usize>> {
        self.notch.as_ref().and_then(|instance| instance.notch.near(DpiScale::from_dots_per_inch(instance.dpi)))
    }
}

impl AppState {
    /// Ask for what the open card shows, after freeing the thumbnails whose
    /// files left or changed, or are far from what it shows.
    pub(super) fn follow_shelf_images(&mut self) {
        let near = self.shelf.files_near();
        let mut paths = self.shelf.paths();
        if let Some(near) = &near {
            paths = paths.drain(near.start.min(paths.len())..near.end.min(paths.len())).collect();
        }
        let gone = self.shelf.thumbnails.free(&paths, &self.shelf.seen);
        self.retire_window_icons(&gone);
        self.request_shelf_icons();
    }

    /// The open card may have moved on along the shelf: see to the images of
    /// the files that came near.
    pub(super) fn follow_shelf_run(&mut self) {
        let near = self.shelf.files_near();
        if near.is_some() && near != self.shelf.thumbnails.near {
            self.follow_shelf_images();
        }
    }

    pub(super) fn request_shelf_icons(&mut self) {
        self.shelf.thumbnails.near = self.shelf.files_near();
        let wanted = self.shelf.notch.as_ref().map(|instance| instance.notch.icon_requests(DpiScale::from_dots_per_inch(instance.dpi)));
        if let Some(wanted) = wanted.filter(|wanted| !wanted.is_empty()) {
            let replaced = self.shelf.thumbnails.note(&wanted);
            self.retire_window_icons(&replaced);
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
    use super::{FileVersion, IconOf, IconRequest, PathBuf, PathPresence, SeenFile, Thumbnails};

    fn request(key: u64, path: &str) -> IconRequest {
        let file = FileVersion { path: path.to_owned(), written: 1, bytes: 9 };
        IconRequest { key, of: IconOf::Thumbnail { file, height: 112 }, pixels: 160 }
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

    #[test]
    fn a_thumbnail_asked_at_another_size_takes_the_place_of_the_one_before() {
        let mut held = Thumbnails::default();
        assert!(held.note(&[request(1, r"C:\a.png"), request(2, r"C:\b.png")]).is_empty());
        assert!(held.note(&[request(1, r"C:\a.png")]).is_empty(), "the same again");
        assert_eq!(held.note(&[request(3, r"C:\a.png")]), [1]);
        assert!(held.holds(3) && held.holds(2) && !held.holds(1));
    }
}
