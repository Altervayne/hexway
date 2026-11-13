//! What became of the file an entry points to, decided from what a probe
//! saw, without touching a file. The drive comes first: a file on a share
//! is never checked, one on a drive that is not ready says so and is
//! checked again next time, and one Windows refused to look at is not
//! checked either. The file at the entry's path is the one captured while
//! its size and write time match (and its file id, when both sides know
//! one). Otherwise the file its id names, found elsewhere on the same
//! volume with the same size and write time, is the capture moved, even
//! when a new file took its old name: the entry is about the captured
//! pixels. Found by id but since written to, it reads as changed where it
//! now is; a file at the path that differs reads as changed in place. A
//! file found in a volume's system folders (the Recycle Bin, `$Extend`,
//! System Volume Information) is a deleted one, not a moved one. A file
//! system with no lasting ids (FAT, exFAT) has nothing to follow, so a
//! capture moved there reads as missing.

// -- Std Imports --
use std::path::{Component, Path, PathBuf};

// -- Crate Imports --
use super::entry::{FileId, FileReference};

/// The folder at a volume's root that Windows keeps for itself without a
/// leading `$`.
const SYSTEM_VOLUME_INFORMATION: &str = "System Volume Information";

/// What became of an entry's file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FileState {
    Present,
    /// The capture, now at this path.
    Moved(PathBuf),
    /// Something else is at its path, or the capture was written to since:
    /// `now_at` names where, when that is not the entry's path.
    Changed { now_at: Option<PathBuf> },
    Missing,
    /// Its drive is not ready: not connected, no media, or locked.
    DriveAbsent,
    /// On a network share, or Windows refused to look: never decided.
    NotChecked,
}

/// A file as a probe saw it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SeenFile {
    pub size: u64,
    /// The last-write time as a FILETIME, 100 ns since 1601.
    pub written: u64,
    pub file_id: Option<FileId>,
}

/// What a probe of an entry's file found, its drive first.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FileSighting {
    /// On a network share: nothing was touched.
    Network,
    /// The drive is not ready, or its letter answers to no drive now.
    DriveAbsent,
    /// Windows refused to say (access denied, a sharing violation).
    Refused,
    /// The file at the entry's path, and the file its id names with that
    /// file's path, when it was looked up and found.
    Seen { at_path: Option<SeenFile>, by_id: Option<(PathBuf, SeenFile)> },
}

impl SeenFile {
    /// Whether this is the file `file` describes: the same size and write
    /// time, and the same id when both know one.
    pub fn is_capture_of(&self, file: &FileReference) -> bool {
        let same_id = match (self.file_id, file.file_id) {
            (Some(seen), Some(kept)) => seen == kept,
            _ => true,
        };
        self.size == file.size && self.written == file.written && same_id
    }

    /// Whether this is the file `file`'s id names, on its volume.
    fn has_id_of(&self, file: &FileReference) -> bool {
        file.file_id.is_some() && self.file_id == file.file_id
    }
}

/// Whether a probe that saw `at_path` at `file`'s path should look the file
/// up by its id: it has one, and the path does not hold the capture.
pub fn wants_id_lookup(file: &FileReference, at_path: Option<&SeenFile>) -> bool {
    file.file_id.is_some() && !at_path.is_some_and(|seen| seen.is_capture_of(file))
}

/// The state of `file` from what a probe saw of it.
pub fn file_state(file: &FileReference, sighting: &FileSighting) -> FileState {
    let (at_path, by_id) = match sighting {
        FileSighting::Network | FileSighting::Refused => return FileState::NotChecked,
        FileSighting::DriveAbsent => return FileState::DriveAbsent,
        FileSighting::Seen { at_path, by_id } => (at_path.as_ref(), by_id.as_ref()),
    };
    if at_path.is_some_and(|seen| seen.is_capture_of(file)) {
        return FileState::Present;
    }
    let found = by_id.filter(|(path, seen)| !same_path(path, &file.path) && !is_system_place(path) && seen.has_id_of(file));
    match found {
        Some((path, seen)) if seen.is_capture_of(file) => FileState::Moved(path.clone()),
        Some((path, _)) => FileState::Changed { now_at: Some(path.clone()) },
        None if at_path.is_some() => FileState::Changed { now_at: None },
        None => FileState::Missing,
    }
}

/// Whether `path` is in a folder Windows keeps for itself at its volume's
/// root: one whose name starts with `$`, or System Volume Information.
pub fn is_system_place(path: &Path) -> bool {
    let mut components = path.components().skip_while(|component| matches!(component, Component::Prefix(_) | Component::RootDir));
    let Some(Component::Normal(first)) = components.next() else {
        return false;
    };
    let first = first.to_string_lossy();
    first.starts_with('$') || first.eq_ignore_ascii_case(SYSTEM_VOLUME_INFORMATION)
}

