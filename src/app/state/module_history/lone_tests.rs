//! The history as a module's own program holds it, on scratch folders: it
//! is the same `ModuleHistoryApp` Hexway holds, with no role in it. A note
//! starts the writer when none runs, and the drop writes what was noted; a
//! drop with a removal held, the writer stuck on a stalled drive and the
//! reader stuck in a file probe waits for all its workers no longer than one
//! stop deadline, joining the idle ones, so a program that exits right after
//! a capture, or that a setup asks to quit, never hangs. The work a lone
//! program stays open for ends with its answer or its worker.

// -- Std Imports --
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

// -- Crate Imports --
use super::ModuleHistoryApp;
use super::hold::{HistoryHold, HoldKind};
use crate::app::module_history::{
    FeedItem, FileRecycler, ModuleHistoryReader, ModuleHistoryWriter, ReadRequest, ReadSources, ReaderHands,
    StillReader, StoreFolders, WriterCommand, WriterHands, entry_of_measure, entry_of_recovered,
};
use crate::app::request_worker::STOP_DEADLINE;
use crate::config::RulerMode;
use crate::config::module_history::{EntryId, FileReference, FileSighting, read_history, spool_count, store_path};
use crate::config::scratch::ScratchDirectory;
use crate::platform::rename_never_replacing;

fn now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).expect("after 1970").as_secs() as i64
}

fn folders(scratch: &ScratchDirectory) -> StoreFolders {
    StoreFolders { hexsnap: scratch.path.join("snap"), hexspan: scratch.path.join("span") }
}

