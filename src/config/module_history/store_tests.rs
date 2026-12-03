//! The store end to end on scratch folders: every kind written and read
//! back, a hand-written file read into the entries the history shows, keys
//! and entries this build does not read kept through a save, a newer
//! schema never saved, a broken file set aside and never lost, update
//! records, and the caps.

use super::caps::{CapCuts, evicted, payloads_dropped};
use super::entry::{
    EntryBody, FileId, FileReference, HistoryEntry, Measure, Payload, Recording, Screenshot, Sound, TextRead,
};
use super::entry_fields::EntryUpdate;
use super::entry_id::EntryId;
use super::store_read::{StoreCondition, StoreRead, read_store};
use super::store_save::{StoreNotSaved, save_store};
use super::{HistoryModule, store_path};
use crate::config::scratch::ScratchDirectory;
use crate::config::settings::StoreOperation;
use crate::config::{CaptureMode, RulerMode};
use std::path::{Path, PathBuf};

// 2026-11-09T14:52:04Z.
pub(super) const AT: i64 = 1_794_235_924;

pub(super) fn id(counter: u16) -> EntryId {
    EntryId::from_parts(AT, 0x1A2C, counter).unwrap()
}

pub(super) fn entry(counter: u16, created: i64, body: EntryBody) -> HistoryEntry {
    HistoryEntry { id: id(counter), created, body }
}

pub(super) fn adds(entries: &[HistoryEntry]) -> Vec<StoreOperation> {
    let insert = |entry: &HistoryEntry| StoreOperation::InsertRecord {
        section: entry.id.section(),
        lines: entry.record_lines(),
        after: None,
    };
    entries.iter().map(insert).collect()
}

pub(super) fn shot(payload: Option<Payload>, file: Option<FileReference>) -> EntryBody {
    EntryBody::Screenshot(Screenshot {
        mode: CaptureMode::Region,
        width: 1920,
        height: 1080,
        file,
        payload,
        edited: None,
        thumb_rev: 0,
    })
}

fn every_kind() -> Vec<HistoryEntry> {
    let file = FileReference {
        path: PathBuf::from(r"C:\Users\person\Pictures\Screenshots\Screenshot 2026-11-09 145204.png"),
        size: 626_688,
        written: 134_072_551_240_000_000,
        file_id: Some(FileId { volume: 0x1A2B_3C4D, id: [0xAB; 16] }),
        volume: Some(0x1A2B_3C4D),
    };
    let mut edited = shot(None, Some(file.clone()));
    if let EntryBody::Screenshot(screenshot) = &mut edited {
        (screenshot.edited, screenshot.thumb_rev, screenshot.mode) = (Some(AT + 60), 2, CaptureMode::AllScreens);
    }
    let recording = Recording {
        file: Some(FileReference { path: PathBuf::from(r"E:\Clips\Recording; #2.mp4"), file_id: None, volume: Some(0x0E5D_0C4A), ..file }),
        width: Some(1920),
        height: Some(1080),
        duration_ms: Some(42_000),
        sound: Sound::Both,
        recovered: false,
        edited: Some(AT + 120),
        thumb_rev: 3,
    };
    let recovered = Recording { width: None, height: None, duration_ms: None, sound: Sound::None, recovered: true, ..recording.clone() };
    vec![
        entry(1, AT, edited),
        entry(2, AT + 1, shot(Some(Payload::Kept { bytes: 1_153_433 }), None)),
        entry(3, AT + 2, shot(Some(Payload::Dropped), None)),
        entry(4, AT + 3, EntryBody::Recording(recording)),
        entry(5, AT + 4, EntryBody::Recording(recovered)),
        entry(6, AT + 5, EntryBody::Text(TextRead { characters: 118, lines: 3, text_kept: false, too_long: true })),
        entry(7, AT + 6, EntryBody::Text(TextRead { characters: 24, lines: 1, text_kept: true, too_long: false })),
        entry(8, AT + 7, EntryBody::Measure(Measure { mode: RulerMode::Box, width: 142, height: 68, copied: "142 x 68".to_owned() })),
    ]
}

