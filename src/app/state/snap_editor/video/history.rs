//! What an edited recording's output does to the history. A file written
//! beside the recording, or where Save as chose, gets an entry of its own,
//! noted by the app as a recording's end is: its length, frame size and
//! sound, the file read by the history's writer. Replace keeps the
//! recording's entry in step with its file, on the export's thread, in an
//! order a cut anywhere leaves readable: the record that points the entry at
//! the file to come, with its length, frame size, the edit's time and the
//! next thumbnail revision, and without the recovered mark; then the swap.
//! A swap that fails puts back what the entry had, its file read once more;
//! a cut between the two leaves an entry ahead of its file, which reads as a
//! file that changed. What the entry has is read from its store first, so
//! an earlier edit's revision carries on.

// -- Std Imports --
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

// -- Crate Imports --
use super::super::edit_worker::{Expected, WriteFailure, check, drop_partial, swap};
use super::export_worker::Exported;
use crate::app::module_history::file_facts;
use crate::config::module_history::{
    EntryBody, EntryId, EntryUpdate, FileReference, HistoryEntry, Recording, RecordingFacts, Sound, SpoolRecord, next_order,
    read_history, write_record,
};
use crate::platform::rename_never_replacing;

/// A recording's entry that follows Replace.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::app::state::snap_editor) struct RecordingFollow {
    /// The folder of Hexsnap's store.
    pub(in crate::app::state::snap_editor) folder: PathBuf,
    pub(in crate::app::state::snap_editor) id: EntryId,
}

/// The entry of `exported`, saved at `path`, an edit of a recording whose
/// sound was `sound`; made at `created`.
pub(in crate::app::state::snap_editor) fn kept_entry(id: EntryId, created: i64, path: &Path, exported: Exported, sound: Sound) -> HistoryEntry {
    let recording = Recording {
        file: Some(FileReference { path: path.to_owned(), size: 0, written: 0, file_id: None, volume: None }),
        width: Some(exported.width),
        height: Some(exported.height),
        duration_ms: Some(exported.duration_ms),
        sound: if exported.sound { sound } else { Sound::None },
        recovered: false,
        edited: None,
        thumb_rev: 0,
    };
    HistoryEntry { id, created, body: EntryBody::Recording(recording) }
}

/// Replace `target`, while it is still `expected`, with `exported`, written
/// to `partial`, entry `entry` following it. On any refusal the partial goes
/// and `target` stays as it was.
pub(super) fn replace_noted(
    partial: &Path,
    target: &Path,
    expected: Expected,
    exported: Exported,
    entry: Option<&RecordingFollow>,
) -> Result<(), WriteFailure> {
    if let Err(refused) = check(target, Some(expected)) {
        drop_partial(partial);
        return Err(refused);
    }
    let was = entry.and_then(|entry| Some((entry, had(entry)?)));
    let recorded = was.as_ref().is_some_and(|(entry, was)| {
        let file = FileReference { path: target.to_path_buf(), ..file_facts(partial) };
        let size = Some((exported.width, exported.height));
        let facts = RecordingFacts { file, size, duration_ms: Some(exported.duration_ms), rev: was.rev + 1, at: now(), recovered: false };
        record(entry, &facts)
    });
    if let Err(failure) = swap(partial, target, Some(expected)) {
        if let Some((entry, was)) = was.filter(|_| recorded) {
            record(entry, &RecordingFacts { file: file_facts(target), ..was });
        }
        return Err(failure);
    }
    Ok(())
}

/// What `entry` has now, as its store reads; `None` when it cannot be read
/// or is not a recording, said in the error stream.
fn had(entry: &RecordingFollow) -> Option<RecordingFacts> {
    let read = match read_history(&entry.folder, now().unwrap_or(i64::MAX)) {
        Ok(read) => read,
        Err(error) => {
            eprintln!("hexway: the Hexsnap history could not be read before a recording was replaced ({error}); its entry does not follow");
            return None;
        }
    };
    let Some(EntryBody::Recording(recording)) = read.entry(&entry.id).map(|found| &found.body) else {
        eprintln!("hexway: a replaced recording has no entry in the Hexsnap history to follow it");
        return None;
    };
    Some(RecordingFacts {
        file: recording.file.clone()?,
        size: recording.width.zip(recording.height),
        duration_ms: recording.duration_ms,
        rev: recording.thumb_rev,
        at: recording.edited,
        recovered: recording.recovered,
    })
}

/// Seconds since 1970 UTC.
fn now() -> Option<i64> {
    let since = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default();
    i64::try_from(since.as_secs()).ok()
}