/// Wait for `done`, looking every 20 ms; long enough that only a hang fails.
fn soon(mut done: impl FnMut() -> bool) -> bool {
    let started = Instant::now();
    while started.elapsed() < Duration::from_secs(60) {
        if done() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    false
}

#[test]
fn a_note_starts_the_writer_when_none_runs_and_the_drop_writes_it() {
    let scratch = ScratchDirectory::new("module_history_lone_first_note");
    let folders = folders(&scratch);
    let mut history = ModuleHistoryApp::new(Some(folders.clone()), WriterHands::SYSTEM);
    assert!(history.writer.is_none(), "nothing runs before the first note");
    let at = now();
    let measure = entry_of_measure(EntryId::from_parts(at, 11, 1).expect("in range"), at, RulerMode::Line, (301, 1), "301");
    history.send(WriterCommand::Add(measure.clone(), None));
    assert!(history.writer.is_some(), "the note started it");
    // A drop leaves a writer slower than the stop deadline to finish on its
    // own, so what it writes is waited for.
    drop(history);
    let folded = || spool_count(&folders.hexspan) == 0 && store_path(&folders.hexspan).exists();
    assert!(soon(folded), "written and folded as the writer stops");
    let read = read_history(&folders.hexspan, at).expect("the store reads");
    assert_eq!(read.entries.iter().map(|entry| &entry.id).collect::<Vec<_>>(), [&measure.id]);
}

#[test]
fn a_recycle_or_a_copy_holds_the_program_until_its_answer_or_its_worker_s_end() {
    let holds = |history: &ModuleHistoryApp| history.work_awaited().map(|work| work.holds(Instant::now()));
    let mut history = ModuleHistoryApp::new(None, WriterHands::SYSTEM);
    assert_eq!(holds(&history), [false, false], "nothing asked");
    history.recycler = Some(FileRecycler::spawn(|| {}).expect("started"));
    history.stills = Some(StillReader::spawn(|| {}).expect("started"));
    history.recycles_asked.push_back(Instant::now());
    (history.still_key, history.copy_asked) = (Some(7), Some(Instant::now()));
    assert_eq!(holds(&history), [true, true], "both still to answer");
    history.recycles_asked.pop_front();
    history.still_key = None;
    assert_eq!(holds(&history), [false, false], "both answered");
    history.recycles_asked.push_back(Instant::now());
    history.still_key = Some(7);
    let (recycler, stills) = (history.recycler.as_ref().expect("held"), history.stills.as_ref().expect("held"));
    recycler.signal_stop();
    stills.signal_stop();
    assert!(soon(|| holds(&history) == [false, false]), "their workers ended: no answer will come");
}

/// Set while the test below holds the writer's renames back.
static RENAMES_HELD: AtomicBool = AtomicBool::new(false);
/// Set while the test below holds the reader's probe back, and set by the
/// probe once it is held.
static PROBE_HELD: AtomicBool = AtomicBool::new(false);
static PROBE_ENTERED: AtomicBool = AtomicBool::new(false);

fn held_rename(from: &std::path::Path, to: &std::path::Path) -> std::io::Result<()> {
    while RENAMES_HELD.load(Ordering::SeqCst) {
        std::thread::sleep(Duration::from_millis(10));
    }
    rename_never_replacing(from, to)
}

fn held_probe(file: &FileReference) -> FileSighting {
    PROBE_ENTERED.store(true, Ordering::SeqCst);
    while PROBE_HELD.load(Ordering::SeqCst) {
        std::thread::sleep(Duration::from_millis(10));
    }
    (ReaderHands::SYSTEM.probe)(file)
}

#[test]
fn a_drop_with_a_removal_held_and_two_workers_stuck_waits_one_stop_deadline_in_all() {
    let scratch = ScratchDirectory::new("module_history_lone_bounded_drop");
    let folders = folders(&scratch);
    let video = scratch.write("Screen Recording.mp4", b"a recording");
    let at = now();
    let recorded = entry_of_recovered(EntryId::from_parts(at, 12, 1).expect("in range"), at, &video);
    let writer = ModuleHistoryWriter::spawn(folders.clone(), WriterHands::SYSTEM).expect("started");
    assert!(writer.send(WriterCommand::Add(recorded.clone(), None)));
    writer.quit();

    RENAMES_HELD.store(true, Ordering::SeqCst);
    PROBE_HELD.store(true, Ordering::SeqCst);
    let stalled = WriterHands { clock: SystemTime::now, rename: held_rename };
    let mut history = ModuleHistoryApp::new(Some(folders.clone()), stalled);
    let measure = entry_of_measure(EntryId::from_parts(at, 12, 2).expect("in range"), at, RulerMode::Box, (3, 4), "3 x 4");
    history.send(WriterCommand::Add(measure, None));
    history.hold = Some(HistoryHold::new(vec![FeedItem::Entry(recorded.clone())], HoldKind::Remove, Instant::now()));
    let sources = ReadSources { stores: folders.clone(), colours: None };
    let hands = ReaderHands { clock: SystemTime::now, probe: held_probe };
    let reader = ModuleHistoryReader::spawn(sources, hands, || {}).expect("started");
    assert!(reader.ask(ReadRequest { shown: vec![recorded.id.clone()], colour_size: 0 }));
    history.reader = Some(reader);
    history.stills = Some(StillReader::spawn(|| {}).expect("started"));
    history.recycler = Some(FileRecycler::spawn(|| {}).expect("started"));
    assert!(soon(|| PROBE_ENTERED.load(Ordering::SeqCst)), "the reader is in its probe");

    // What the drop does, step by step, so who missed the deadline is seen.
    let started = Instant::now();
    history.commit_held_entries();
    let missed = history.stop_workers(started + STOP_DEADLINE);
    drop(history);
    let waited = started.elapsed();
    assert_eq!(missed, ["writer", "reader"], "the idle copy and recycle workers were joined, not let go");
    assert!(waited >= STOP_DEADLINE - Duration::from_millis(100), "the writer was given its deadline: {waited:?}");
    // Two stuck workers waited for one deadline each would take two.
    assert!(waited < STOP_DEADLINE * 2, "one deadline for every worker, not one each: {waited:?}");

    // Let the detached threads finish before their folders go.
    RENAMES_HELD.store(false, Ordering::SeqCst);
    PROBE_HELD.store(false, Ordering::SeqCst);
    let landed = || spool_count(&folders.hexspan) == 0 && store_path(&folders.hexspan).exists();
    assert!(soon(landed), "once the drive answers, the detached writer still lands its records");
    std::thread::sleep(Duration::from_millis(200));
}
