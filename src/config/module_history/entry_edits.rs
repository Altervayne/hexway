//! The updates an editor's save makes to a screenshot's entry. The edited
//! record points it at its file as written, gives its new size, when it was
//! edited and its thumbnail's revision; the same keys as they were undo it
//! when the file was not replaced after all. The size of the image a
//! clipboard-only entry keeps follows in a record of its own, after the
//! edited one: a build that refuses to set it still takes the edit. A
//! recording's edit sets its length too, and takes out the recovered mark,
//! since the file is then the editor's own.

// -- Crate Imports --
use super::entry::FileReference;
use super::entry_fields::{EntryUpdate, file_fields};
use super::entry_id::EntryId;
use crate::config::state_file::format_instant;

/// A screenshot's facts that an edit changes, as written or as they were.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EditedFacts {
    /// Its file; `None` for a clipboard-only one, whose file keys stay.
    pub file: Option<FileReference>,
    pub size: (u32, u32),
    /// Its thumbnail's revision.
    pub rev: u32,
    /// When it was edited; `None` takes the mark out.
    pub at: Option<i64>,
}

/// A recording's facts that an edit changes, as written or as they were.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RecordingFacts {
    pub file: FileReference,
    /// Its frame size; `None` takes it out.
    pub size: Option<(u32, u32)>,
    /// Its length; `None` takes it out, which only a recovered one reads.
    pub duration_ms: Option<u64>,
    /// Its thumbnail's revision.
    pub rev: u32,
    /// When it was edited; `None` takes the mark out.
    pub at: Option<i64>,
    pub recovered: bool,
}

impl EntryUpdate {
    /// The update that gives screenshot `id` the `facts` of an edit, or puts
    /// back those it had. Nothing for a path that is not valid Unicode.
    pub fn edited(id: &EntryId, facts: &EditedFacts) -> Option<EntryUpdate> {
        let mut keys = Vec::new();
        if let Some(file) = &facts.file {
            file_fields(Some(file), &mut |key, value| keys.extend(value.map(|value| (key.to_owned(), value))));
            if keys.is_empty() {
                return None;
            }
        }
        let rev = if facts.rev == 0 { String::new() } else { facts.rev.to_string() };
        keys.extend([
            ("width".to_owned(), facts.size.0.to_string()),
            ("height".to_owned(), facts.size.1.to_string()),
            ("edited".to_owned(), facts.at.and_then(format_instant).unwrap_or_default()),
            ("thumb_rev".to_owned(), rev),
        ]);
        Some(EntryUpdate { id: id.clone(), keys })
    }

    /// The update that gives recording `id` the `facts` of an edit, or puts
    /// back those it had. Nothing for a path that is not valid Unicode.
    pub fn recording_edited(id: &EntryId, facts: &RecordingFacts) -> Option<EntryUpdate> {
        let mut keys = Vec::new();
        file_fields(Some(&facts.file), &mut |key, value| keys.extend(value.map(|value| (key.to_owned(), value))));
        if keys.is_empty() {
            return None;
        }
        let number = |value: Option<u64>| value.map(|value| value.to_string()).unwrap_or_default();
        keys.extend([
            ("width".to_owned(), number(facts.size.map(|size| u64::from(size.0)))),
            ("height".to_owned(), number(facts.size.map(|size| u64::from(size.1)))),
            ("duration_ms".to_owned(), number(facts.duration_ms)),
            ("edited".to_owned(), facts.at.and_then(format_instant).unwrap_or_default()),
            ("thumb_rev".to_owned(), number(Some(u64::from(facts.rev)).filter(|rev| *rev != 0))),
            ("recovered".to_owned(), if facts.recovered { "true".to_owned() } else { String::new() }),
        ]);
        Some(EntryUpdate { id: id.clone(), keys })
    }

