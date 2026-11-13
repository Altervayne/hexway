//! Looking at an entry's file, on the reader's thread: the drive first,
//! from its letter alone, so a share is never touched and a letter no
//! drive answers to is never waited on; then, for an entry that kept its
//! volume's serial, the serial of the volume at the nearest folder of the
//! path still there, so another card in the same reader reads as the
//! entry's drive not connected before its files are looked at; then one
//! attribute query at the path, and only when that is not the capture, a
//! lookup by the file id on
//! the volume of the nearest folder of the path still there, so a file
//! behind a junction or a mounted folder is looked up on its own volume. A
//! drive without its media or locked reads as not connected; a refusal
//! (access denied, a sharing violation) decides nothing.

// -- Std Imports --
use std::path::{Path, PathBuf};

// -- Crate Imports --
use crate::config::module_history::{FileId, FileReference, FileSighting, SeenFile, is_other_volume, wants_id_lookup};
use crate::platform::{DriveKind, FileIdentity, FileLook, drive_kind, file_identity, find_by_file_id, volume_serial};

/// What is there of `file` now.
pub(super) fn probe_file(file: &FileReference) -> FileSighting {
    let Some(path) = file.path.to_str() else {
        return FileSighting::Seen { at_path: None, by_id: None };
    };
    match drive_kind(path) {
        DriveKind::Network => return FileSighting::Network,
        DriveKind::Missing => return FileSighting::DriveAbsent,
        DriveKind::Fixed | DriveKind::Other => {}
    }
    if file.volume.is_some() {
        let hint = volume_hint(&file.path, Path::is_dir).map_or(FileLook::Absent, |hint| volume_serial(&hint));
        if let Some(sighting) = volume_sighting(file, hint) {
            return sighting;
        }
    }
    let at_path = seen_look(file_identity(&file.path));
    let wanted = match &at_path {
        FileLook::Found(seen) => wants_id_lookup(file, Some(seen)),
        FileLook::Absent => wants_id_lookup(file, None),
        FileLook::NotReady | FileLook::Refused(_) => false,
    };
    let by_id = match file.file_id {
        Some(id) if wanted => Some(found_by_id(&file.path, id)),
        _ => None,
    };
    sighting_of(at_path, by_id)
}

/// What the serial `look` read at `file`'s place decides on its own: another
/// volume, or a drive not ready; `None` to go on and look at the path.
pub(super) fn volume_sighting(file: &FileReference, look: FileLook<u32>) -> Option<FileSighting> {
    match look {
        FileLook::Found(serial) => is_other_volume(file, serial).then_some(FileSighting::OtherVolume),
        FileLook::NotReady => Some(FileSighting::DriveAbsent),
        FileLook::Absent | FileLook::Refused(_) => None,
    }
}

/// The sighting a look at the path and, when one was made, a lookup by id
/// make: a drive not ready or a refusal in either decides it.
pub(super) fn sighting_of(at_path: FileLook<SeenFile>, by_id: Option<FileLook<(PathBuf, SeenFile)>>) -> FileSighting {
    let at_path = match at_path {
        FileLook::Found(seen) => Some(seen),
        FileLook::Absent => None,
        FileLook::NotReady => return FileSighting::DriveAbsent,
        FileLook::Refused(_) => return FileSighting::Refused,
    };
    let by_id = match by_id {
        Some(FileLook::Found(found)) => Some(found),
        None | Some(FileLook::Absent) => None,
        Some(FileLook::NotReady) => return FileSighting::DriveAbsent,
        Some(FileLook::Refused(_)) => return FileSighting::Refused,
    };
    FileSighting::Seen { at_path, by_id }
}

/// The folder whose volume a lookup for the file at `path` asks: the
/// nearest of its folders that `is_folder`, else its root.
pub(super) fn volume_hint(path: &Path, is_folder: impl Fn(&Path) -> bool) -> Option<PathBuf> {
    let nearest = path.ancestors().skip(1).find(|folder| is_folder(folder));
    nearest.or_else(|| path.ancestors().last()).map(Path::to_owned)
}

/// The file `id` names on the volume of `path`, and its path.
fn found_by_id(path: &Path, id: FileId) -> FileLook<(PathBuf, SeenFile)> {
    let Some(hint) = volume_hint(path, Path::is_dir) else {
        return FileLook::Absent;
    };
    let found = match find_by_file_id(&hint, id.id) {
        FileLook::Found(found) => found,
        FileLook::Absent => return FileLook::Absent,
        FileLook::NotReady => return FileLook::NotReady,
        FileLook::Refused(code) => return FileLook::Refused(code),
    };
    match seen_look(file_identity(&found)) {
        FileLook::Found(seen) => FileLook::Found((found, seen)),
        FileLook::Absent => FileLook::Absent,
        FileLook::NotReady => FileLook::NotReady,
        FileLook::Refused(code) => FileLook::Refused(code),
    }
}