pub(super) fn saved(folder: &Path, plan: impl FnOnce(&StoreRead) -> Vec<StoreOperation>) -> StoreRead {
    save_store(HistoryModule::Hexsnap, folder, AT, plan).expect("saved")
}

#[test]
fn every_kind_is_written_and_read_back_whole() {
    let scratch = ScratchDirectory::new("module_history_round_trip");
    let written = saved(&scratch.path, |_| adds(&every_kind()));
    assert_eq!(written.entries, every_kind());
    assert_eq!(read_store(&scratch.path).expect("read").entries, every_kind());
    let text = std::fs::read_to_string(store_path(&scratch.path)).unwrap();
    assert!(text.starts_with("; Hexsnap keeps here"), "{text}");
    assert!(text.contains("[history]\r\nschema = 1\r\n"), "{text}");
    assert!(text.contains(
        "[entry.20261109-145204-00001a2c-0002]\r\nkind = screenshot\r\ncreated = 2026-11-09T14:52:05Z\r\nmode = region\r\n\
         width = 1920\r\nheight = 1080\r\npayload_bytes = 1153433\r\n\r\n"
    ), "{text}");
    assert!(text.contains("file_id = 000000001a2b3c4d-abababababababababababababababab\r\nvolume = 1a2b3c4d\r\n"), "{text}");
    assert!(text.contains("volume = 0e5d0c4a\r\n"), "a volume with no file id keeps its serial: {text}");
    assert!(text.contains("payload = dropped\r\n") && text.contains("recovered = true\r\n"), "{text}");
    assert!(!text.contains("thumb_rev = 0") && !text.contains("text_kept = false"), "defaults are not written");
}

#[test]
fn a_hand_written_store_reads_into_the_entries_the_history_shows() {
    let scratch = ScratchDirectory::new("module_history_hand_written");
    let folder = scratch.path.join("Hexsnap").join("history");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(
        store_path(&folder),
        "[history]\nschema = 1\n\n\
         [entry.20261109-145204-00001a2c-0001]\nkind = screenshot\ncreated = 2026-11-09T14:52:04Z\nmode = region\n\
         width = 1920\nheight = 1080\nfile = C:\\Users\\person\\Pictures\\Screenshots\\Screenshot 2026-11-09 145204.png\n\
         size = 626688\nwritten = 134072551240000000\n\n\
         [entry.20261109-144811-00001a2c-0000]\nkind = recording\ncreated = 2026-11-09T14:48:11Z\n\
         file = C:\\Users\\person\\Videos\\Captures\\Recording 2026-11-09 144811.mp4\nsize = 50331648\n\
         written = 134072548910000000\nwidth = 1920\nheight = 1080\nduration_ms = 42000\nsound = system\n\n\
         [entry.20261109-143100-00001a2c-0002]\nkind = text\ncreated = 2026-11-09T14:31:00Z\ncharacters = 118\nlines = 3\n\n\
         [entry.20261109-135806-00001a2c-0003]\nkind = screenshot\ncreated = 2026-11-09T13:58:06Z\nmode = window\n\
         width = 1280\nheight = 720\npayload_bytes = 1153433\n\n\
         [entry.20261105-173012-00000f00-0001]\nkind = screenshot\ncreated = 2026-11-05T17:30:12Z\nmode = region\n\
         width = 1600\nheight = 900\npayload = dropped\n",
    )
    .unwrap();
    let read = read_store(&folder).expect("read");
    assert_eq!((read.condition, read.schema, read.others.len()), (StoreCondition::Read, 1, 0));
    let kinds: Vec<_> = read.entries.iter().map(|entry| format!("{:?}", entry.kind())).collect();
    assert_eq!(kinds, ["Screenshot", "Recording", "Text", "Screenshot", "Screenshot"]);
    let EntryBody::Recording(recording) = &read.entries[1].body else { panic!("a recording") };
    assert_eq!((recording.duration_ms, recording.sound, recording.width), (Some(42_000), Sound::System, Some(1920)));
    assert_eq!(read.entries[2].body, EntryBody::Text(TextRead { characters: 118, lines: 3, text_kept: false, too_long: false }));
    assert_eq!(read.entries[3].kept_payload_bytes(), Some(1_153_433), "clipboard-only, image kept");
    let EntryBody::Screenshot(gone) = &read.entries[4].body else { panic!("a screenshot") };
    assert_eq!((gone.payload, &gone.file), (Some(Payload::Dropped), &None), "Image no longer kept");
    let EntryBody::Screenshot(first) = &read.entries[0].body else { panic!("a screenshot") };
    let file = first.file.as_ref().expect("a file");
    assert_eq!((file.size, file.file_id, first.edited, first.thumb_rev), (626_688, None, None, 0), "optional keys absent");
    assert_eq!(file.volume, None, "a store older than the volume serial reads it as unknown");

    let measures = scratch.path.join("Hexspan").join("history");
    std::fs::create_dir_all(&measures).unwrap();
    std::fs::write(
        store_path(&measures),
        "[history]\nschema = 1\n[entry.20261109-124000-00002b00-0000]\nkind = measure\ncreated = 2026-11-09T12:40:00Z\n\
         mode = box\nwidth = 142\nheight = 68\ncopied = 142 x 68\n[entry.20261106-084400-00002b00-0001]\nkind = measure\n\
         created = 2026-11-06T08:44:00Z\nmode = line\nwidth = 960\nheight = 0\ncopied = 960\n",
    )
    .unwrap();
    let modes: Vec<_> = read_store(&measures).unwrap().entries.into_iter().map(|entry| match entry.body {
        EntryBody::Measure(measure) => (measure.mode, measure.copied),
        other => panic!("{other:?}"),
    }).collect();
    assert_eq!(modes, [(RulerMode::Box, "142 x 68".to_owned()), (RulerMode::Line, "960".to_owned())]);
}