/// Write the record that gives `entry` the `facts`; whether it was written.
fn record(entry: &RecordingFollow, facts: &RecordingFacts) -> bool {
    let Some(update) = EntryUpdate::recording_edited(&entry.id, facts) else {
        eprintln!("hexway: a Hexsnap history entry cannot name its file, so it does not follow the replaced recording");
        return false;
    };
    let since = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default();
    let order = next_order(u64::try_from(since.as_millis()).unwrap_or(u64::MAX));
    match write_record(&entry.folder, &SpoolRecord::update(&update, order), rename_never_replacing) {
        Ok(_) => true,
        Err(error) => {
            eprintln!("hexway: a Hexsnap history record was not written ({error}); its entry does not follow the replaced recording");
            false
        }
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::super::super::edit_worker::{Expected, Mismatch, WriteFailure, look};
    use super::super::export_worker::Exported;
    use super::{RecordingFollow, kept_entry, replace_noted};
    use crate::app::module_history::file_facts;
    use crate::config::module_history::{
        EntryBody, EntryId, HistoryEntry, Recording, Sound, SpoolRecord, next_order, read_history, write_record,
    };
    use crate::config::scratch::ScratchDirectory;
    use crate::platform::{ReplaceRefused, rename_never_replacing};
    use std::path::Path;
    use std::time::{SystemTime, UNIX_EPOCH};

    const EXPORTED: Exported = Exported { duration_ms: 4_000, width: 1280, height: 720, sound: true };

    fn now() -> i64 {
        i64::try_from(SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs()).unwrap()
    }

    /// A store in `scratch` holding a recovered recording of `target` at
    /// revision 2; the entry's follow.
    fn noted(scratch: &ScratchDirectory, target: &Path) -> RecordingFollow {
        let (folder, id) = (scratch.path.join("history"), EntryId::from_parts(now(), 1, 1).unwrap());
        let recording = Recording {
            file: Some(file_facts(target)),
            width: None,
            height: None,
            duration_ms: None,
            sound: Sound::System,
            recovered: true,
            edited: None,
            thumb_rev: 2,
        };
        let entry = HistoryEntry { id: id.clone(), created: now(), body: EntryBody::Recording(recording) };
        write_record(&folder, &SpoolRecord::add(&entry, next_order(1)), rename_never_replacing).expect("added");
        RecordingFollow { folder, id }
    }

    fn recording_of(entry: &RecordingFollow) -> Recording {
        match &read_history(&entry.folder, now()).expect("read").entry(&entry.id).expect("the entry").body {
            EntryBody::Recording(recording) => recording.clone(),
            other => panic!("not a recording: {other:?}"),
        }
    }

    #[test]
    fn a_replace_points_the_entry_at_the_new_file_with_its_length_size_edit_and_next_revision() {
        let scratch = ScratchDirectory::new("video_history_replace");
        let target = scratch.write("Screen Recording.mp4", b"the raw recording");
        let partial = scratch.write("Screen Recording.hexsnap-export", b"the edit");
        let entry = noted(&scratch, &target);
        let before = now();
        replace_noted(&partial, &target, look(&target), EXPORTED, Some(&entry)).expect("replaced");
        assert_eq!(std::fs::read(&target).expect("read"), b"the edit");
        assert!(!partial.exists());
        let recording = recording_of(&entry);
        assert_eq!(recording.file, Some(file_facts(&target)), "the file as it now is");
        let facts = (recording.width, recording.height, recording.duration_ms, recording.thumb_rev, recording.recovered);
        assert_eq!(facts, (Some(1280), Some(720), Some(4_000), 3, false));
        assert!(recording.edited.is_some_and(|at| at >= before), "{:?}", recording.edited);
        assert_eq!(recording.sound, Sound::System, "its sound is kept");
    }

    #[test]
    fn a_changed_recording_is_not_replaced_its_partial_goes_and_its_entry_stays() {
        let scratch = ScratchDirectory::new("video_history_changed");
        let target = scratch.write("Screen Recording.mp4", b"the raw recording");
        let partial = scratch.write("Screen Recording.hexsnap-export", b"the edit");
        let entry = noted(&scratch, &target);
        let expected = look(&target);
        std::fs::write(&target, b"written by another program").expect("written");
        let refused = replace_noted(&partial, &target, expected, EXPORTED, Some(&entry));
        assert_eq!(refused, Err(WriteFailure::Refused(Mismatch::Changed)));
        assert_eq!(std::fs::read(&target).expect("read"), b"written by another program");
        assert!(!partial.exists(), "the partial goes");
        let recording = recording_of(&entry);
        assert_eq!((recording.thumb_rev, recording.recovered, recording.duration_ms), (2, true, None), "nothing written");
        let gone = replace_noted(&partial, &target, Expected::Missing, EXPORTED, None);
        assert_eq!(gone, Err(WriteFailure::Refused(Mismatch::Missing)));
    }

    #[test]
    fn a_failed_swap_puts_the_entry_back_and_leaves_the_recording_whole() {
        use std::os::windows::fs::OpenOptionsExt;
        let scratch = ScratchDirectory::new("video_history_failed");
        let target = scratch.write("Screen Recording.mp4", b"the raw recording");
        let partial = scratch.write("Screen Recording.hexsnap-export", b"the edit");
        let entry = noted(&scratch, &target);
        let was = recording_of(&entry);
        let held = std::fs::OpenOptions::new().read(true).share_mode(0).open(&target).expect("held");
        let failed = replace_noted(&partial, &target, look(&target), EXPORTED, Some(&entry));
        drop(held);
        assert_eq!(failed, Err(WriteFailure::Replace(ReplaceRefused::InUse)));
        assert_eq!(std::fs::read(&target).expect("read"), b"the raw recording");
        assert!(!partial.exists(), "the partial goes");
        assert_eq!(recording_of(&entry), was, "the entry as it was");
    }

    #[test]
    fn keep_both_s_entry_has_the_export_s_facts_and_its_sound_only_when_written() {
        let path = Path::new(r"C:\Videos\Screen Recording (edited).mp4");
        let id = EntryId::from_parts(now(), 1, 3).unwrap();
        let EntryBody::Recording(kept) = kept_entry(id.clone(), now(), path, EXPORTED, Sound::Both).body else { panic!("a recording") };
        assert_eq!(kept.file.map(|file| file.path), Some(path.to_owned()), "the writer reads its size and time");
        let facts = (kept.width, kept.height, kept.duration_ms, kept.sound, kept.recovered, kept.edited, kept.thumb_rev);
        assert_eq!(facts, (Some(1280), Some(720), Some(4_000), Sound::Both, false, None, 0));
        let silent = Exported { sound: false, ..EXPORTED };
        let EntryBody::Recording(kept) = kept_entry(id, now(), path, silent, Sound::Both).body else { panic!("a recording") };
        assert_eq!(kept.sound, Sound::None, "an export that went without its sound");
    }
}
