//! The modules' history on the UI thread. Every birth point (a still's
//! capture, text read from the screen, a recording's end, the recordings a
//! crash cut short, a measure copied) calls the one seam, `note_history`
//! (`note`), ahead of anything that could lose its entry, in Hexway and in
//! a module's own program alike. A note only sends to the writer thread: it
//! never touches the disk, never waits, and never changes the capture it is
//! about. The writer starts once the app has started, so its thread is never
//! made in front of a chip; one that died is started again at the next note.
//! A note that cannot be made is dropped, and why is said once per run.
//! Reading the history back is asked of the reader thread (`read`), which
//! starts at the first ask; its answers come back through the work-results
//! signal, as do the thumbnails the views ask of their own worker
//! (`thumbs`). Hexway's History element and its dot are `pip` and `panel`;
//! the panel's rows are `panel_rows` and what they ask is `panel_actions`;
//! the ways in that are no click on the element (a chip's link, Start, the
//! shortcut) are `reach`;
//! the history window lists the same rows, and what it asks of the reader and
//! the thumbnails is `window`. What the person removes is held for Undo and
//! written later (`hold`, `undo`); a file they delete goes to the Recycle
//! Bin first and leaves the history at once (`actions`).

// Submodules.
mod actions;
#[cfg(test)]
mod birth_tests;
mod edit_lookup;
mod hold;
#[cfg(test)]
mod hold_tests;
#[cfg(test)]
mod lone_tests;
mod note;
mod panel;
mod panel_actions;
mod panel_rows;
mod pip;
mod read;
mod reach;
mod thumbs;
mod undo;
mod window;
mod window_colours;
mod window_facts;
mod window_pictures;
mod workers;

// -- Std Imports --
use std::cell::RefCell;
use std::collections::VecDeque;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

// -- Crate Imports --
use pip::HistoryPip;
use thumbs::HistoryThumbs;
use hold::HistoryHold;
pub(super) use hold::HoldKind;
use window::WindowAsk;
use crate::app::module_history::{
    FileRecycler, KnownHistory, ModuleHistoryReader, ModuleHistoryWriter, PurgeDone, ReaderHands, ReplacedCaptures,
    StillReader, StoreFolders, WriterCommand, WriterHands,
};
use crate::app::request_worker::{OutcomeQueue, STOP_DEADLINE, outcome_queue};
use crate::config::hexpick_history_path;
use crate::config::module_history::EntryId;
use crate::platform::ImagePixels;
use crate::ui::HistoryNotice;

/// What was said once per run.
#[derive(Default)]
struct Said {
    /// The clock was outside the years an id can name.
    no_id: bool,
    /// `%LOCALAPPDATA%` is unset, so the stores have no place.
    no_folder: bool,
    not_started: bool,
    stopped: bool,
    /// The reader could not be started, or stopped.
    reader_lost: bool,
    /// `state.ini` has no place or no writer, so the History dot's time is
    /// not kept.
    no_state: bool,
}