#[test]
fn keys_and_entries_this_build_does_not_read_survive_a_save_in_place() {
    let scratch = ScratchDirectory::new("module_history_unknown");
    let original = "; mine\r\n[history]\r\nschema = 1\r\nfuture = yes\r\n\r\n\
                    [entry.20261109-145204-00001a2c-0001]\r\nkind = text\r\ncreated = 2026-11-09T14:52:04Z\r\n\
                    characters = 5\r\nlines = 1\r\nlanguage = fr\r\n\r\n\
                    [entry.20261109-145204-00001a2c-0002]\r\nkind = hologram\r\ncreated = 2026-11-09T14:52:05Z\r\nglow = 3\r\n\r\n\
                    [entry.20261109-145204-00001a2c-0003]\r\nkind = recording\r\ncreated = 2026-11-09T14:52:06Z\r\nsound = none\r\n\r\n\
                    [notes]\r\nmine = kept\r\n";
    std::fs::write(store_path(&scratch.path), original).unwrap();
    let before = read_store(&scratch.path).unwrap();
    assert_eq!(before.entries.len(), 1);
    let others: Vec<_> = before.others.iter().map(|other| (other.id.clone(), other.created)).collect();
    assert_eq!(others, [(id(2), Some(AT + 1)), (id(3), Some(AT + 2))], "unknown kind, and a recording missing its length");
    let added = entry(9, AT + 9, EntryBody::Text(TextRead { characters: 1, lines: 1, text_kept: false, too_long: false }));
    let update = EntryUpdate { id: id(1), keys: vec![("characters".to_owned(), "6".to_owned())] };
    let after = saved(&scratch.path, |_| [adds(std::slice::from_ref(&added)), update.operations()].concat());
    let text = std::fs::read_to_string(store_path(&scratch.path)).unwrap();
    assert!(text.starts_with(&original.replace("characters = 5", "characters = 6")), "{text}");
    assert_eq!((after.entries.len(), after.others.len()), (2, 2));
    assert_eq!(after.entry(&id(1)), before.entries[0].updated(&update).as_ref(), "the update reads the same in memory");
}