fn seen_look(look: FileLook<FileIdentity>) -> FileLook<SeenFile> {
    match look {
        FileLook::Found(identity) => FileLook::Found(SeenFile {
            size: identity.size,
            written: identity.written,
            file_id: identity.id.map(|id| FileId { volume: identity.volume, id }),
        }),
        FileLook::Absent => FileLook::Absent,
        FileLook::NotReady => FileLook::NotReady,
        FileLook::Refused(code) => FileLook::Refused(code),
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{probe_file, sighting_of, volume_hint, volume_sighting};
    use crate::config::module_history::{FileReference, FileSighting, FileState, SeenFile, file_state};
    use crate::config::scratch::ScratchDirectory;
    use crate::platform::{FileLook, volume_serial};
    use std::path::{Path, PathBuf};

    const SEEN: SeenFile = SeenFile { size: 3, written: 4, file_id: None };

    #[test]
    fn another_volume_at_the_entry_s_place_is_its_drive_not_connected_and_its_own_reads_on() {
        let card = FileReference { path: PathBuf::from(r"E:\DCIM\a.png"), size: 3, written: 4, file_id: None, volume: Some(0xA1) };
        assert_eq!(volume_sighting(&card, FileLook::Found(0xB2)), Some(FileSighting::OtherVolume), "another card");
        assert_eq!(volume_sighting(&card, FileLook::Found(0xA1)), None, "the same card back: its path is looked at");
        assert_eq!(volume_sighting(&card, FileLook::NotReady), Some(FileSighting::DriveAbsent), "no card at all");
        assert_eq!(volume_sighting(&card, FileLook::Refused(5)), None);
        let older = FileReference { volume: None, ..card };
        assert_eq!(volume_sighting(&older, FileLook::Found(0xB2)), None, "no serial kept: as before");
    }

    #[test]
    fn a_file_on_its_own_volume_is_present_and_one_kept_with_another_serial_is_not_connected() {
        let scratch = ScratchDirectory::new("module_history_probe_volume");
        let path = scratch.write("Screenshot.png", b"\x89PNG pixels");
        let FileLook::Found(serial) = volume_serial(&scratch.path) else { panic!("a local volume") };
        let metadata = std::fs::metadata(&path).expect("there");
        let written = std::os::windows::fs::MetadataExt::last_write_time(&metadata);
        let kept = FileReference { path, size: metadata.len(), written, file_id: None, volume: Some(serial) };
        assert_eq!(file_state(&kept, &probe_file(&kept)), FileState::Present);
        let elsewhere = FileReference { volume: Some(serial.wrapping_add(1)), ..kept };
        assert_eq!(probe_file(&elsewhere), FileSighting::OtherVolume);
        assert_eq!(file_state(&elsewhere, &probe_file(&elsewhere)), FileState::DriveAbsent);
    }

    #[test]
    fn a_drive_not_ready_is_absent_and_a_refusal_decides_nothing_whichever_look_met_it() {
        assert_eq!(sighting_of(FileLook::NotReady, None), FileSighting::DriveAbsent);
        assert_eq!(sighting_of(FileLook::Refused(-2_147_024_891), None), FileSighting::Refused, "access denied");
        assert_eq!(sighting_of(FileLook::Absent, Some(FileLook::NotReady)), FileSighting::DriveAbsent);
        assert_eq!(sighting_of(FileLook::Absent, Some(FileLook::Refused(5))), FileSighting::Refused);
        assert_eq!(sighting_of(FileLook::Absent, Some(FileLook::Absent)), FileSighting::Seen { at_path: None, by_id: None });
        let elsewhere = PathBuf::from(r"D:\Kept\a.png");
        assert_eq!(
            sighting_of(FileLook::Found(SEEN), Some(FileLook::Found((elsewhere.clone(), SEEN)))),
            FileSighting::Seen { at_path: Some(SEEN), by_id: Some((elsewhere, SEEN)) }
        );
    }

    #[test]
    fn the_lookup_asks_the_nearest_folder_still_there_else_the_root() {
        let path = Path::new(r"D:\Mounted\Shots\2026\a.png");
        let there = |folder: &Path| folder == Path::new(r"D:\Mounted\Shots") || folder == Path::new(r"D:\");
        assert_eq!(volume_hint(path, there), Some(PathBuf::from(r"D:\Mounted\Shots")));
        assert_eq!(volume_hint(path, |_| false), Some(PathBuf::from(r"D:\")), "nothing there: the root");
    }
}