/// The modules' history as the UI thread holds it.
pub(super) struct ModuleHistoryApp {
    /// The stores' folders, read from the environment as the app is built.
    folders: Option<StoreFolders>,
    hands: WriterHands,
    writer: Option<ModuleHistoryWriter>,
    /// Hexpick's `history.ini`, which the reader lists the colours of.
    colour_history: Option<PathBuf>,
    reader_hands: ReaderHands,
    reader: Option<ModuleHistoryReader>,
    /// What the reader's answers said.
    known: KnownHistory,
    /// Stills a newer capture replaced, waiting for their late answers.
    replaced: ReplacedCaptures,
    /// The thumbnails the views asked for.
    thumbs: HistoryThumbs,
    /// Stills whose history thumbnail waits for their save to be asked:
    /// the still's serial, its pixels (shared, not copied) and its id.
    masters_waiting: Vec<(u64, ImagePixels, EntryId)>,
    /// The History element's dot.
    pip: HistoryPip,
    /// The entries whose files the reader was last asked about for the
    /// panel; none while the panel is closed.
    panel_asked: Option<Vec<EntryId>>,
    /// The device pixels of the wells the panel last asked pictures for.
    panel_pixels: Option<(u32, u32)>,
    /// What the history window last asked of the reader and the thumbnails.
    window: WindowAsk,
    /// A page with history rows showed at the last look, so it asks the reader
    /// once as it comes into view.
    space_page_shown: bool,
    /// The worker that reads a still for the clipboard, started on the first
    /// copy.
    stills: Option<StillReader>,
    /// The row whose still is being read or put on the clipboard.
    still_key: Option<u64>,
    /// How the clipboard copies of stills ended, by row: whether each
    /// failed, left by the copy that ran outside the handler.
    copy_results: Rc<RefCell<Vec<(u64, bool)>>>,
    /// The last removal, held for Undo until it is written.
    hold: Option<HistoryHold>,
    /// What the window's foot says besides the removal, and until when.
    notices: Vec<(HistoryNotice, Instant)>,
    /// How the writer's purges went, left by the writer.
    purges: OutcomeQueue<PurgeDone>,
    /// The worker that sends files to the Recycle Bin, started on the first
    /// delete.
    recycler: Option<FileRecycler>,
    /// When each Recycle Bin request not answered yet was handed over,
    /// oldest first.
    recycles_asked: VecDeque<Instant>,
    /// When the copy under way (`still_key`) was handed over.
    copy_asked: Option<Instant>,
    /// Whether the window's tick runs, and whether a confirm was arming at
    /// its last step.
    ticking: bool,
    arming: bool,
    said: Said,
}

impl Drop for ModuleHistoryApp {
    /// A removal still held is written as the history drops, before the
    /// writer stops. Every worker of the history then stops within one stop
    /// deadline they share, the writer first, so a quit waits for them all
    /// no longer than for one.
    fn drop(&mut self) {
        self.commit_held_entries();
        self.stop_workers(Instant::now() + STOP_DEADLINE);
    }
}

impl ModuleHistoryApp {
    /// Stop as the state drops, within the quit's budget: a removal still
    /// held goes to the writer, which is waited for until `writer_by`, then
    /// every other worker until `others_by`. The drop that follows finds
    /// them stopped or let go.
    pub(super) fn stop_by(&mut self, writer_by: Instant, others_by: Instant) {
        self.commit_held_entries();
        if let Some(writer) = self.writer.as_mut() {
            writer.signal_stop();
            writer.finish_by(writer_by);
        }
        self.stop_workers(others_by);
    }

    /// The history for the stores in `folders`, its writer and reader not
    /// started.
    pub(super) fn new(folders: Option<StoreFolders>, hands: WriterHands) -> ModuleHistoryApp {
        ModuleHistoryApp {
            folders,
            hands,
            writer: None,
            colour_history: hexpick_history_path(),
            reader_hands: ReaderHands::SYSTEM,
            reader: None,
            known: KnownHistory::default(),
            replaced: ReplacedCaptures::default(),
            thumbs: HistoryThumbs::default(),
            masters_waiting: Vec::new(),
            pip: HistoryPip::default(),
            panel_asked: None,
            panel_pixels: None,
            window: WindowAsk::default(),
            space_page_shown: false,
            stills: None,
            still_key: None,
            copy_results: Rc::default(),
            hold: None,
            notices: Vec::new(),
            purges: outcome_queue(),
            recycler: None,
            recycles_asked: VecDeque::new(),
            copy_asked: None,
            ticking: false,
            arming: false,
            said: Said::default(),
        }
    }

    /// Start the writer, unless it runs; whether it does.
    pub(super) fn start_writer(&mut self) -> bool {
        if self.writer.is_some() {
            return true;
        }
        let Some(folders) = self.folders.clone() else {
            if !std::mem::replace(&mut self.said.no_folder, true) {
                eprintln!("hexway: %LOCALAPPDATA% is unset; the modules' history is not kept");
            }
            return false;
        };
        match ModuleHistoryWriter::spawn(folders, self.hands) {
            Ok(writer) => self.writer = Some(writer),
            Err(error) if !std::mem::replace(&mut self.said.not_started, true) => {
                eprintln!("hexway: {error}; the modules' history is not kept");
            }
            Err(_) => {}
        }
        self.writer.is_some()
    }

