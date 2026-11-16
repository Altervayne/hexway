//! The pick history as the app lists it. It is read from `history.ini`
//! once, and again only when the file's size or write time changed since it
//! was last read, so a pick made by another program (`hexpick.exe`) shows
//! without the app watching the file. Picks made here are kept in hand until
//! the file holds them, and laid over every re-read, because the writer
//! saves a moment after the pick and a re-read in between must not lose it.
//! A pick is kept in hand for a short grace after its instant, long enough for
//! the writer to save it, and no longer: after that the file alone decides, so
//! a colour another program cleared, or that fell off the size, never comes
//! back. A colour removed here leaves `in_hand` too, so a re-read before the
//! writer saved the removal does not lay it back.

// -- Std Imports --
use std::path::Path;
use std::time::SystemTime;

// -- Crate Imports --
use super::history::{HistoryChange, PickHistory, load_history};
use crate::config::HexColour;

/// The most picks kept in hand; the writer saves long before this many.
const IN_HAND_KEPT: usize = 64;

/// Seconds a pick stays in hand: past the writer's longest wait (2 s) and its
/// retries on a held lock.
const IN_HAND_GRACE: i64 = 10;

/// What a stat says of the file: enough to tell it changed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct HistoryStamp {
    size: u64,
    written: Option<SystemTime>,
}

/// The stamp of the file at `path`; `None` for no file, or one a stat cannot
/// reach.
fn history_stamp(path: Option<&Path>) -> Option<HistoryStamp> {
    let metadata = std::fs::metadata(path?).ok()?;
    Some(HistoryStamp { size: metadata.len(), written: metadata.modified().ok() })
}

/// The list the colour history window shows.
#[derive(Debug, Default)]
pub struct ColourBook {
    history: PickHistory,
    /// The stamp the list was read at; `None` before the first read.
    seen: Option<Option<HistoryStamp>>,
    /// Picks made here, as colours and instants, oldest first.
    in_hand: Vec<(HexColour, i64)>,
}

impl ColourBook {
    /// The colours, newest first.
    pub fn colours(&self) -> &[HexColour] {
        self.history.colours()
    }

    /// The history, with the time of each pick the file holds.
    pub fn history(&self) -> &PickHistory {
        &self.history
    }

    /// Read the file at `path` if it was never read, `now` being seconds
    /// since 1970 UTC. One stat and one read the first time, nothing after.
    pub fn read_once(&mut self, path: Option<&Path>, size: u32, now: i64) {
        if self.seen.is_none() {
            self.read(path, size, history_stamp(path), now);
        }
    }

    /// Read the file again if its size or write time changed since the last
    /// read; one stat otherwise. Returns whether it was read.
    pub fn read_if_changed(&mut self, path: Option<&Path>, size: u32, now: i64) -> bool {
        let stamp = history_stamp(path);
        if self.seen == Some(stamp) {
            return false;
        }
        self.read(path, size, stamp, now);
        true
    }

    /// `colour` picked at `at`, now, before the writer has saved it.
    pub fn pick(&mut self, colour: HexColour, size: u32, at: i64) {
        self.history.pick(colour, size, at);
        self.in_hand.retain(|(_, held)| at.saturating_sub(*held) < IN_HAND_GRACE);
        self.in_hand.push((colour, at));
        if self.in_hand.len() > IN_HAND_KEPT {
            self.in_hand.remove(0);
        }
    }

    /// The history emptied.
    pub fn clear(&mut self, size: u32) {
        self.history = std::mem::take(&mut self.history).changed(&HistoryChange::Cleared, size);
        self.in_hand.clear();
    }

    /// `colour` taken out of the history, as picked at `picked`; a pick of it
    /// made since stays.
    pub fn remove(&mut self, colour: HexColour, picked: i64, size: u32) {
        self.history = std::mem::take(&mut self.history).changed(&HistoryChange::Removed { colour, picked }, size);
        self.in_hand.retain(|(held, at)| *held != colour || *at > picked);
    }

