//! The pick history's writer: a thread that adds picks to `history.ini` off
//! the UI thread, where a slow or redirected drive can block. A burst of
//! picks is debounced into one write: the writer saves once 500 ms pass with
//! no newer pick, or 2 s after the first unsaved one. The file's writer lock
//! refuses at once when another program holds it, so a save that finds it
//! held waits a moment and tries again, a few times. A save that is still
//! refused is told to the UI thread, which says so, and dropped; picks in
//! hand are saved before the thread ends. Its owner waits for that up to the
//! stop deadline, then leaves it to the process exit. Nothing here reads a
//! personal path into a message.

// -- Std Imports --
use std::path::{Path, PathBuf};
use std::sync::PoisonError;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::request_worker::{OutcomeQueue, STOP_DEADLINE, finish_thread_by};
use super::workers::WorkerSpawnError;
use crate::config::{HexColour, HistoryChange, HistoryNotSaved, save_history};

/// How the writer waits: for a quiet spell before it saves, at most this long
/// after the first unsaved pick, and between and among its attempts when the
/// file's lock is held.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Timing {
    pub(super) quiet: Duration,
    pub(super) longest: Duration,
    pub(super) pause: Duration,
    pub(super) attempts: u32,
}

impl Timing {
    pub(super) const STANDARD: Timing = Timing {
        quiet: Duration::from_millis(500),
        longest: Duration::from_secs(2),
        pause: Duration::from_millis(50),
        attempts: 5,
    };
}

/// A pick to add, with the size the history is kept to and the instant it
/// was made at, in seconds since 1970 UTC, read by the caller.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Pick {
    colour: HexColour,
    size: u32,
    at: i64,
}

enum Command {
    Pick(Pick),
    /// Empty the history; the favourites are not in this file.
    Clear,
    /// Take one colour out; the favourites are not in this file.
    Remove(Removal),
    Stop,
}

/// A colour to take out, as picked at `picked` (seconds since 1970 UTC),
/// with the size the history is kept to. A pick of it made later stays.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Removal {
    colour: HexColour,
    picked: i64,
    size: u32,
}

impl Removal {
    fn change(self) -> HistoryChange {
        HistoryChange::Removed { colour: self.colour, picked: self.picked }
    }
}

/// What a burst brought besides its picks, applied before them.
#[derive(Debug, Default, PartialEq, Eq)]
struct Asides {
    /// A clear came: what was picked before it is gone.
    cleared: bool,
    /// Colours to take out. A colour picked after its removal is not taken
    /// out.
    removed: Vec<Removal>,
}

/// The running writer. Dropping it stops it, which saves the picks in hand,
/// and joins the thread, or leaves it once the stop deadline passed.
pub(in crate::app) struct HistoryWriter {
    commands: Sender<Command>,
    /// Receives one message as the thread's last act.
    done: Receiver<()>,
    thread: Option<JoinHandle<()>>,
}

impl HistoryWriter {
    /// Start the writer for the history at `path`. A save that stays
    /// refused is queued to `refused` and announced through `notify`.
    pub(in crate::app) fn spawn(
        path: PathBuf,
        refused: OutcomeQueue<HistoryNotSaved>,
        notify: impl Fn() + Send + 'static,
    ) -> Result<HistoryWriter, WorkerSpawnError> {
        HistoryWriter::spawn_timed(path, Timing::STANDARD, refused, notify)
    }

    pub(super) fn spawn_timed(
        path: PathBuf,
        timing: Timing,
        refused: OutcomeQueue<HistoryNotSaved>,
        notify: impl Fn() + Send + 'static,
    ) -> Result<HistoryWriter, WorkerSpawnError> {
        let (commands, receiver) = channel::<Command>();
        let (done_sender, done) = channel();
        let thread = thread::Builder::new()
            .name("history-writer".to_owned())
            .spawn(move || {
                write_until_stopped(&receiver, &path, timing, &refused, &notify);
                let _ = done_sender.send(());
            })
            .map_err(|error| WorkerSpawnError::ThreadCreationFailed {
                worker_name: "history-writer".to_owned(),
                reason: error.to_string(),
            })?;
        Ok(HistoryWriter { commands, done, thread: Some(thread) })
    }

    /// Ask the writer to save the picks in hand and stop, without waiting.
    pub(in crate::app) fn signal_stop(&self) {
        let _ = self.commands.send(Command::Stop);
    }