    /// Hand `command` to the writer. One that died is said once, and a new
    /// one started for it.
    fn send(&mut self, command: WriterCommand) {
        if !self.start_writer() {
            return;
        }
        if self.writer.as_ref().is_some_and(|writer| writer.send(command.clone())) {
            return;
        }
        if !std::mem::replace(&mut self.said.stopped, true) {
            eprintln!("hexway: the modules' history writer stopped; a new one is started");
        }
        self.writer = None;
        if self.start_writer() && !self.writer.as_ref().is_some_and(|writer| writer.send(command)) {
            self.writer = None;
        }
    }

    /// A new entry id for something made at `now`, with `now` in seconds
    /// since 1970 UTC; `None`, said once, while the clock reads outside the
    /// years an id can name.
    fn new_id(&mut self, now: SystemTime) -> Option<(EntryId, i64)> {
        let seconds = match now.duration_since(UNIX_EPOCH) {
            Ok(since) => i64::try_from(since.as_secs()).unwrap_or(i64::MAX),
            Err(before) => i64::try_from(before.duration().as_secs()).map_or(i64::MIN, |seconds| -seconds),
        };
        let id = EntryId::allocate(seconds);
        if id.is_none() && !std::mem::replace(&mut self.said.no_id, true) {
            eprintln!("hexway: the clock reads outside the years 1900 to 2200, so the modules' history keeps nothing");
        }
        Some((id?, seconds))
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::ModuleHistoryApp;
    use crate::app::module_history::{StoreFolders, WriterCommand, WriterHands, entry_of_measure};
    use crate::config::RulerMode;
    use crate::config::module_history::{EntryId, store_path};
    use crate::config::scratch::ScratchDirectory;
    use std::time::{Duration, Instant, UNIX_EPOCH};

    #[test]
    fn an_id_is_made_at_the_present_second_and_a_clock_out_of_range_makes_none() {
        let mut history = ModuleHistoryApp::new(None, WriterHands::SYSTEM);
        let (id, created) = history.new_id(UNIX_EPOCH + Duration::from_secs(1_794_560_400)).expect("in range");
        assert_eq!((created, id.instant()), (1_794_560_400, Some(1_794_560_400)));
        assert!(id.to_string().starts_with("20261113-090000-"));
        let year_2300 = UNIX_EPOCH + Duration::from_secs(10_413_792_000);
        assert_eq!(history.new_id(year_2300), None, "no id, and the capture goes on");
        assert!(history.said.no_id);
        assert_eq!(history.new_id(year_2300), None, "said once, still none");
        let before_1970 = UNIX_EPOCH - Duration::from_secs(86_400);
        assert_eq!(history.new_id(before_1970).map(|(_, created)| created), Some(-86_400));
        assert!(history.writer.is_none(), "making an id starts no writer");
    }

    #[test]
    fn a_writer_that_died_is_said_once_and_a_new_one_takes_the_note() {
        let scratch = ScratchDirectory::new("module_history_app_restart");
        let folders = StoreFolders { hexsnap: scratch.path.join("snap"), hexspan: scratch.path.join("span") };
        let mut history = ModuleHistoryApp::new(Some(folders.clone()), WriterHands::SYSTEM);
        assert!(history.start_writer());
        let dying = history.writer.as_mut().expect("started");
        assert!(dying.end_by(Instant::now() + Duration::from_secs(60)), "it ended");
        let measure = |counter| {
            let id = EntryId::from_parts(1_794_560_400, 9, counter).expect("in range");
            WriterCommand::Add(entry_of_measure(id, 1_794_560_400, RulerMode::Box, (3, 4), "3 x 4"), None)
        };
        history.send(measure(1));
        assert!(history.said.stopped && history.writer.is_some(), "said, and a new writer runs");
        history.send(measure(2));
        history.writer.take().expect("the new writer").quit();
        let store = std::fs::read_to_string(store_path(&folders.hexspan)).expect("folded at the stop");
        assert_eq!(store.matches("[entry.").count(), 2, "the note the dead writer missed landed too: {store}");
    }

    #[test]
    fn with_no_place_for_the_stores_nothing_starts_and_it_is_said_once() {
        let mut history = ModuleHistoryApp::new(None, WriterHands::SYSTEM);
        assert!(!history.start_writer());
        assert!(history.said.no_folder);
        assert!(!history.start_writer() && history.writer.is_none());
    }
}
