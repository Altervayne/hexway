//! What the writer learns of an entry's file before writing it, on its own
//! thread: the size and write time the entry keeps, the serial of its
//! volume and the file id that follows it if it is moved (neither asked of
//! a share), and for a recording a
//! crash cut short, its date, which is when the file was last written, not
//! when it was found, so a night's crash sorts where it happened. A file
//! whose name is not valid Unicode cannot be written into the history: the
//! entry is kept without it, and that is said once per entry with no name
//! in the line.

// -- Std Imports --
use std::os::windows::fs::MetadataExt;
use std::path::Path;
use std::time::UNIX_EPOCH;

// -- Crate Imports --
use crate::config::module_history::{EntryBody, FileId, FileReference, HistoryEntry, HistoryModule, Payload};
use crate::platform::{DriveKind, FileIdentity, FileLook, drive_kind, file_identity};

/// The file at `path` as it is now: its size and write time, both 0 when
/// it cannot be read, its volume's serial, and its file id where the drive
/// keeps one.
pub(in crate::app) fn file_facts(path: &Path) -> FileReference {
    let metadata = std::fs::metadata(path).ok();
    let identity = local_identity(path);
    FileReference {
        path: path.to_owned(),
        size: metadata.as_ref().map_or(0, std::fs::Metadata::len),
        written: metadata.as_ref().map_or(0, MetadataExt::last_write_time),
        file_id: identity.and_then(|identity| Some(FileId { volume: identity.volume, id: identity.id? })),
        volume: identity.and_then(|identity| identity.serial),
    }
}

/// What Windows says of the file at `path`, on a drive that is here and
/// not a share.
fn local_identity(path: &Path) -> Option<FileIdentity> {
    if matches!(drive_kind(path.to_str()?), DriveKind::Network | DriveKind::Missing) {
        return None;
    }
    match file_identity(path) {
        FileLook::Found(identity) => Some(identity),
        FileLook::Absent | FileLook::NotReady | FileLook::Refused(_) => None,
    }
}

/// `entry` with the size and write time of the file it points to, a
/// recovered recording dated by that write time, and a file whose name the
/// history cannot hold taken out.
pub(super) fn with_file_facts(mut entry: HistoryEntry) -> HistoryEntry {
    let module = entry.kind().module();
    let (file, recovered) = match &mut entry.body {
        EntryBody::Screenshot(shot) => (&mut shot.file, false),
        EntryBody::Recording(recording) => (&mut recording.file, recording.recovered),
        EntryBody::Text(_) | EntryBody::Measure(_) => return entry,
    };
    if file.as_ref().is_some_and(|file| file.path.to_str().is_none()) {
        eprintln!("hexway: a {} history entry keeps no file: the file's name cannot be written in the history", module.name());
        *file = None;
    }
    let Some(file) = file.as_mut() else {
        return entry;
    };
    *file = file_facts(&file.path);
    let written = std::fs::metadata(&file.path).and_then(|metadata| metadata.modified()).ok();
    let since = written.and_then(|written| written.duration_since(UNIX_EPOCH).ok());
    if let Some(seconds) = since.and_then(|since| i64::try_from(since.as_secs()).ok()).filter(|_| recovered) {
        entry.created = seconds;
    }
    entry
}

/// `entry` once its payload could not be written: an image reads as no
/// longer kept, text as counted only.
pub(super) fn without_payload(mut entry: HistoryEntry) -> HistoryEntry {
    match &mut entry.body {
        EntryBody::Screenshot(shot) if shot.payload.is_some() => shot.payload = Some(Payload::Dropped),
        EntryBody::Text(read) => read.text_kept = false,
        _ => {}
    }
    entry
}

/// Say that the screenshot saved after all could not be pointed at its
/// file, whose name the history cannot hold: it keeps what it kept.
pub(super) fn say_unwritable_save() {
    eprintln!(
        "hexway: a {} history entry was not pointed at its saved file: the file's name cannot be written in the history",
        HistoryModule::Hexsnap.name()
    );
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::with_file_facts;
    use crate::app::module_history::entries::{entry_of_recording, entry_of_recovered};
    use crate::config::module_history::{EntryBody, EntryId};
    use crate::config::scratch::ScratchDirectory;
    use crate::screen_tools::Tracks;
    use crate::ui::{RecordEnd, SavedAfter};
    use std::ffi::OsString;
    use std::os::windows::ffi::OsStringExt;
    use std::path::PathBuf;
    use std::time::{Duration, UNIX_EPOCH};

    // 2026-11-13T09:00:00Z, and the night before at 02:10.
    const FOUND: i64 = 1_794_560_400;
    const CRASHED: i64 = 1_794_535_800;

    fn id() -> EntryId {
        EntryId::allocate(FOUND).expect("in range")
    }

    #[test]
    fn a_recovered_recording_is_dated_by_its_file_and_a_saved_one_by_its_end() {
        let scratch = ScratchDirectory::new("module_history_recovered_date");
        let path = scratch.write("Screen Recording.mp4", b"fragments");
        let file = std::fs::File::options().write(true).open(&path).expect("opened");
        file.set_modified(UNIX_EPOCH + Duration::from_secs(CRASHED as u64)).expect("dated");
        drop(file);
        let recovered = with_file_facts(entry_of_recovered(id(), FOUND, &path));
        assert_eq!(recovered.created, CRASHED, "where the crash happened, not when it was found");
        let EntryBody::Recording(recording) = recovered.body else { panic!("a recording") };
        assert_eq!(recording.file.as_ref().map(|file| file.size), Some(9));
        assert!(recording.file.and_then(|file| file.volume).is_some(), "its volume's serial, whatever the file system");
        let saved = RecordEnd::Saved {
            length: Duration::from_secs(1),
            bytes: None,
            after: SavedAfter::Asked,
            sound_lost: Tracks::default(),
            sound: Tracks::default(),
        };
        let ended = entry_of_recording(id(), FOUND, &saved, Some(&path)).expect("an entry");
        assert_eq!(with_file_facts(ended).created, FOUND, "a recording just saved keeps its end's time");
        let gone = with_file_facts(entry_of_recovered(id(), FOUND, &scratch.path.join("gone.mp4")));
        assert_eq!(gone.created, FOUND, "a file that cannot be read keeps the time it was found");
    }

    #[test]
    fn a_file_whose_name_is_not_unicode_is_taken_out_and_the_entry_kept() {
        // A lone surrogate: a name Windows allows and Unicode does not.
        let name = OsString::from_wide(&[0x0043, 0x003A, 0x005C, 0xD800, 0x002E, 0x006D, 0x0070, 0x0034]);
        let entry = with_file_facts(entry_of_recovered(id(), FOUND, &PathBuf::from(name)));
        let EntryBody::Recording(recording) = entry.body else { panic!("a recording") };
        assert!(recording.file.is_none() && recording.recovered, "kept, with no file");
    }
}
