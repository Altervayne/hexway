//! The history's own thumbnails, never the shell's: one master per entry and
//! revision, `thumbnails\<id>-<rev>.png` beside the store, small enough for
//! the largest well it fills and never larger than its source. A master is
//! written to a temporary file and renamed into place, so a reader never
//! meets half of one, and a write that fails leaves no temporary file. What
//! deletes a master is decided here per event: a file found missing takes
//! its thumbnails with it, and so does a file found changed, up to the
//! revision its entry was read at (its thumbnail would show pixels the file
//! no longer holds; a false change only costs a rebuild from the file as it
//! is); an editor's save takes the older
//! revisions; a drive not connected or a file never checked keeps
//! everything, since the file may come back as it was. Remove and Clear
//! delete thumbnails with their entries, and the payload cap with the image
//! it drops (`removal`).

// -- Std Imports --
use std::io;
use std::path::{Path, PathBuf};

// -- Crate Imports --
use super::entry_id::EntryId;
use super::file_state::FileState;
use super::removal::files_by_id;
use super::spool::write_through_temporary;

/// The folder the thumbnails sit in, beside the store.
pub(super) const THUMBNAIL_FOLDER_NAME: &str = "thumbnails";
/// The box a master fits, in pixels: the detail pane's 256 x 160 DIP well
/// at 300 percent.
pub const MASTER_BOX: (u32, u32) = (768, 480);

/// What may delete an entry's masters.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BurnEvent {
    /// The entry's file was checked and is in `state`; `rev` is the
    /// thumbnail revision the entry had as it was read. Every check burns
    /// the revisions below it, which an editor's save cut short left. A
    /// changed file burns it too, and none above it: an editor may have
    /// written that one before its update reached the store.
    Checked { state: FileState, rev: u32 },
    /// An editor saved over the file: its thumbnail is now revision `to`.
    RevRaised { to: u32 },
}

/// The thumbnails folder of the store in `folder`.
pub fn thumbnail_folder(folder: &Path) -> PathBuf {
    folder.join(THUMBNAIL_FOLDER_NAME)
}

/// Where entry `id`'s master of revision `rev` lives.
pub fn master_path(folder: &Path, id: &EntryId, rev: u32) -> PathBuf {
    thumbnail_folder(folder).join(format!("{id}-{rev}.png"))
}

/// The size a `width` by `height` picture takes inside `box_size`, its shape
/// kept, never enlarged, and never below one pixel a side.
pub fn fit_within((width, height): (u32, u32), (box_width, box_height): (u32, u32)) -> (u32, u32) {
    let (width, height) = (width.max(1), height.max(1));
    let scale = (f64::from(box_width) / f64::from(width)).min(f64::from(box_height) / f64::from(height)).min(1.0);
    let fit = |side: u32, limit: u32| ((f64::from(side) * scale).round() as u32).clamp(1, limit.max(1));
    (fit(width, box_width), fit(height, box_height))
}

/// The size of the master of a `width` by `height` capture.
pub fn master_size(size: (u32, u32)) -> (u32, u32) {
    fit_within(size, MASTER_BOX)
}

/// Write `png` as entry `id`'s master of revision `rev` beside the store in
/// `folder`, through a temporary file, replacing one already there.
pub fn write_master(folder: &Path, id: &EntryId, rev: u32, png: &[u8]) -> io::Result<PathBuf> {
    let path = master_path(folder, id, rev);
    std::fs::create_dir_all(thumbnail_folder(folder))?;
    write_through_temporary(&path, png)?;
    Ok(path)
}

/// The revisions of entry `id`'s masters on disk beside the store in
/// `folder`; a temporary file is none.
pub fn master_revisions(folder: &Path, id: &EntryId) -> Vec<u32> {
    let revision = |rest: &str| rest.strip_prefix('-')?.strip_suffix(".png")?.parse::<u32>().ok();
    let mut revisions: Vec<u32> = files_by_id(&thumbnail_folder(folder))
        .into_iter()
        .filter(|(held, _, _)| held == id)
        .filter_map(|(_, rest, _)| revision(&rest))
        .collect();
    revisions.sort_unstable();
    revisions
}