#[test]
fn an_update_record_sets_and_takes_out_keys_and_a_bad_one_reads_as_nothing() {
    let shot = entry(1, AT, shot(Some(Payload::Kept { bytes: 10 }), None));
    let dropped = shot.updated(&EntryUpdate::payload_dropped(&shot.id)).expect("still reads");
    assert_eq!(dropped.kept_payload_bytes(), None);
    assert!(matches!(dropped.body, EntryBody::Screenshot(Screenshot { payload: Some(Payload::Dropped), .. })));
    let saved_later = EntryUpdate {
        id: shot.id.clone(),
        keys: [("file", r"D:\Shots\a.png"), ("size", "10"), ("written", "7")].map(|(key, value)| (key.to_owned(), value.to_owned())).to_vec(),
    };
    let EntryBody::Screenshot(with_file) = shot.updated(&saved_later).unwrap().body else { panic!("a screenshot") };
    assert_eq!(with_file.file.map(|file| file.path), Some(PathBuf::from(r"D:\Shots\a.png")));
    let broken = EntryUpdate { id: shot.id.clone(), keys: vec![("width".to_owned(), String::new())] };
    assert_eq!(shot.updated(&broken), None, "a required key taken out");
}

#[test]
fn a_newer_schema_reads_but_is_never_saved() {
    let scratch = ScratchDirectory::new("module_history_newer");
    let newer = "[history]\r\nschema = 2\r\n[entry.20261109-145204-00001a2c-0001]\r\nkind = text\r\n\
                 created = 2026-11-09T14:52:04Z\r\ncharacters = 5\r\nlines = 1\r\n";
    std::fs::write(store_path(&scratch.path), newer).unwrap();
    let read = read_store(&scratch.path).unwrap();
    assert!(read.is_newer() && read.entries.len() == 1, "it still reads");
    let refused = save_store(HistoryModule::Hexsnap, &scratch.path, AT, |_| adds(&every_kind()));
    assert!(matches!(refused, Err(StoreNotSaved::Newer(2))), "{refused:?}");
    assert_eq!(std::fs::read_to_string(store_path(&scratch.path)).unwrap(), newer);
    std::fs::write(store_path(&scratch.path), "[history]\r\nschema = two\r\n").unwrap();
    assert!(read_store(&scratch.path).unwrap().is_newer(), "a schema that does not read is never saved over");
}

#[test]
fn a_broken_store_is_set_aside_whole_and_a_fresh_one_started() {
    let scratch = ScratchDirectory::new("module_history_broken");
    let path = store_path(&scratch.path);
    let torn: &[u8] = b"[history]\r\nschema = 1\r\n[entry.20261109-145204-00001a2c-0001]\r\nkind = te\xE2\x82";
    std::fs::write(&path, torn).unwrap();
    let read = read_store(&scratch.path).unwrap();
    assert_eq!((read.condition, read.entries.len()), (StoreCondition::Broken, 0));
    assert_eq!(std::fs::read(&path).unwrap(), torn, "a read never writes");
    let fresh = saved(&scratch.path, |read| {
        assert_eq!(read.condition, StoreCondition::SetAside, "planned against the fresh file");
        adds(&every_kind()[..1])
    });
    assert_eq!(fresh.entries.len(), 1);
    let aside = scratch.path.join("history.ini.broken-20261109-145204");
    assert_eq!(std::fs::read(&aside).unwrap(), torn, "set aside byte for byte");

    let nul: &[u8] = b"[history]\0schema = 1\r\n";
    std::fs::write(&path, nul).unwrap();
    saved(&scratch.path, |_| Vec::new());
    assert_eq!(std::fs::read(&aside).unwrap(), torn, "the first one is never written over");
    assert_eq!(std::fs::read(scratch.path.join("history.ini.broken-20261109-145204-2")).unwrap(), nul);
    assert_eq!(read_store(&scratch.path).unwrap().condition, StoreCondition::Read);
    assert_eq!(read_store(&scratch.path.join("absent")).unwrap().condition, StoreCondition::Absent);
}

