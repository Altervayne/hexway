//! Text read from the screen through the writer on scratch folders: with the
//! setting on, the full text lands in a file beside its entry and a Remove
//! or a Clear of that entry deletes it; with it off, only the counts reach
//! the disk and no file or store line holds a word of the text.

// -- Std Imports --
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

// -- Crate Imports --
use super::entries::text_note;
use super::purge_order::{PurgeDone, PurgeOrder};
use super::writer::{ModuleHistoryWriter, StoreFolders, WriterCommand, WriterHands};
use crate::config::module_history::{EntryBody, EntryId, HistoryModule, PayloadKind, PurgeScope, payload_path, read_history, store_path};
use crate::config::scratch::ScratchDirectory;
use crate::config::{HEXSNAP_FILE, HexsnapSettings, SettingsPaths, load_side_settings};
use crate::platform::rename_never_replacing;

// 2026-11-13T09:00:00Z.
const NOW: u64 = 1_794_560_400;
const ON: &str = "[hexsnap]\nschema = 1\n[history]\nkeep_text = true\n";
const OFF: &str = "[hexsnap]\nschema = 1\n[history]\nkeep_text = false\n";
const WORDS: &str = "Invoice 2026-114\r\nTotal 1 420,00 EUR";

fn fixed_clock() -> SystemTime {
    UNIX_EPOCH + Duration::from_secs(NOW)
}

const HANDS: WriterHands = WriterHands { clock: fixed_clock, rename: rename_never_replacing };

fn folders(scratch: &ScratchDirectory) -> StoreFolders {
    StoreFolders { hexsnap: scratch.path.join("Hexsnap").join("history"), hexspan: scratch.path.join("Hexspan").join("history") }
}

/// Hexsnap's settings as a file on `scratch` holding `text` says them, read
/// as the application reads them.
fn settings_of(scratch: &ScratchDirectory, text: &str) -> HexsnapSettings {
    let file = scratch.write("Roaming-settings.ini", text.as_bytes());
    let paths = SettingsPaths { settings_file: file, backup_directory: None };
    load_side_settings(HEXSNAP_FILE, Some(&paths)).0.snap_settings().clone()
}

/// Note `WORDS` read from the screen the way a read is noted, under the
/// settings a file holding `settings_text` gives, through a writer that stops
/// at once; the id it was noted under.
fn note(scratch: &ScratchDirectory, folders: &StoreFolders, settings_text: &str) -> EntryId {
    let id = EntryId::allocate(NOW as i64).expect("in range");
    let (entry, payload) = text_note(id.clone(), NOW as i64, WORDS, &settings_of(scratch, settings_text));
    let writer = ModuleHistoryWriter::spawn(folders.clone(), HANDS).expect("started");
    assert!(writer.send(WriterCommand::Add(entry, payload)));
    writer.quit();
    id
}

/// A purge of `ids` from Hexsnap's store at `scope`, run to its end.
fn purge(folders: &StoreFolders, ids: Vec<EntryId>, scope: PurgeScope) {
    let heard = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&heard);
    let reply = Arc::new(move |done: PurgeDone| sink.lock().expect("not poisoned").push(done));
    let writer = ModuleHistoryWriter::spawn(folders.clone(), HANDS).expect("started");
    assert!(writer.send(WriterCommand::Purge(PurgeOrder { module: HistoryModule::Hexsnap, ids: ids.clone(), scope, reply: Some(reply) })));
    writer.quit();
    assert_eq!(*heard.lock().expect("not poisoned"), [PurgeDone { ids, gone: true }]);
}

/// Every file under `folder`, whatever its depth.
fn files(folder: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    for entry in std::fs::read_dir(folder).into_iter().flatten().flatten() {
        let path = entry.path();
        if path.is_dir() { found.extend(files(&path)) } else { found.push(path) }
    }
    found
}

#[test]
fn with_the_setting_on_the_full_text_is_kept_beside_its_entry_and_a_remove_deletes_it() {
    let scratch = ScratchDirectory::new("keep_text_on_remove");
    let folders = folders(&scratch);
    let id = note(&scratch, &folders, ON);
    let kept = payload_path(&folders.hexsnap, &id, PayloadKind::Text);
    assert_eq!(std::fs::read_to_string(&kept).expect("the text kept"), WORDS);
    let read = read_history(&folders.hexsnap, NOW as i64).expect("the store reads");
    let EntryBody::Text(text) = &read.entries[0].body else { panic!("a text entry") };
    assert!(text.text_kept && (text.lines, text.characters) == (2, 36), "{text:?}");
    purge(&folders, vec![id], PurgeScope::Entries);
    assert!(!kept.exists(), "the entry's removal took its text");
}

#[test]
fn a_clear_of_the_whole_module_deletes_the_kept_text_too() {
    let scratch = ScratchDirectory::new("keep_text_on_clear");
    let folders = folders(&scratch);
    let id = note(&scratch, &folders, ON);
    let other = note(&scratch, &folders, ON);
    let (kept, also) = (payload_path(&folders.hexsnap, &id, PayloadKind::Text), payload_path(&folders.hexsnap, &other, PayloadKind::Text));
    assert!(kept.exists() && also.exists());
    purge(&folders, vec![id, other], PurgeScope::Everything);
    assert!(!kept.exists() && !also.exists(), "no kept text survives a Clear");
}

#[test]
fn with_the_setting_off_no_word_of_the_text_reaches_the_disk() {
    let scratch = ScratchDirectory::new("keep_text_off");
    let folders = folders(&scratch);
    let id = note(&scratch, &folders, OFF);
    let unset = note(&scratch, &folders, "[hexsnap]\nschema = 1\n");
    assert!(!payload_path(&folders.hexsnap, &unset, PayloadKind::Text).exists(), "off is the default");
    assert!(!payload_path(&folders.hexsnap, &id, PayloadKind::Text).exists());
    let read = read_history(&folders.hexsnap, NOW as i64).expect("the store reads");
    let EntryBody::Text(text) = &read.entries[0].body else { panic!("a text entry") };
    assert!(!text.text_kept && (text.lines, text.characters) == (2, 36), "the counts only: {text:?}");
    assert!(store_path(&folders.hexsnap).exists(), "the entry itself is kept");
    for file in files(&scratch.path) {
        let bytes = std::fs::read(&file).expect("readable");
        let held = |needle: &str| bytes.windows(needle.len()).any(|window| window == needle.as_bytes());
        assert!(!held("Invoice") && !held("1 420"), "{} holds the text", file.display());
    }
}