    /// The update that gives the image screenshot `id` keeps its new size,
    /// `bytes`; it applies only to an entry that keeps one.
    pub fn payload_kept(id: &EntryId, bytes: u64) -> EntryUpdate {
        EntryUpdate { id: id.clone(), keys: vec![("payload_bytes".to_owned(), bytes.to_string())] }
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::super::entry::{EntryBody, FileReference, HistoryEntry, Payload, Screenshot};
    use super::super::fold::fold;
    use super::super::fold_tests::{SNAP, add, write};
    use super::super::spool_record::{SpoolRecord, next_order};
    use super::super::store_tests::{AT, entry, id, shot};
    use super::{EditedFacts, EntryUpdate, RecordingFacts};
    use crate::config::scratch::ScratchDirectory;
    use std::path::PathBuf;

    /// The keys a build before this one refused on any update.
    const REFUSED_BEFORE: [&str; 2] = ["payload_bytes", "text_kept"];

    fn file(path: &str, size: u64) -> FileReference {
        FileReference { path: PathBuf::from(path), size, written: 9, file_id: None, volume: None }
    }

    fn screenshot(body: &EntryBody) -> &Screenshot {
        match body {
            EntryBody::Screenshot(shot) => shot,
            other => panic!("not a screenshot: {other:?}"),
        }
    }

    #[test]
    fn the_edited_record_sets_the_file_size_mark_and_revision_and_its_undo_puts_them_back() {
        let facts = EditedFacts { file: Some(file(r"C:\Shots\a.png", 70)), size: (40, 30), rev: 2, at: Some(AT) };
        let edited = EntryUpdate::edited(&id(1), &facts).expect("a Unicode path");
        let keys: Vec<&str> = edited.keys.iter().map(|(key, _)| key.as_str()).collect();
        assert_eq!(keys, ["file", "size", "written", "width", "height", "edited", "thumb_rev"]);
        assert!(keys.iter().all(|key| !REFUSED_BEFORE.contains(key)), "an older build takes the edit");
        let undo = EntryUpdate::edited(&id(1), &EditedFacts { file: None, size: (8, 6), rev: 0, at: None }).expect("no file");
        let removed: Vec<&str> = undo.keys.iter().filter(|(_, value)| value.is_empty()).map(|(key, _)| key.as_str()).collect();
        assert_eq!(removed, ["edited", "thumb_rev"], "never edited, revision 0: both keys go");
        assert_eq!(EntryUpdate::payload_kept(&id(1), 99).keys, [("payload_bytes".to_owned(), "99".to_owned())]);
    }

    #[test]
    fn an_old_recording_reads_without_the_edit_keys_and_writes_back_the_same() {
        let keys = [
            "kind = recording",
            "created = 2026-11-09T14:48:11Z",
            "file = C:\\Videos\\Recording.mp4",
            "size = 50331648",
            "written = 134072548910000000",
            "width = 1920",
            "height = 1080",
            "duration_ms = 42000",
            "sound = system",
        ]
        .map(String::from);
        let pairs: Vec<(String, String)> = keys
            .iter()
            .map(|line| line.split_once(" = ").map(|(key, value)| (key.to_owned(), value.to_owned())).unwrap())
            .collect();
        let read = HistoryEntry::from_keys(id(1), &pairs).expect("reads");
        let EntryBody::Recording(recording) = &read.body else { panic!("a recording") };
        assert_eq!((recording.edited, recording.thumb_rev), (None, 0));
        let written: Vec<String> = read.fields().into_iter().map(|(key, value)| format!("{key} = {value}")).collect();
        assert_eq!(written, keys, "no key added, none reordered");
    }

    #[test]
    fn a_recording_s_edit_sets_its_length_and_takes_out_the_recovered_mark_and_its_undo_puts_them_back() {
        let recovered = [
            "kind = recording",
            "created = 2026-11-09T14:48:11Z",
            "file = C:\\Videos\\Recording.mp4",
            "size = 50",
            "written = 9",
            "sound = none",
            "recovered = true",
        ]
        .map(|line| line.split_once(" = ").map(|(key, value)| (key.to_owned(), value.to_owned())).unwrap());
        let was = HistoryEntry::from_keys(id(1), &recovered).expect("reads");
        let facts = RecordingFacts {
            file: file(r"C:\Videos\Recording.mp4", 30),
            size: Some((1280, 720)),
            duration_ms: Some(4_000),
            rev: 1,
            at: Some(AT),
            recovered: false,
        };
        let edited = was.updated(&EntryUpdate::recording_edited(&id(1), &facts).expect("a Unicode path")).expect("still reads");
        let EntryBody::Recording(recording) = &edited.body else { panic!("a recording") };
        let read = (recording.width, recording.height, recording.duration_ms, recording.thumb_rev, recording.edited, recording.recovered);
        assert_eq!(read, (Some(1280), Some(720), Some(4_000), 1, Some(AT), false));
        assert_eq!(recording.file.as_ref().map(|file| file.size), Some(30));
        let back = RecordingFacts { file: file(r"C:\Videos\Recording.mp4", 50), size: None, duration_ms: None, rev: 0, at: None, recovered: true };
        let undone = edited.updated(&EntryUpdate::recording_edited(&id(1), &back).expect("an update")).expect("reads again");
        assert_eq!(undone, was, "the recovered recording it was");
    }

    #[test]
    fn the_size_of_a_kept_image_follows_only_an_entry_that_keeps_one() {
        let scratch = ScratchDirectory::new("module_history_payload_follows");
        add(&scratch.path, &entry(1, AT, shot(Some(Payload::Kept { bytes: 10 }), None)), 1);
        add(&scratch.path, &entry(2, AT, shot(None, Some(file(r"C:\Shots\b.png", 5)))), 2);
        add(&scratch.path, &entry(3, AT, shot(Some(Payload::Dropped), None)), 3);
        let facts = EditedFacts { file: None, size: (40, 30), rev: 1, at: Some(AT) };
        for counter in [1, 2, 3] {
            write(&scratch.path, &SpoolRecord::update(&EntryUpdate::edited(&id(counter), &facts).unwrap(), next_order(1)));
            write(&scratch.path, &SpoolRecord::update(&EntryUpdate::payload_kept(&id(counter), 77), next_order(2)));
        }
        let folded = fold(SNAP, &scratch.path, AT).expect("folded");
        let kept = screenshot(&folded.store.entry(&id(1)).expect("kept").body);
        assert_eq!((kept.payload, kept.width, kept.thumb_rev), (Some(Payload::Kept { bytes: 77 }), 40, 1));
        let filed = screenshot(&folded.store.entry(&id(2)).expect("filed").body);
        assert_eq!((filed.payload, filed.width, filed.edited), (None, 40, Some(AT)), "the edit applies, the size is refused");
        let dropped = screenshot(&folded.store.entry(&id(3)).expect("dropped").body);
        assert_eq!((dropped.payload, dropped.width), (Some(Payload::Dropped), 40), "a dropped image takes no size");
    }
}