#[test]
fn the_count_cap_removes_the_oldest_unknown_kinds_included() {
    let ids: Vec<_> = (0..5).map(id).collect();
    let made = vec![(ids[0].clone(), AT + 3), (ids[1].clone(), AT), (ids[2].clone(), AT), (ids[3].clone(), AT + 9), (ids[4].clone(), AT - 50)];
    assert_eq!(evicted(made.clone(), 3), [ids[4].clone(), ids[1].clone()], "made earliest first, ties by id");
    assert!(evicted(made, 5).is_empty());

    let scratch = ScratchDirectory::new("module_history_count_cap");
    let mut many: Vec<_> = (0..201).map(|counter| entry(counter, AT + i64::from(counter), shot(None, None))).collect();
    many[0].body = EntryBody::Text(TextRead { characters: 1, lines: 1, text_kept: false, too_long: false });
    let mut lines = adds(&many);
    lines.push(StoreOperation::InsertRecord {
        section: id(500).section(),
        lines: vec![format!("[{}]", id(500).section()), "kind = hologram".to_owned()],
        after: None,
    });
    let read = saved(&scratch.path, |_| lines);
    let cuts = CapCuts::of(&read, &[], HistoryModule::Hexspan);
    assert_eq!(cuts.evicted[..2], [id(0), id(500)], "the unknown entry sorts by its id's second");
    assert_eq!(cuts.evicted.len(), 2);
    let capped = save_store(HistoryModule::Hexspan, &scratch.path, AT, |read| CapCuts::of(read, &[], HistoryModule::Hexspan).operations()).unwrap();
    assert_eq!((capped.entries.len(), capped.others.len()), (200, 0));
}

#[test]
fn the_payload_cap_keeps_the_newest_50_or_500_mb_and_the_rest_read_as_no_longer_kept() {
    const MB: u64 = 1024 * 1024;
    let payloads = |sizes: &[u64]| -> Vec<(EntryId, i64, u64)> {
        sizes.iter().enumerate().map(|(index, bytes)| (id(index as u16), AT + index as i64, *bytes)).collect()
    };
    let by_count = payloads_dropped(payloads(&[MB; 52]));
    assert_eq!(by_count, [id(1), id(0)], "past the newest 50, newest first");
    let by_bytes = payloads_dropped(payloads(&[100 * MB, 200 * MB, 250 * MB, 100 * MB]));
    assert_eq!(by_bytes, [id(1)], "the third newest would pass 500 MB; the oldest still fits");
    assert!(payloads_dropped(payloads(&[200 * MB, 200 * MB, 100 * MB])).is_empty(), "exactly 500 MB fits");
    assert!(payloads_dropped(payloads(&[MB; 50])).is_empty());

    let scratch = ScratchDirectory::new("module_history_payload_cap");
    let shots: Vec<_> = (0..53)
        .map(|counter| entry(counter, AT + i64::from(counter), shot(Some(Payload::Kept { bytes: MB }), None)))
        .collect();
    saved(&scratch.path, |_| adds(&shots));
    let capped = saved(&scratch.path, |read| CapCuts::of(read, &[], HistoryModule::Hexsnap).operations());
    assert_eq!(capped.entries.len(), 53, "entries stay");
    let gone: Vec<_> = capped.entries.iter().filter(|entry| entry.kept_payload_bytes().is_none()).map(|entry| entry.id.clone()).collect();
    assert_eq!(gone, [id(0), id(1), id(2)]);
    assert!(matches!(capped.entries[0].body, EntryBody::Screenshot(Screenshot { payload: Some(Payload::Dropped), .. })));
    let again = CapCuts::of(&capped, &[], HistoryModule::Hexsnap);
    assert_eq!(again, CapCuts::default(), "a dropped image is not counted again");
}