/// Whether two paths spell the same place, ignoring ASCII case.
fn same_path(left: &Path, right: &Path) -> bool {
    left.as_os_str().eq_ignore_ascii_case(right.as_os_str())
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{FileSighting, FileState, SeenFile, file_state, is_system_place, wants_id_lookup};
    use crate::config::module_history::{FileId, FileReference};
    use std::path::{Path, PathBuf};

    const SIZE: u64 = 48_213;
    const WRITTEN: u64 = 134_073_234_520_000_000;
    const ID: FileId = FileId { volume: 0x1A2B_3C4D, id: [7; 16] };

    fn capture(file_id: Option<FileId>) -> FileReference {
        FileReference { path: PathBuf::from(r"D:\Pictures\Screenshot.png"), size: SIZE, written: WRITTEN, file_id }
    }

    fn seen(size: u64, written: u64, file_id: Option<FileId>) -> SeenFile {
        SeenFile { size, written, file_id }
    }

    fn at_path(file: Option<SeenFile>) -> FileSighting {
        FileSighting::Seen { at_path: file, by_id: None }
    }

    fn by_id(path: &str, file: SeenFile) -> FileSighting {
        FileSighting::Seen { at_path: None, by_id: Some((PathBuf::from(path), file)) }
    }

    #[test]
    fn each_state_follows_from_what_the_probe_saw() {
        let file = capture(Some(ID));
        let elsewhere = r"D:\Pictures\Kept\Screenshot.png";
        let other_id = FileId { id: [9; 16], ..ID };
        let rows = [
            ("network", FileSighting::Network, FileState::NotChecked),
            ("refused", FileSighting::Refused, FileState::NotChecked),
            ("drive not ready", FileSighting::DriveAbsent, FileState::DriveAbsent),
            ("there as captured", at_path(Some(seen(SIZE, WRITTEN, Some(ID)))), FileState::Present),
            ("written to in place", at_path(Some(seen(SIZE, WRITTEN + 1, Some(ID)))), FileState::Changed { now_at: None }),
            ("nothing there, no id found", at_path(None), FileState::Missing),
            ("moved on its volume", by_id(elsewhere, seen(SIZE, WRITTEN, Some(ID))), FileState::Moved(PathBuf::from(elsewhere))),
            (
                "moved, then edited",
                by_id(elsewhere, seen(SIZE + 4, WRITTEN + 9, Some(ID))),
                FileState::Changed { now_at: Some(PathBuf::from(elsewhere)) },
            ),
            (
                "moved, and its old name reused",
                FileSighting::Seen {
                    at_path: Some(seen(SIZE, WRITTEN, Some(other_id))),
                    by_id: Some((PathBuf::from(elsewhere), seen(SIZE, WRITTEN, Some(ID)))),
                },
                FileState::Moved(PathBuf::from(elsewhere)),
            ),
            ("a lookup answering with another file's id is no move", by_id(elsewhere, seen(SIZE, WRITTEN, Some(other_id))), FileState::Missing),
            (
                "found at its own path in another case is no move",
                FileSighting::Seen {
                    at_path: Some(seen(SIZE + 1, WRITTEN, Some(ID))),
                    by_id: Some((PathBuf::from(r"d:\pictures\screenshot.png"), seen(SIZE + 1, WRITTEN, Some(ID)))),
                },
                FileState::Changed { now_at: None },
            ),
        ];
        for (case, sighting, state) in rows {
            assert_eq!(file_state(&file, &sighting), state, "{case}");
        }
    }

    #[test]
    fn a_file_found_in_a_system_folder_was_deleted_not_moved() {
        let file = capture(Some(ID));
        let places = [
            r"D:\$Recycle.Bin\S-1-5-21-1004\$R4K2QZ1.png",
            r"d:\$RECYCLE.BIN\S-1-5-21-1004\$R4K2QZ1.png",
            r"D:\$Extend\$Deleted\0058000000051D53079F5040",
            r"D:\System Volume Information\copy.png",
            r"\\?\D:\system volume information\copy.png",
        ];
        for place in places {
            assert!(is_system_place(Path::new(place)), "{place}");
            assert_eq!(file_state(&file, &by_id(place, seen(SIZE, WRITTEN, Some(ID)))), FileState::Missing, "{place}");
            let edited = by_id(place, seen(SIZE + 1, WRITTEN, Some(ID)));
            assert_eq!(file_state(&file, &edited), FileState::Missing, "edited there too: {place}");
        }
        for kept in [r"D:\Pictures\$Recycle.Bin\a.png", r"D:\Temp\a.png", r"D:\Money$\a.png", r"C:\Users\me\AppData\Local\Temp\a.png"] {
            assert!(!is_system_place(Path::new(kept)), "{kept}");
        }
    }

    #[test]
    fn a_reused_name_reads_changed_by_its_size_or_its_write_time() {
        for file_id in [Some(ID), None] {
            let file = capture(file_id);
            let other = FileId { id: [3; 16], ..ID };
            let by_size = at_path(Some(seen(SIZE + 1, WRITTEN, file_id.map(|_| other))));
            let by_time = at_path(Some(seen(SIZE, WRITTEN + 10_000_000, None)));
            assert_eq!(file_state(&file, &by_size), FileState::Changed { now_at: None }, "{file_id:?}");
            assert_eq!(file_state(&file, &by_time), FileState::Changed { now_at: None }, "{file_id:?}");
        }
        let by_id_alone = at_path(Some(seen(SIZE, WRITTEN, Some(FileId { id: [3; 16], ..ID }))));
        assert_eq!(file_state(&capture(Some(ID)), &by_id_alone), FileState::Changed { now_at: None }, "same facts, another file");
    }

    #[test]
    fn a_file_with_no_lasting_id_reads_missing_once_its_path_is_gone() {
        // FAT and exFAT: the writer keeps no id, so there is nothing to follow.
        let file = capture(None);
        assert!(!wants_id_lookup(&file, None), "no id, no lookup");
        assert_eq!(file_state(&file, &at_path(None)), FileState::Missing);
        assert_eq!(file_state(&file, &at_path(Some(seen(SIZE, WRITTEN, None)))), FileState::Present);
    }

    #[test]
    fn the_id_is_looked_up_only_when_the_path_does_not_hold_the_capture() {
        let file = capture(Some(ID));
        assert!(!wants_id_lookup(&file, Some(&seen(SIZE, WRITTEN, Some(ID)))));
        assert!(wants_id_lookup(&file, Some(&seen(SIZE + 1, WRITTEN, Some(ID)))));
        assert!(wants_id_lookup(&file, None));
    }
}