/// The revisions among `kept` that `event` deletes.
pub fn burn_list(event: &BurnEvent, kept: &[u32]) -> Vec<u32> {
    match event {
        BurnEvent::Checked { state: FileState::Missing, .. } => kept.to_vec(),
        BurnEvent::Checked { state: FileState::Changed { .. }, rev } => kept.iter().copied().filter(|kept| kept <= rev).collect(),
        BurnEvent::Checked {
            state: FileState::Present | FileState::Moved(_) | FileState::DriveAbsent | FileState::NotChecked,
            rev: to,
        }
        | BurnEvent::RevRaised { to } => kept.iter().copied().filter(|rev| rev < to).collect(),
    }
}

/// Delete what `event` burns of entry `id`'s masters beside the store in
/// `folder`; how many went. A delete that fails (a file held open) is left
/// for the next event, or for the entry's removal.
pub fn burn_masters(folder: &Path, id: &EntryId, event: &BurnEvent) -> usize {
    let burnt = burn_list(event, &master_revisions(folder, id));
    burnt.into_iter().filter(|rev| std::fs::remove_file(master_path(folder, id, *rev)).is_ok()).count()
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{BurnEvent, MASTER_BOX, burn_list, burn_masters, fit_within, master_path, master_revisions, master_size, write_master};
    use crate::config::module_history::{EntryId, FileState};
    use crate::config::scratch::ScratchDirectory;
    use std::path::{Path, PathBuf};

    fn id(counter: u16) -> EntryId {
        EntryId::from_parts(1_794_235_924, 0x1A2C, counter).expect("in range")
    }

    #[test]
    fn a_master_is_named_by_its_entry_and_revision() {
        let folder = Path::new(r"C:\scratch\history");
        assert_eq!(master_path(folder, &id(1), 0), Path::new(r"C:\scratch\history\thumbnails\20261109-145204-00001a2c-0001-0.png"));
        assert_eq!(master_path(folder, &id(1), 12).file_name().unwrap(), "20261109-145204-00001a2c-0001-12.png");
    }

    #[test]
    fn a_master_fits_768_by_480_keeps_its_shape_and_is_never_enlarged() {
        assert_eq!(MASTER_BOX, (768, 480));
        assert_eq!(master_size((3840, 2160)), (768, 432), "wide: the width decides");
        assert_eq!(master_size((1080, 1920)), (270, 480), "tall: the height decides");
        assert_eq!(master_size((1536, 960)), (768, 480), "the box's own shape fills it");
        assert_eq!(master_size((640, 360)), (640, 360), "smaller: kept as it is");
        assert_eq!(master_size((20_000, 2)), (768, 1), "never below a pixel");
        assert_eq!(master_size((0, 0)), (1, 1));
        assert_eq!(fit_within((1920, 1080), (192, 120)), (192, 108), "a well at 300 percent");
        assert_eq!(fit_within((1920, 1080), (0, 0)), (1, 1));
    }

    #[test]
    fn each_event_burns_only_what_it_must() {
        let kept = [0, 1, 2];
        let checked = |state: FileState| burn_list(&BurnEvent::Checked { state, rev: 2 }, &kept);
        assert_eq!(checked(FileState::Missing), [0, 1, 2], "a missing file takes every thumbnail");
        let changed_at = |rev| burn_list(&BurnEvent::Checked { state: FileState::Changed { now_at: None }, rev }, &kept);
        assert_eq!(changed_at(1), [0, 1], "an editor's newer master, not read yet, stays");
        let missing_at = burn_list(&BurnEvent::Checked { state: FileState::Missing, rev: 1 }, &kept);
        assert_eq!(missing_at, [0, 1, 2], "a missing file takes even the newer one");
        assert_eq!(checked(FileState::DriveAbsent), [0, 1], "the drive may come back: only what a cut save left goes");
        assert_eq!(checked(FileState::NotChecked), [0, 1], "never decided: the current revision stays");
        assert_eq!(checked(FileState::Present), [0, 1]);
        assert_eq!(checked(FileState::Moved(PathBuf::from(r"D:\b.png"))), [0, 1]);
        let present_at = |rev| burn_list(&BurnEvent::Checked { state: FileState::Present, rev }, &kept);
        assert!(present_at(0).is_empty(), "never edited: nothing is below it");
        assert_eq!(checked(FileState::Changed { now_at: None }), [0, 1, 2], "a changed file takes the old pixels with it");
        assert_eq!(checked(FileState::Changed { now_at: Some(PathBuf::from(r"D:\b.png")) }), [0, 1, 2]);
        assert_eq!(burn_list(&BurnEvent::RevRaised { to: 2 }, &kept), [0, 1], "the older revisions go");
        assert!(burn_list(&BurnEvent::RevRaised { to: 0 }, &kept).is_empty());
    }

    #[test]
    fn masters_are_written_in_place_and_burnt_from_disk() {
        let scratch = ScratchDirectory::new("module_history_masters");
        let path = write_master(&scratch.path, &id(1), 0, b"\x89PNG first").expect("written");
        assert_eq!(path, master_path(&scratch.path, &id(1), 0));
        write_master(&scratch.path, &id(1), 0, b"\x89PNG again").expect("replaced");
        assert_eq!(std::fs::read(&path).unwrap(), b"\x89PNG again");
        write_master(&scratch.path, &id(1), 3, b"\x89PNG rev 3").expect("written");
        write_master(&scratch.path, &id(2), 0, b"\x89PNG other").expect("written");
        let half_written = format!("{}.tmp", path.display());
        std::fs::write(half_written, b"half").unwrap();
        assert_eq!(master_revisions(&scratch.path, &id(1)), [0, 3], "a temporary file is no revision");
        assert_eq!(burn_masters(&scratch.path, &id(1), &BurnEvent::Checked { state: FileState::DriveAbsent, rev: 0 }), 0);
        assert_eq!(burn_masters(&scratch.path, &id(1), &BurnEvent::RevRaised { to: 3 }), 1);
        assert_eq!(master_revisions(&scratch.path, &id(1)), [3]);
        write_master(&scratch.path, &id(1), 2, b"\x89PNG left by a cut save").expect("written");
        assert_eq!(burn_masters(&scratch.path, &id(1), &BurnEvent::Checked { state: FileState::Present, rev: 3 }), 1);
        assert_eq!(master_revisions(&scratch.path, &id(1)), [3], "a check burns what is below the entry's revision");
        assert_eq!(burn_masters(&scratch.path, &id(1), &BurnEvent::Checked { state: FileState::Missing, rev: 0 }), 1);
        assert!(master_revisions(&scratch.path, &id(1)).is_empty());
        assert_eq!(master_revisions(&scratch.path, &id(2)), [0], "another entry's master stays");
    }

    #[test]
    fn a_master_that_cannot_be_moved_into_place_leaves_no_temporary_file() {
        let scratch = ScratchDirectory::new("module_history_master_failed");
        // A folder where the master goes: the rename over it fails.
        std::fs::create_dir_all(master_path(&scratch.path, &id(1), 0)).unwrap();
        assert!(write_master(&scratch.path, &id(1), 0, b"\x89PNG").is_err());
        let left: Vec<_> = std::fs::read_dir(scratch.path.join("thumbnails")).unwrap().map(|item| item.unwrap().file_name()).collect();
        assert_eq!(left.len(), 1, "only the folder in its way: {left:?}");
    }
}