    /// Wait for the writer until `deadline`: join it once it is done, or
    /// leave it to the process exit and say so. Returns whether this call
    /// joined it.
    pub(in crate::app) fn finish_by(&mut self, deadline: Instant) -> bool {
        finish_thread_by("history-writer", &mut self.thread, &self.done, deadline)
    }

    /// Add `colour`, picked at `at`, to the history, kept to `size` colours.
    /// Returns false when the writer has stopped.
    pub(in crate::app) fn pick(&self, colour: HexColour, size: u32, at: i64) -> bool {
        self.commands.send(Command::Pick(Pick { colour, size, at })).is_ok()
    }

    /// Empty the history, after the picks the writer holds. Returns false
    /// when the writer has stopped.
    pub(in crate::app) fn clear(&self) -> bool {
        self.commands.send(Command::Clear).is_ok()
    }

    /// Take `colour`, as picked at `picked`, out of the history, kept to
    /// `size` colours, after the picks the writer holds; a pick of it made
    /// later stays. Returns false when the writer has stopped.
    pub(in crate::app) fn remove(&self, colour: HexColour, picked: i64, size: u32) -> bool {
        self.commands.send(Command::Remove(Removal { colour, picked, size })).is_ok()
    }
}

impl Drop for HistoryWriter {
    fn drop(&mut self) {
        self.signal_stop();
        self.finish_by(Instant::now() + STOP_DEADLINE);
    }
}

/// Serve picks and clears until told to stop: wait for one, gather the burst
/// it starts, save it, say when that was refused.
fn write_until_stopped(
    commands: &Receiver<Command>,
    path: &Path,
    timing: Timing,
    refused: &OutcomeQueue<HistoryNotSaved>,
    notify: &dyn Fn(),
) {
    let say = |result: Result<(), HistoryNotSaved>| {
        if let Err(not_saved) = result {
            eprintln!("hexway: {not_saved}");
            refused.lock().unwrap_or_else(PoisonError::into_inner).push(not_saved);
            notify();
        }
    };
    loop {
        let first = match commands.recv() {
            Ok(Command::Pick(pick)) => pick,
            Ok(Command::Clear) => {
                say(save_change(path, &HistoryChange::Cleared, 0, timing));
                continue;
            }
            Ok(Command::Remove(removal)) => {
                say(save_change(path, &removal.change(), removal.size, timing));
                continue;
            }
            Ok(Command::Stop) | Err(_) => return,
        };
        let mut asides = Asides::default();
        let (burst, stopped) = gather_burst(commands, first, timing, &mut asides);
        if asides.cleared {
            // A clear in the burst empties what came before it.
            say(save_change(path, &HistoryChange::Cleared, 0, timing));
        }
        for removal in asides.removed {
            say(save_change(path, &removal.change(), removal.size, timing));
        }
        say(save_burst(path, &burst, timing));
        if stopped {
            return;
        }
    }
}

/// `first` and every pick that follows before a quiet spell of `timing.quiet`
/// or `timing.longest` since `first`, oldest first, and whether a stop came.
/// A clear in the burst drops the picks and removals before it; a removal
/// drops the picks of its colour made no later than the pick it removes,
/// and a pick drops the removals of its colour before it. What is not a pick
/// lands in `asides`.
fn gather_burst(commands: &Receiver<Command>, first: Pick, timing: Timing, asides: &mut Asides) -> (Vec<Pick>, bool) {
    let started = Instant::now();
    let mut burst = vec![first];
    loop {
        let left = timing.longest.saturating_sub(started.elapsed());
        if left.is_zero() {
            return (burst, false);
        }
        match commands.recv_timeout(timing.quiet.min(left)) {
            Ok(Command::Pick(pick)) => {
                asides.removed.retain(|removal| removal.colour != pick.colour);
                burst.push(pick);
            }
            Ok(Command::Clear) => {
                burst.clear();
                asides.removed.clear();
                asides.cleared = true;
            }
            Ok(Command::Remove(removal)) => {
                burst.retain(|pick| pick.colour != removal.colour || pick.at > removal.picked);
                if !burst.iter().any(|pick| pick.colour == removal.colour) {
                    asides.removed.push(removal);
                }
            }
            Ok(Command::Stop) | Err(RecvTimeoutError::Disconnected) => return (burst, true),
            Err(RecvTimeoutError::Timeout) => return (burst, false),
        }
    }
}