    fn read(&mut self, path: Option<&Path>, size: u32, stamp: Option<HistoryStamp>, now: i64) {
        // The stamp is taken before the read, so a write in between reads as a change next time.
        self.seen = Some(stamp);
        let mut read = load_history(path, size);
        self.in_hand.retain(|(colour, at)| now.saturating_sub(*at) < IN_HAND_GRACE && read.is_newer_than_file(*colour, *at));
        for (colour, at) in &self.in_hand {
            read.pick(*colour, size, *at);
        }
        self.history = read;
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::ColourBook;
    use crate::config::HexColour;
    use crate::config::hexpick::history::{HistoryChange, save_history};
    use crate::config::scratch::ScratchDirectory;
    use std::fs::OpenOptions;
    use std::time::{Duration, SystemTime};

    /// An instant long after any fixture pick, past the grace.
    const LATER: i64 = 100_000;

    fn colour(text: &str) -> HexColour {
        HexColour::parse(text).expect("a fixture colour")
    }

    fn texts(book: &ColourBook) -> Vec<String> {
        book.colours().iter().map(|colour| colour.canonical_text()).collect()
    }

    fn save(path: &std::path::Path, text: &str, at: i64) {
        save_history(path, &HistoryChange::Picked(vec![(colour(text), at)]), 50).expect("saved");
    }

    #[test]
    fn the_file_is_read_again_only_after_its_size_or_write_time_changed() {
        let scratch = ScratchDirectory::new("colour_book_gate");
        let path = scratch.path.join("history.ini");
        let mut book = ColourBook::default();
        book.read_once(Some(&path), 50, LATER);
        assert!(!book.read_if_changed(Some(&path), 50, LATER), "no file before, none now");

        save(&path, "#111111", 1_000);
        assert!(book.read_if_changed(Some(&path), 50, LATER), "a file appeared");
        assert_eq!(texts(&book), ["#111111"]);
        assert!(!book.read_if_changed(Some(&path), 50, LATER), "unchanged: one stat, no read");
        assert!(!book.read_if_changed(Some(&path), 50, LATER));

        save(&path, "#222222", 2_000);
        assert!(book.read_if_changed(Some(&path), 50, LATER), "the size changed");
        assert_eq!(texts(&book), ["#222222", "#111111"]);

        // The same size, a different write time.
        let before = std::fs::read(&path).unwrap();
        let file = OpenOptions::new().write(true).open(&path).unwrap();
        file.set_modified(SystemTime::now() + Duration::from_secs(3600)).unwrap();
        drop(file);
        assert_eq!(std::fs::read(&path).unwrap(), before);
        assert!(book.read_if_changed(Some(&path), 50, LATER), "the write time changed");
        assert!(!book.read_if_changed(Some(&path), 50, LATER));

        std::fs::remove_file(&path).unwrap();
        assert!(book.read_if_changed(Some(&path), 50, LATER), "the file went");
        assert!(book.colours().is_empty());
    }

    #[test]
    fn read_once_reads_a_single_time() {
        let scratch = ScratchDirectory::new("colour_book_once");
        let path = scratch.path.join("history.ini");
        save(&path, "#111111", 1_000);
        let mut book = ColourBook::default();
        book.read_once(Some(&path), 50, LATER);
        save(&path, "#222222", 2_000);
        book.read_once(Some(&path), 50, LATER);
        assert_eq!(texts(&book), ["#111111"], "read once, whatever changed");
        assert!(book.read_if_changed(Some(&path), 50, LATER));
        assert_eq!(texts(&book), ["#222222", "#111111"]);
    }

    #[test]
    fn a_pick_the_writer_has_not_saved_survives_a_re_read_and_is_dropped_once_saved() {
        let scratch = ScratchDirectory::new("colour_book_in_hand");
        let path = scratch.path.join("history.ini");
        save(&path, "#111111", 1_000);
        let mut book = ColourBook::default();
        book.read_once(Some(&path), 50, 2_000);
        book.pick(colour("#222222"), 50, 2_000);
        assert_eq!(texts(&book), ["#222222", "#111111"]);

        // Another program picks; ours is not on disk yet.
        save(&path, "#333333", 1_500);
        assert!(book.read_if_changed(Some(&path), 50, 2_001));
        assert_eq!(texts(&book), ["#222222", "#333333", "#111111"], "ours laid over the file's");

        // The writer saves it.
        save(&path, "#222222", 2_000);
        assert!(book.read_if_changed(Some(&path), 50, 2_002));
        assert_eq!(texts(&book), ["#222222", "#333333", "#111111"]);
        assert_eq!(book.history().picked_at(colour("#222222")), Some(2_000));
        assert!(book.in_hand.is_empty(), "the file holds it now");

        book.pick(colour("#444444"), 50, 3_000);
        book.clear(50);
        assert!(book.colours().is_empty() && book.in_hand.is_empty());
    }

    #[test]
    fn a_pick_once_saved_is_not_brought_back_by_a_clear_or_a_smaller_size() {
        let scratch = ScratchDirectory::new("colour_book_resurrect");
        let path = scratch.path.join("history.ini");
        let mut book = ColourBook::default();
        book.read_once(Some(&path), 50, 1_000);
        book.pick(colour("#111111"), 50, 1_000);
        save(&path, "#111111", 1_000);

        // Another program clears the file; the grace is long past at the next read.
        save_history(&path, &HistoryChange::Cleared, 50).expect("cleared");
        assert!(book.read_if_changed(Some(&path), 50, LATER));
        assert!(book.colours().is_empty(), "the file alone decides: {:?}", texts(&book));

        // The same with the size: the colour fell off, the book does not put it back.
        let mut book = ColourBook::default();
        book.read_once(Some(&path), 50, 1_000);
        book.pick(colour("#111111"), 50, 1_000);
        for (text, at) in [("#111111", 1_000), ("#222222", 1_001), ("#333333", 1_002)] {
            save(&path, text, at);
        }
        assert!(book.read_if_changed(Some(&path), 2, LATER));
        assert_eq!(texts(&book), ["#333333", "#222222"]);
    }
}
