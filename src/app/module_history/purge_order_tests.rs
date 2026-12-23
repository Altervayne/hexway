//! Removals through the writer on scratch folders: a purge runs after
//! everything handed over before it, so an entry added after a Clear
//! gathered its ids stays; the capture files are never touched; and a store
//! another writer holds keeps every entry and says so to the reply.

// -- Std Imports --
use std::fs::OpenOptions;
use std::os::windows::fs::OpenOptionsExt;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

// -- Crate Imports --
use super::entries::{CaptureNote, CaptureWrite};
use super::purge_order::{PurgeDone, PurgeOrder};
use super::writer::{ModuleHistoryWriter, StoreFolders, WriterCommand, WriterHands};
use crate::config::CaptureMode;
use crate::config::module_history::{EntryId, HistoryEntry, HistoryModule, PayloadKind, PurgeScope, payload_path, read_history, store_path};
use crate::config::scratch::ScratchDirectory;
use crate::platform::rename_never_replacing;

// 2026-11-13T09:00:00Z.
const NOW: u64 = 1_794_560_400;

fn fixed_clock() -> SystemTime {
    UNIX_EPOCH + Duration::from_secs(NOW)
}

const HANDS: WriterHands = WriterHands { clock: fixed_clock, rename: rename_never_replacing };

fn folders(scratch: &ScratchDirectory) -> StoreFolders {
    StoreFolders { hexsnap: scratch.path.join("Hexsnap").join("history"), hexspan: scratch.path.join("Hexspan").join("history") }
}

/// A screenshot's add: saved as `saved`, or kept as a clipboard-only image.
fn shot(saved: Option<&Path>) -> WriterCommand {
    let id = EntryId::allocate(NOW as i64).expect("in range");
    let mut note = CaptureNote::new(id, NOW as i64, CaptureMode::Region, (8, 8));
    let png: Arc<[u8]> = Arc::from(&b"\x89PNG kept"[..]);
    let CaptureWrite::Add(entry, payload) = note.write(saved, Some(&png)) else { panic!("an add") };
    WriterCommand::Add(entry, payload)
}

fn id_of(command: &WriterCommand) -> EntryId {
    let WriterCommand::Add(HistoryEntry { id, .. }, _) = command else { panic!("an add") };
    id.clone()
}

/// A purge of `ids` from Hexsnap's store, its answers kept in `heard`.
fn purge_of(ids: Vec<EntryId>, heard: &Arc<Mutex<Vec<PurgeDone>>>) -> WriterCommand {
    let heard = Arc::clone(heard);
    let reply = Arc::new(move |done: PurgeDone| heard.lock().expect("not poisoned").push(done));
    WriterCommand::Purge(PurgeOrder { module: HistoryModule::Hexsnap, ids, scope: PurgeScope::Entries, reply: Some(reply) })
}

#[test]
fn a_clear_takes_only_the_ids_it_gathered_and_keeps_the_capture_files() {
    let scratch = ScratchDirectory::new("module_history_purge_clear");
    let folders = folders(&scratch);
    let capture = scratch.write("Screenshot.png", b"\x89PNG the person's file");
    let (saved, clipboard) = (shot(Some(&capture)), shot(None));
    let gathered = vec![id_of(&saved), id_of(&clipboard)];
    let writer = ModuleHistoryWriter::spawn(folders.clone(), HANDS).expect("started");
    assert!(writer.send(saved) && writer.send(clipboard));
    // Made after the Clear gathered its ids, before the purge ran.
    let later = shot(None);
    let later_id = id_of(&later);
    assert!(writer.send(later));
    let heard = Arc::new(Mutex::new(Vec::new()));
    assert!(writer.send(purge_of(gathered.clone(), &heard)));
    writer.quit();
    assert_eq!(*heard.lock().expect("not poisoned"), [PurgeDone { ids: gathered.clone(), gone: true }]);
    let read = read_history(&folders.hexsnap, NOW as i64).expect("the store reads");
    let held: Vec<&EntryId> = read.entries.iter().map(|entry| &entry.id).collect();
    assert_eq!(held, [&later_id], "only the later add stays");
    assert_eq!(std::fs::read(&capture).expect("still there"), b"\x89PNG the person's file", "the capture file is never touched");
    assert!(!payload_path(&folders.hexsnap, &gathered[1], PayloadKind::Image).exists(), "the kept image went with its entry");
    assert!(payload_path(&folders.hexsnap, &later_id, PayloadKind::Image).exists(), "the later one keeps its image");
}

#[test]
fn a_store_another_writer_holds_keeps_every_entry_and_the_reply_says_so() {
    let scratch = ScratchDirectory::new("module_history_purge_held");
    let folders = folders(&scratch);
    let add = shot(None);
    let id = id_of(&add);
    let writer = ModuleHistoryWriter::spawn(folders.clone(), HANDS).expect("started");
    assert!(writer.send(add));
    writer.quit();
    let mut lock_name = store_path(&folders.hexsnap).into_os_string();
    lock_name.push(".lock");
    let held = OpenOptions::new().write(true).create(true).truncate(false).share_mode(0).open(lock_name).expect("the lock opens");
    let heard = Arc::new(Mutex::new(Vec::new()));
    let writer = ModuleHistoryWriter::spawn(folders.clone(), HANDS).expect("started");
    assert!(writer.send(purge_of(vec![id.clone()], &heard)));
    writer.quit();
    drop(held);
    assert_eq!(*heard.lock().expect("not poisoned"), [PurgeDone { ids: vec![id.clone()], gone: false }]);
    let read = read_history(&folders.hexsnap, NOW as i64).expect("the store reads");
    assert!(read.entries.iter().any(|entry| entry.id == id), "kept");
}