/// Write `burst` to the history at `path` in one save, trying again while the
/// file's lock is held, up to `timing.attempts` times. The history is kept to
/// the newest pick's size; a size of 0 keeps none, so nothing is written.
fn save_burst(path: &Path, burst: &[Pick], timing: Timing) -> Result<(), HistoryNotSaved> {
    let Some(newest) = burst.last() else {
        return Ok(());
    };
    if newest.size == 0 {
        return Ok(());
    }
    let change = HistoryChange::Picked(burst.iter().map(|pick| (pick.colour, pick.at)).collect());
    save_change(path, &change, newest.size, timing)
}

/// Apply `change` to the history at `path`, trying again while the file's
/// lock is held, up to `timing.attempts` times.
fn save_change(path: &Path, change: &HistoryChange, size: u32, timing: Timing) -> Result<(), HistoryNotSaved> {
    let mut attempt = 1;
    loop {
        match save_history(path, change, size) {
            Ok(_) => return Ok(()),
            Err(not_saved) if not_saved.is_busy() && attempt < timing.attempts => {
                attempt += 1;
                thread::sleep(timing.pause);
            }
            Err(not_saved) => return Err(not_saved),
        }
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{Asides, Command, HistoryWriter, Pick, Removal, Timing, gather_burst, save_burst};
    use crate::app::request_worker::outcome_queue;
    use crate::config::HexColour;
    use crate::config::scratch::ScratchDirectory;
    use std::fs::OpenOptions;
    use std::os::windows::fs::OpenOptionsExt;
    use std::path::{Path, PathBuf};
    use std::sync::atomic::{AtomicU32, Ordering};
    use std::sync::{Arc, mpsc};
    use std::time::{Duration, Instant};

    const QUICK: Timing = Timing {
        quiet: Duration::from_millis(60),
        longest: Duration::from_millis(400),
        pause: Duration::from_millis(30),
        attempts: 6,
    };

    /// A throwaway folder, removed on drop, with a history file's path in it.
    struct Scratch(ScratchDirectory);

    impl Scratch {
        fn new(name: &str) -> Scratch {
            Scratch(ScratchDirectory::new(&format!("history_writer_{name}")))
        }

        fn history(&self) -> PathBuf {
            self.0.path.join("history.ini")
        }
    }

    /// The instant every fixture pick is made at; the clock is never read here.
    const AT: i64 = 1_794_235_923;

    fn pick(text: &str, size: u32) -> Pick {
        Pick { colour: HexColour::parse(text).expect("a fixture colour"), size, at: AT }
    }

    /// The writer lock of `history` held, as another program holding it would.
    fn hold_lock(history: &Path) -> std::fs::File {
        let mut name = history.as_os_str().to_owned();
        name.push(".lock");
        OpenOptions::new().write(true).create(true).truncate(false).share_mode(0).open(name).expect("the lock opens")
    }

    fn colours_in(history: &Path) -> String {
        std::fs::read_to_string(history).unwrap_or_default()
    }

    #[test]
    fn a_burst_of_picks_is_gathered_into_one_batch_and_a_quiet_spell_ends_it() {
        let (sender, receiver) = mpsc::channel();
        for text in ["#222222", "#333333"] {
            sender.send(Command::Pick(pick(text, 50))).unwrap();
        }
        let (burst, stopped) = gather_burst(&receiver, pick("#111111", 50), QUICK, &mut Asides::default());
        assert_eq!(burst.len(), 3, "the first and the two that followed at once");
        assert!(!stopped, "a quiet spell, not a stop");
        sender.send(Command::Stop).unwrap();
        let (last, stopped) = gather_burst(&receiver, pick("#444444", 50), QUICK, &mut Asides::default());
        assert_eq!((last.len(), stopped), (1, true), "a stop ends the burst at once");
    }

    #[test]
    fn a_steady_stream_is_cut_after_the_longest_wait() {
        let (sender, receiver) = mpsc::channel();
        let feeder = std::thread::spawn(move || {
            for _ in 0..40 {
                if sender.send(Command::Pick(pick("#555555", 50))).is_err() {
                    return;
                }
                std::thread::sleep(Duration::from_millis(20));
            }
        });
        let started = std::time::Instant::now();
        let (burst, stopped) = gather_burst(&receiver, pick("#111111", 50), QUICK, &mut Asides::default());
        assert!(!stopped && burst.len() > 1);
        assert!(started.elapsed() < Duration::from_millis(900), "cut at the longest wait, not carried on for the whole stream");
        drop(receiver);
        feeder.join().unwrap();
    }

    #[test]
    fn a_save_waits_for_a_lock_that_comes_free_and_says_so_when_it_does_not() {
        let scratch = Scratch::new("lock");
        let history = scratch.history();
        let held = hold_lock(&history);
        let releaser = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(40));
            drop(held);
        });
        let burst = [pick("#111111", 50), pick("#222222", 50)];
        save_burst(&history, &burst, QUICK).expect("saved once the lock came free");
        releaser.join().unwrap();
        assert!(colours_in(&history).contains("#222222, #111111"), "newest first: {}", colours_in(&history));

        let stuck = hold_lock(&history);
        let refused = save_burst(&history, &[pick("#999999", 50)], QUICK).expect_err("the lock stays held");
        assert!(refused.is_busy());
        assert!(!colours_in(&history).contains("#999999"), "nothing was written");
        drop(stuck);
    }

    #[test]
    fn a_clear_empties_what_came_before_it_and_keeps_the_picks_made_after() {
        let scratch = Scratch::new("clear");
        let refused = outcome_queue();
        let writer = HistoryWriter::spawn_timed(scratch.history(), QUICK, Arc::clone(&refused), || {}).expect("spawned");
        assert!(writer.pick(HexColour::parse("#111111").unwrap(), 50, AT));
        assert!(writer.pick(HexColour::parse("#222222").unwrap(), 50, AT));
        assert!(writer.clear());
        assert!(writer.pick(HexColour::parse("#333333").unwrap(), 50, AT));
        drop(writer);
        let written = colours_in(&scratch.history());
        assert!(written.contains("colours = #333333\r\n"), "{written:?}");
        assert!(!written.contains("#111111") && !written.contains("#222222"));
        let again = HistoryWriter::spawn_timed(scratch.history(), QUICK, refused, || {}).expect("spawned");
        assert!(again.clear());
        drop(again);
        assert!(!colours_in(&scratch.history()).contains("colours ="), "emptied: no key at all");
    }

    #[test]
    fn a_removal_in_a_burst_drops_the_picks_before_it_and_a_pick_after_it_stands() {
        let (sender, receiver) = mpsc::channel();
        let (red, blue, green) = (HexColour::parse("#FF0000").unwrap(), HexColour::parse("#0000FF").unwrap(), HexColour::parse("#00FF00").unwrap());
        let removal = |colour, picked| Removal { colour, picked, size: 50 };
        sender.send(Command::Pick(Pick { at: AT + 30, ..pick("#00FF00", 50) })).unwrap();
        sender.send(Command::Remove(removal(red, AT))).unwrap();
        sender.send(Command::Remove(removal(blue, AT))).unwrap();
        sender.send(Command::Pick(pick("#0000FF", 50))).unwrap();
        sender.send(Command::Remove(removal(green, AT))).unwrap();
        let mut asides = Asides::default();
        let (burst, _) = gather_burst(&receiver, pick("#FF0000", 50), QUICK, &mut asides);
        let colours: Vec<HexColour> = burst.iter().map(|pick| pick.colour).collect();
        assert_eq!(colours, [green, blue], "red went; green was picked after the pick removed; blue was picked again");
        assert_eq!(asides, Asides { cleared: false, removed: vec![removal(red, AT)] }, "green's removal is moot");
    }

    #[test]
    fn a_colour_picked_again_while_its_removal_was_held_keeps_its_new_pick() {
        let scratch = Scratch::new("picked_again");
        let writer = HistoryWriter::spawn_timed(scratch.history(), QUICK, outcome_queue(), || {}).expect("spawned");
        for text in ["#111111", "#222222"] {
            assert!(writer.pick(HexColour::parse(text).unwrap(), 50, AT));
        }
        drop(writer);
        let writer = HistoryWriter::spawn_timed(scratch.history(), QUICK, outcome_queue(), || {}).expect("spawned");
        assert!(writer.pick(HexColour::parse("#111111").unwrap(), 50, AT + 30), "picked again inside the hold");
        drop(writer);
        let writer = HistoryWriter::spawn_timed(scratch.history(), QUICK, outcome_queue(), || {}).expect("spawned");
        assert!(writer.remove(HexColour::parse("#111111").unwrap(), AT, 50), "the hold commits the first pick's removal");
        drop(writer);
        assert!(colours_in(&scratch.history()).contains("colours = #111111, #222222\r\n"), "the new pick stays");
    }

    #[test]
    fn a_removed_colour_leaves_the_history_and_the_favourites_file_beside_it_is_untouched() {
        let scratch = Scratch::new("remove");
        let settings = scratch.0.write("settings.ini", b"[favourites]\r\ncolours = #111111\r\n");
        let writer = HistoryWriter::spawn_timed(scratch.history(), QUICK, outcome_queue(), || {}).expect("spawned");
        for text in ["#111111", "#222222", "#333333"] {
            assert!(writer.pick(HexColour::parse(text).unwrap(), 50, AT));
        }
        drop(writer);
        let writer = HistoryWriter::spawn_timed(scratch.history(), QUICK, outcome_queue(), || {}).expect("spawned");
        assert!(writer.remove(HexColour::parse("#111111").unwrap(), AT, 50));
        drop(writer);
        let written = colours_in(&scratch.history());
        assert!(written.contains("colours = #333333, #222222\r\n"), "{written:?}");
        assert!(!written.contains("111111"), "its time went with it: {written:?}");
        assert_eq!(std::fs::read(settings).unwrap(), b"[favourites]\r\ncolours = #111111\r\n", "the favourites stay");
    }

    #[test]
    fn a_history_of_size_zero_writes_nothing() {
        let scratch = Scratch::new("zero");
        save_burst(&scratch.history(), &[pick("#111111", 0)], QUICK).expect("nothing to save");
        assert!(!scratch.history().exists());
    }

    #[test]
    fn the_writer_saves_a_burst_once_and_what_is_in_hand_when_it_stops() {
        let scratch = Scratch::new("writer");
        let announced = Arc::new(AtomicU32::new(0));
        let refused = outcome_queue();
        let writer = {
            let announced = Arc::clone(&announced);
            HistoryWriter::spawn_timed(scratch.history(), QUICK, Arc::clone(&refused), move || {
                announced.fetch_add(1, Ordering::SeqCst);
            })
            .expect("spawned")
        };
        for text in ["#111111", "#222222", "#333333"] {
            assert!(writer.pick(HexColour::parse(text).unwrap(), 50, AT));
        }
        drop(writer);
        assert!(colours_in(&scratch.history()).contains("#333333, #222222, #111111"));
        let written = colours_in(&scratch.history());
        assert!(written.contains("[picked]\r\n") && written.contains("111111 = 2026-11-09T14:52:03Z\r\n"), "{written:?}");
        assert_eq!(announced.load(Ordering::SeqCst), 0, "no refusal to announce");
        assert!(refused.lock().unwrap().is_empty());
    }

    #[test]
    fn a_stop_waits_no_longer_than_its_deadline_for_a_writer_held_by_the_lock() {
        let scratch = Scratch::new("bounded");
        let stuck = hold_lock(&scratch.history());
        let patient = Timing { quiet: Duration::from_millis(10), longest: Duration::from_millis(20), pause: Duration::from_millis(100), attempts: 100 };
        let mut writer = HistoryWriter::spawn_timed(scratch.history(), patient, outcome_queue(), || {}).expect("spawned");
        assert!(writer.pick(HexColour::parse("#ABCDEF").unwrap(), 50, AT));
        // The burst is cut and its save waits on the held lock.
        std::thread::sleep(Duration::from_millis(80));
        let started = std::time::Instant::now();
        writer.signal_stop();
        assert!(!writer.finish_by(std::time::Instant::now() + Duration::from_millis(100)), "left to the process exit");
        // Generous: the suite runs in parallel under load.
        assert!(started.elapsed() < Duration::from_secs(5), "the owner waited only to the deadline");
        drop(stuck);
        let saved = (0..250).any(|_| {
            std::thread::sleep(Duration::from_millis(20));
            colours_in(&scratch.history()).contains("#ABCDEF")
        });
        assert!(saved, "left to itself, the writer still saves once the lock comes free");
        drop(writer);
    }

    #[test]
    fn a_refused_save_is_queued_and_announced() {
        let scratch = Scratch::new("refused");
        let stuck = hold_lock(&scratch.history());
        let announced = Arc::new(AtomicU32::new(0));
        let refused = outcome_queue();
        let mut writer = {
            let announced = Arc::clone(&announced);
            HistoryWriter::spawn_timed(scratch.history(), QUICK, Arc::clone(&refused), move || {
                announced.fetch_add(1, Ordering::SeqCst);
            })
            .expect("spawned")
        };
        assert!(writer.pick(HexColour::parse("#123456").unwrap(), 50, AT));
        writer.signal_stop();
        assert!(writer.finish_by(Instant::now() + Duration::from_secs(30)), "it ends with the lock still held");
        drop(stuck);
        assert_eq!(announced.load(Ordering::SeqCst), 1);
        let queued = refused.lock().unwrap();
        assert_eq!(queued.len(), 1);
        assert!(queued[0].is_busy());
    }
}
