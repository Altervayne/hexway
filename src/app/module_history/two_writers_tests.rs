//! Two processes writing one module's store at once, as a module's own
//! program and a running Hexway do, each with its own writer thread, on a
//! scratch folder: every add of either lands, an entry one removes is never
//! brought back by the other's late write-back of where its file moved, and
//! a Clear in one spares what the other added meanwhile.

// -- Std Imports --
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

// -- Crate Imports --
use super::entries::{CaptureNote, CaptureWrite};
use super::purge_order::PurgeOrder;
use super::writer::{ModuleHistoryWriter, StoreFolders, WriterCommand, WriterHands};
use crate::config::CaptureMode;
use crate::config::module_history::{EntryId, FileReference, HistoryEntry, HistoryModule, PurgeScope, read_history, store_path};
use crate::config::scratch::ScratchDirectory;

/// The pid parts the two processes' ids carry.
const LONE: u32 = 0x0000_1111;
const HEXWAY: u32 = 0x0000_2222;

fn now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).expect("after 1970").as_secs() as i64
}

/// A screenshot saved to `file`, made by the process `pid`.
fn shot(pid: u32, counter: u16, file: &Path) -> WriterCommand {
    let at = now();
    let mut note = CaptureNote::new(EntryId::from_parts(at, pid, counter).expect("in range"), at, CaptureMode::Region, (8, 8));
    let CaptureWrite::Add(entry, payload) = note.write(Some(file), None) else { panic!("an add") };
    WriterCommand::Add(entry, payload)
}

fn id_of(command: &WriterCommand) -> EntryId {
    let WriterCommand::Add(HistoryEntry { id, .. }, _) = command else { panic!("an add") };
    id.clone()
}

fn purge(ids: &[&WriterCommand], scope: PurgeScope) -> WriterCommand {
    let ids = ids.iter().map(|command| id_of(command)).collect();
    WriterCommand::Purge(PurgeOrder { module: HistoryModule::Hexsnap, ids, scope, reply: None })
}

fn listed(folder: &Path) -> Vec<EntryId> {
    let mut ids: Vec<EntryId> = read_history(folder, now()).expect("the store reads").entries.into_iter().map(|entry| entry.id).collect();
    ids.sort_by_key(ToString::to_string);
    ids
}

fn sorted(commands: &[&WriterCommand]) -> Vec<EntryId> {
    let mut ids: Vec<EntryId> = commands.iter().map(|command| id_of(command)).collect();
    ids.sort_by_key(ToString::to_string);
    ids
}

fn both(folders: &StoreFolders) -> (ModuleHistoryWriter, ModuleHistoryWriter) {
    let spawn = || ModuleHistoryWriter::spawn(folders.clone(), WriterHands::SYSTEM).expect("started");
    (spawn(), spawn())
}

#[test]
fn two_processes_keep_each_other_s_adds_and_never_bring_back_what_the_other_removed() {
    let scratch = ScratchDirectory::new("module_history_two_processes");
    let folders = StoreFolders { hexsnap: scratch.path.join("snap"), hexspan: scratch.path.join("span") };
    let file = scratch.write("Screenshot.png", b"a png");
    let moved_to = scratch.write("Moved.png", b"a png");
    let moved = FileReference { path: moved_to, size: 5, written: 1, file_id: None, volume: None };
    let (lone_one, lone_two, hexway_one, hexway_two) = (shot(LONE, 1, &file), shot(LONE, 2, &file), shot(HEXWAY, 1, &file), shot(HEXWAY, 2, &file));

    // Both add at once, and both fold as they stop: whichever finds the
    // store held leaves its records for the next fold, and the read sees them.
    let (lone, hexway) = both(&folders);
    for (writer, command) in [(&lone, &lone_one), (&hexway, &hexway_one), (&lone, &lone_two), (&hexway, &hexway_two)] {
        assert!(writer.send(command.clone()));
    }
    lone.quit();
    hexway.quit();
    assert_eq!(listed(&folders.hexsnap), sorted(&[&lone_one, &lone_two, &hexway_one, &hexway_two]));

    // The lone window removes Hexway's first capture while Hexway writes back
    // where its file moved, before and after the removal, and adds again.
    let hexway_three = shot(HEXWAY, 3, &file);
    let (lone, hexway) = both(&folders);
    assert!(hexway.send(WriterCommand::Moved(id_of(&hexway_one), moved.clone())));
    assert!(lone.send(purge(&[&hexway_one], PurgeScope::Entries)));
    assert!(hexway.send(hexway_three.clone()));
    lone.quit();
    assert!(hexway.send(WriterCommand::Moved(id_of(&hexway_one), moved)));
    hexway.quit();
    assert_eq!(listed(&folders.hexsnap), sorted(&[&lone_one, &lone_two, &hexway_two, &hexway_three]), "removed stays removed");

    // Hexway clears what it listed while the lone program captures again.
    let lone_three = shot(LONE, 3, &file);
    let (lone, hexway) = both(&folders);
    assert!(hexway.send(purge(&[&lone_one, &lone_two, &hexway_two, &hexway_three], PurgeScope::Everything)));
    assert!(lone.send(lone_three.clone()));
    lone.quit();
    hexway.quit();
    assert_eq!(listed(&folders.hexsnap), [id_of(&lone_three)], "the Clear spares the add it never read");
    let store = std::fs::read_to_string(store_path(&folders.hexsnap)).expect("folded");
    assert!(!store.contains(&id_of(&hexway_one).section()), "{store}");
}
