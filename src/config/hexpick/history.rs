//! The pick history, `%LOCALAPPDATA%\Hexpick\history.ini`: one list of
//! colours under `[history]`, newest first, each `#RRGGBB`, and when each was
//! picked under `[picked]`. A colour picked again moves to the front, and
//! past the size the settings give, the oldest falls off. It is state, not
//! intent: it never roams and keeps no save point. A pick must always save:
//! if the `[picked]` section cannot take its lines, the colours are saved
//! alone and the section is left as it is. A save is a change applied to the
//! file as it reads under the writer lock, so what another process or an
//! earlier failed read missed is never lost. An entry that does not read is
//! dropped; a file that does not decode counts as empty and is replaced by
//! the next save, while a file that cannot be read at all is never saved
//! over.

// -- Std Imports --
use std::io;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

// -- Crate Imports --
use super::favourites::stored_colour;
use super::picked::{PickedTimes, clamped};
use crate::config::HexColour;
use crate::config::decode::decode;
use crate::config::ini::parse;
use crate::config::settings::{
    SaveOutcome, SettingsPaths, StoreOperation, read_settings_bytes, save_without_save_points,
};
use crate::config::state_file::snapshot_with;
use crate::config::write_lock::{LockRefused, WriteLock};

const SECTION_HISTORY: &str = "history";
const KEY_COLOURS: &str = "colours";
/// Whether a damaged `[picked]` section was said this run.
static SAID_PICKED_REFUSED: AtomicBool = AtomicBool::new(false);
const HEADER: &str = "; Hexpick keeps here the colours you picked, newest first, and when. Deleting it clears the list.";

/// The colours picked, newest first, each once, and the time of each pick
/// the file holds.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PickHistory {
    colours: Vec<HexColour>,
    times: PickedTimes,
}

/// One change to the history, applied to the file as it reads at the save.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HistoryChange {
    /// Colours picked and when (seconds since 1970 UTC), oldest first, each
    /// put at the front in turn.
    Picked(Vec<(HexColour, i64)>),
    /// One colour taken out of the list, the pick of it made at `picked`
    /// (seconds since 1970 UTC): a later pick of it, stored since, stays.
    Removed { colour: HexColour, picked: i64 },
    Cleared,
}

/// Why a save wrote nothing. The file on disk is as it was.
#[derive(Debug)]
pub enum HistoryNotSaved {
    Locked(LockRefused),
    /// The file is there but could not be read, so its colours are kept.
    Unreadable(io::Error),
    Failed(String),
}

impl std::fmt::Display for HistoryNotSaved {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            HistoryNotSaved::Locked(refused) => write!(formatter, "history.ini was not saved: {refused}"),
            HistoryNotSaved::Unreadable(error) => {
                write!(formatter, "history.ini could not be read ({error}); it is kept as it is")
            }
            HistoryNotSaved::Failed(reason) => write!(formatter, "history.ini was not saved: {reason}"),
        }
    }
}

impl HistoryNotSaved {
    /// Whether another writer held the file: a save worth trying again.
    pub fn is_busy(&self) -> bool {
        matches!(self, HistoryNotSaved::Locked(refused) if refused.is_held())
    }
}

impl PickHistory {
    pub fn colours(&self) -> &[HexColour] {
        &self.colours
    }

    /// When `colour` was last picked, as the file holds it; `None` for a
    /// colour listed without a time.
    pub fn picked_at(&self, colour: HexColour) -> Option<i64> {
        self.times.get(colour)
    }

    /// Put `colour` first, picked at `at` and taken out of its older place,
    /// and keep at most `size` colours; a size of zero keeps none.
    pub fn pick(&mut self, colour: HexColour, size: u32, at: i64) {
        self.colours.retain(|kept| *kept != colour);
        self.colours.insert(0, colour);
        self.colours.truncate(size as usize);
        self.times.set(colour, at);
        self.times.retain_listed(&self.colours);
    }

    /// This history with `change` applied, at most `size` colours. A time
    /// for a colour no longer listed goes with it.
    pub fn changed(mut self, change: &HistoryChange, size: u32) -> PickHistory {
        match change {
            HistoryChange::Picked(picks) => picks.iter().for_each(|(colour, at)| self.pick(*colour, size, *at)),
            HistoryChange::Removed { colour, picked } => {
                if self.times.get(*colour).is_none_or(|at| at <= *picked) {
                    self.colours.retain(|kept| kept != colour);
                }
            }
            HistoryChange::Cleared => self.colours.clear(),
        }
        self.colours.truncate(size as usize);
        self.times.retain_listed(&self.colours);
        self
    }

    /// Whether `at` is newer than the time the file holds for `colour`, or
    /// the file holds none.
    pub(super) fn is_newer_than_file(&self, colour: HexColour, at: i64) -> bool {
        self.picked_at(colour).is_none_or(|held| held < clamped(at))
    }

    /// This history without the times of colours it does not list.
    fn listed_only(mut self) -> PickHistory {
        self.times.retain_listed(&self.colours);
        self
    }

    /// The history a file's bytes hold, at most `size` colours, with every
    /// time the file holds, listed or not, so a save can take the stale ones
    /// out; `None` when the bytes do not decode.
    fn from_bytes(bytes: &[u8], size: u32) -> Option<PickHistory> {
        let text = decode(bytes).ok()?;
        let document = parse(&text, &mut Vec::new());
        let mut history = PickHistory { colours: Vec::new(), times: PickedTimes::from_document(&document) };
        let listed = document
            .section(SECTION_HISTORY)
            .and_then(|section| section.entry(KEY_COLOURS))
            .map(|entry| entry.value.as_str())
            .unwrap_or_default();
        for colour in listed.split(',').filter_map(stored_colour) {
            if !history.colours.contains(&colour) {
                history.colours.push(colour);
            }
        }
        history.colours.truncate(size as usize);
        Some(history)
    }

    /// The operation that writes this list: `#RRGGBB`, comma-separated, or
    /// no key at all for an empty list.
    fn operation(&self) -> StoreOperation {
        let (section, key) = (SECTION_HISTORY.to_owned(), KEY_COLOURS.to_owned());
        if self.colours.is_empty() {
            return StoreOperation::RemoveKey { section, key };
        }
        let colours: Vec<String> = self.colours.iter().map(|colour| colour.canonical_text()).collect();
        StoreOperation::SetKey { section, key, value: colours.join(", ") }
    }
}

/// Read the history at `path`, at most `size` colours. A missing file holds
/// nothing; one that cannot be read or decoded holds nothing too, said once.
pub fn load_history(path: Option<&Path>, size: u32) -> PickHistory {
    let read = match path.map(read_settings_bytes) {
        Some(Ok(Some(bytes))) => PickHistory::from_bytes(&bytes, size),
        Some(Err(_)) => None,
        Some(Ok(None)) | None => return PickHistory::default(),
    };
    read.map(PickHistory::listed_only).unwrap_or_else(|| {
        eprintln!("hexway: Hexpick's history.ini could not be read; the colour history starts empty");
        PickHistory::default()
    })
}

/// Apply `change` to the `history.ini` at `path` and write it, keeping any
/// line of the person's own, at most `size` colours. The file is read again
/// under the writer lock, which is held until the rename; a file that does
/// not decode is started afresh, and one that cannot be read refuses the
/// save. Returns the history as written.
pub fn save_history(path: &Path, change: &HistoryChange, size: u32) -> Result<PickHistory, HistoryNotSaved> {
    let _lock = WriteLock::take(path).map_err(HistoryNotSaved::Locked)?;
    let current = read_settings_bytes(path).map_err(HistoryNotSaved::Unreadable)?;
    let stored = current
        .as_deref()
        .and_then(|bytes| PickHistory::from_bytes(bytes, size))
        .unwrap_or_default();
    let history = stored.clone().changed(change, size);
    let dropped = stored.times.dropped_by(&history.times);
    let mut operations = vec![history.operation()];
    operations.extend(history.times.operations(&dropped));
    let snapshot = match snapshot_with(current.clone(), &operations, HEADER) {
        Ok(snapshot) => snapshot,
        Err(refused) if operations.len() > 1 => {
            // A damaged `[picked]` section refuses its lines; the colours still save.
            let alone = snapshot_with(current, &operations[..1], HEADER).map_err(HistoryNotSaved::Failed)?;
            if !SAID_PICKED_REFUSED.swap(true, Ordering::Relaxed) {
                eprintln!("hexway: Hexpick's history.ini has a damaged [picked] section ({refused}); the colours are saved without their times");
            }
            alone
        }
        Err(refused) => return Err(HistoryNotSaved::Failed(refused)),
    };
    let paths = SettingsPaths {
        settings_file: path.to_path_buf(),
        backup_directory: None,
    };
    match save_without_save_points(&paths, &snapshot) {
        SaveOutcome::Saved { .. } => Ok(history),
        SaveOutcome::ChangedOnDisk { .. } => Err(HistoryNotSaved::Failed("history.ini changed while it was saved".to_owned())),
        SaveOutcome::Refused(refused) => Err(HistoryNotSaved::Failed(format!("{refused:?}"))),
        SaveOutcome::Failed(failed) => Err(HistoryNotSaved::Failed(format!("{failed:?}"))),
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{HEADER, HistoryChange, HistoryNotSaved, PickHistory, load_history, save_history};
    use crate::config::HexColour;
    use crate::config::scratch::ScratchDirectory;
    use crate::config::state_file::snapshot_with;
    use crate::config::write_lock::{LockRefused, WriteLock};
    use std::fs::OpenOptions;
    use std::os::windows::fs::OpenOptionsExt;
    use std::path::Path;

    fn colour(text: &str) -> HexColour {
        HexColour::parse(text).expect("a fixture colour")
    }

    /// The instant of the first fixture pick; the clock is never read here.
    const AT: i64 = 1_794_235_923;

    /// Picks of `texts`, oldest first, one second apart.
    fn picked(texts: &[&str]) -> HistoryChange {
        HistoryChange::Picked(texts.iter().zip(AT..).map(|(text, at)| (colour(text), at)).collect())
    }

    fn picked_at(texts: &[(&str, i64)]) -> HistoryChange {
        HistoryChange::Picked(texts.iter().map(|(text, at)| (colour(text), *at)).collect())
    }

    /// The lines under `[picked]`, in file order.
    fn picked_lines(path: &Path) -> Vec<String> {
        let written = std::fs::read_to_string(path).unwrap();
        let mut lines = written.lines().skip_while(|line| *line != "[picked]").skip(1);
        lines.by_ref().take_while(|line| !line.starts_with('[')).map(str::to_owned).collect()
    }

    fn texts(history: &PickHistory) -> Vec<String> {
        history.colours().iter().map(|colour| colour.canonical_text()).collect()
    }

    /// The file opened with no sharing, as another program holding it would.
    fn held(path: &Path) -> std::fs::File {
        OpenOptions::new().read(true).share_mode(0).open(path).expect("the file opens")
    }

    #[test]
    fn a_pick_goes_first_a_repeat_moves_to_the_front_and_the_oldest_falls_off() {
        let mut history = PickHistory::default();
        for picked in ["#111111", "#222222", "#333333"] {
            history.pick(colour(picked), 3, AT);
        }
        assert_eq!(texts(&history), ["#333333", "#222222", "#111111"]);
        history.pick(colour("#111111"), 3, AT + 9);
        assert_eq!(texts(&history), ["#111111", "#333333", "#222222"], "moved, never doubled");
        assert_eq!(history.picked_at(colour("#111111")), Some(AT + 9), "the latest time");
        history.pick(colour("#444444"), 3, AT + 10);
        assert_eq!(history.picked_at(colour("#222222")), None, "the colour that fell off took its time");
        assert_eq!(texts(&history), ["#444444", "#111111", "#333333"]);
        let removed = history.clone().changed(&HistoryChange::Removed { colour: colour("#111111"), picked: AT + 9 }, 3);
        assert_eq!(texts(&removed), ["#444444", "#333333"]);
        let picked_since = history.clone().changed(&HistoryChange::Removed { colour: colour("#111111"), picked: AT + 8 }, 3);
        assert_eq!(texts(&picked_since), texts(&history), "picked again after the pick removed: it stays");
        assert!(history.clone().changed(&HistoryChange::Cleared, 3).colours().is_empty());
        history.pick(colour("#555555"), 0, AT);
        assert!(history.colours().is_empty(), "a size of zero keeps nothing");
    }

    #[test]
    fn a_saved_history_reads_back_as_hash_upper_case_hex_newest_first() {
        let scratch = ScratchDirectory::new("hexpick_history_round_trip");
        let path = scratch.path.join("Hexpick").join("history.ini");
        let saved = save_history(&path, &picked(&["#15120e", "#F28C28", "3cc4d8", "#3CC4D8"]), 50).expect("saved");
        let written = std::fs::read_to_string(&path).unwrap();
        assert!(written.starts_with("; Hexpick keeps here the colours you picked"));
        assert!(written.contains("[history]\r\ncolours = #3CC4D8, #F28C28, #15120E\r\n"), "{written:?}");
        assert_eq!(load_history(Some(&path), 50), saved);
        let times = ["15120E = 2026-11-09T14:52:03Z", "3CC4D8 = 2026-11-09T14:52:06Z", "F28C28 = 2026-11-09T14:52:04Z"];
        assert_eq!(picked_lines(&path), times, "keyed without the hash; a repeat keeps its latest time");
        assert_eq!(saved.picked_at(colour("#3CC4D8")), Some(AT + 3));
        assert_eq!(texts(&load_history(Some(&path), 2)), ["#3CC4D8", "#F28C28"], "capped on read");
        assert_eq!(load_history(Some(&path), 2).picked_at(colour("#15120E")), None, "and the time of what fell off");
        let again = save_history(&path, &picked(&["#F28C28"]), 50).expect("saved");
        assert_eq!(texts(&again), ["#F28C28", "#3CC4D8", "#15120E"], "applied to the file as stored");
        assert_eq!(again.picked_at(colour("#F28C28")), Some(AT + 1), "a time already later stays");
        save_history(&path, &HistoryChange::Cleared, 50).expect("saved");
        assert!(!std::fs::read_to_string(&path).unwrap().contains("colours ="));
        assert!(picked_lines(&path).is_empty(), "a clear takes the times with the colours");
        assert!(load_history(Some(&path), 50).colours().is_empty());
    }

    #[test]
    fn a_colour_without_a_time_stays_listed_and_gets_one_only_when_picked_again() {
        let scratch = ScratchDirectory::new("hexpick_history_backfill");
        let path = scratch.write("history.ini", b"[history]\r\ncolours = #111111, #222222\r\n");
        let loaded = load_history(Some(&path), 50);
        assert_eq!(texts(&loaded), ["#111111", "#222222"]);
        assert_eq!((loaded.picked_at(colour("#111111")), loaded.picked_at(colour("#222222"))), (None, None));
        let saved = save_history(&path, &picked(&["#333333"]), 50).expect("saved");
        assert_eq!(texts(&saved), ["#333333", "#111111", "#222222"]);
        assert_eq!(picked_lines(&path), ["333333 = 2026-11-09T14:52:03Z"], "no migration: the old ones stay untimed");
        let again = save_history(&path, &picked_at(&[("#111111", AT + 60)]), 50).expect("saved");
        assert_eq!(again.picked_at(colour("#111111")), Some(AT + 60));
        assert_eq!(again.picked_at(colour("#222222")), None);
    }

    #[test]
    fn a_removal_with_no_pick_time_takes_an_untimed_colour_and_never_one_that_has_a_stored_time() {
        let scratch = ScratchDirectory::new("hexpick_history_untimed_removal");
        let path = scratch.write("history.ini", b"[history]\r\ncolours = #111111, #222222\r\n\r\n[picked]\r\n222222 = 2026-11-09T14:52:03Z\r\n");
        let loaded = load_history(Some(&path), 50);
        assert_eq!((loaded.picked_at(colour("#111111")), loaded.picked_at(colour("#222222")).is_some()), (None, true));
        let untimed = HistoryChange::Removed { colour: colour("#111111"), picked: 0 };
        assert_eq!(texts(&loaded.clone().changed(&untimed, 50)), ["#222222"], "the untimed colour goes");
        let timed = HistoryChange::Removed { colour: colour("#222222"), picked: 0 };
        assert_eq!(texts(&loaded.clone().changed(&timed, 50)), ["#111111", "#222222"], "a colour with a stored time stays");
        let saved = save_history(&path, &untimed, 50).expect("saved");
        assert_eq!(texts(&saved), ["#222222"]);
        assert_eq!(texts(&save_history(&path, &timed, 50).expect("saved")), ["#222222"], "on disk too");
    }

    #[test]
    fn an_older_build_neither_reads_nor_loses_the_section() {
        let scratch = ScratchDirectory::new("hexpick_history_downgrade");
        let path = scratch.path.join("history.ini");
        save_history(&path, &picked(&["#111111", "#222222"]), 50).expect("saved");
        let current = std::fs::read(&path).unwrap();
        let before = picked_lines(&path);
        assert_eq!(before.len(), 2);

        // An older build reads the colours alone, and writes them alone.
        let older = PickHistory { colours: vec![colour("#999999"), colour("#111111")], ..PickHistory::default() };
        let snapshot = snapshot_with(Some(current), &[older.operation()], HEADER).expect("applied");
        std::fs::write(&path, &snapshot.bytes).unwrap();
        assert_eq!(texts(&load_history(Some(&path), 50)), ["#999999", "#111111"]);
        assert_eq!(picked_lines(&path), before, "the section survives an older build's save");

        // This build takes the stale time of the colour the older build dropped.
        let saved = save_history(&path, &picked_at(&[("#999999", AT + 5)]), 50).expect("saved");
        assert_eq!(saved.picked_at(colour("#111111")), Some(AT));
        assert_eq!(picked_lines(&path).len(), 2, "999999 and 111111; 222222 is no longer listed");
        assert!(!picked_lines(&path).iter().any(|line| line.starts_with("222222")));
    }

    #[test]
    fn a_time_for_a_colour_no_longer_listed_drops_at_the_save_and_other_lines_stay() {
        let scratch = ScratchDirectory::new("hexpick_history_dropped");
        let path = scratch.write(
            "history.ini",
            b"[history]\r\ncolours = #111111, #222222, #333333\r\n[picked]\r\n111111 = 2026-11-09T14:52:03Z\r\n\
              222222 = 2026-11-09T14:52:04Z\r\n333333 = 2026-11-09T14:52:05Z\r\nAAAAAA = 2026-11-09T14:52:06Z\r\n\
              note = mine\r\n[mine]\r\nkeep = me\r\n",
        );
        let loaded = load_history(Some(&path), 50);
        assert_eq!(loaded.picked_at(colour("#AAAAAA")), None, "not listed: not in the view");
        save_history(&path, &HistoryChange::Removed { colour: colour("#222222"), picked: AT + 1 }, 50).expect("saved");
        let lines = picked_lines(&path);
        assert!(!lines.iter().any(|line| line.starts_with("222222") || line.starts_with("AAAAAA")), "{lines:?}");
        assert!(lines.contains(&"note = mine".to_owned()), "a line that is no colour is left alone");
        assert_eq!(lines.len(), 3);
        save_history(&path, &picked(&["#444444"]), 2).expect("saved");
        let lines = picked_lines(&path);
        assert!(lines.iter().any(|line| line.starts_with("444444")) && lines.iter().any(|line| line.starts_with("111111")));
        assert!(!lines.iter().any(|line| line.starts_with("333333")), "past the size: gone with its colour: {lines:?}");
        assert!(std::fs::read_to_string(&path).unwrap().contains("[mine]\r\nkeep = me\r\n"));
    }

    #[test]
    fn a_time_another_program_wrote_later_is_never_taken_back() {
        let scratch = ScratchDirectory::new("hexpick_history_ahead");
        let path = scratch.write(
            "history.ini",
            b"[history]\r\ncolours = #111111, #222222\r\n[picked]\r\n222222 = 2026-11-09T15:00:00Z\r\n",
        );
        let saved = save_history(&path, &picked_at(&[("#222222", AT)]), 50).expect("saved");
        assert_eq!(texts(&saved), ["#222222", "#111111"], "still moved to the front");
        assert_eq!(picked_lines(&path), ["222222 = 2026-11-09T15:00:00Z"]);
    }

    #[test]
    fn a_damaged_picked_section_never_stops_a_pick_from_saving() {
        use crate::config::settings::StoreOperation;
        // Which lines of the section refuse an edit of it.
        let set = || StoreOperation::SetKey { section: "picked".into(), key: "111111".into(), value: "2026-11-09T14:52:03Z".into() };
        for (line, refused) in [("junk", true), ("note = mine", false), ("; remark", false), ("", false), ("222222 = soon", false)] {
            let current = format!("[history]\r\ncolours = #111111\r\n[picked]\r\n{line}\r\n").into_bytes();
            assert_eq!(snapshot_with(Some(current), &[set()], HEADER).is_err(), refused, "{line:?}");
        }

        let scratch = ScratchDirectory::new("hexpick_history_damaged");
        let text = b"[history]\r\ncolours = #111111\r\n[picked]\r\njunk\r\n";
        let path = scratch.write("history.ini", text);
        let saved = save_history(&path, &picked(&["#222222"]), 50).expect("the colours still save");
        assert_eq!(texts(&saved), ["#222222", "#111111"]);
        assert_eq!(texts(&load_history(Some(&path), 50)), ["#222222", "#111111"]);
        let written = std::fs::read_to_string(&path).unwrap();
        assert!(written.ends_with("[picked]\r\njunk\r\n"), "the section is as it was: {written:?}");
        assert!(!written.contains("222222 ="));
        save_history(&path, &picked(&["#333333"]), 50).expect("and the next one too");
    }

    #[test]
    fn the_same_colour_picked_twice_keeps_the_latest_time() {
        let scratch = ScratchDirectory::new("hexpick_history_twice");
        let path = scratch.path.join("history.ini");
        let saved = save_history(&path, &picked_at(&[("#ABCDEF", AT), ("#123456", AT + 1), ("#ABCDEF", AT + 30)]), 50).expect("saved");
        assert_eq!(saved.picked_at(colour("#ABCDEF")), Some(AT + 30));
        assert_eq!(texts(&saved), ["#ABCDEF", "#123456"]);
        let later = save_history(&path, &picked_at(&[("#123456", AT + 90)]), 50).expect("saved");
        assert_eq!(later.picked_at(colour("#123456")), Some(AT + 90));
        assert_eq!(load_history(Some(&path), 50), later);
    }

    #[test]
    fn a_clock_outside_the_calendar_is_clamped_and_the_save_still_lands() {
        let scratch = ScratchDirectory::new("hexpick_history_clock");
        let path = scratch.path.join("history.ini");
        let saved = save_history(&path, &picked_at(&[("#111111", i64::MIN), ("#222222", i64::MAX), ("#333333", 1 << 40)]), 50)
            .expect("an impossible clock never fails a save");
        assert_eq!(texts(&saved), ["#333333", "#222222", "#111111"]);
        let lines = picked_lines(&path);
        assert!(lines.contains(&"111111 = 1900-01-01T00:00:00Z".to_owned()), "{lines:?}");
        assert!(lines.contains(&"222222 = 2200-12-31T23:59:59Z".to_owned()), "{lines:?}");
        assert!(lines.contains(&"333333 = 2200-12-31T23:59:59Z".to_owned()), "{lines:?}");
        assert_eq!(load_history(Some(&path), 50), saved, "what was written reads back as it was kept");
    }

    #[test]
    fn unreadable_entries_drop_and_undecodable_content_is_replaced() {
        let scratch = ScratchDirectory::new("hexpick_history_unreadable");
        let path = scratch.write(
            "history.ini",
            b"[history]\ncolours = #3CC4D8, F28C28, #3cc4d8, red, #15120E,, #15120E0\n",
        );
        assert_eq!(texts(&load_history(Some(&path), 50)), ["#3CC4D8", "#15120E"]);
        let utf32 = scratch.write("broken.ini", &[0xFF, 0xFE, 0x00, 0x00, 0x5B, 0x00, 0x00, 0x00]);
        assert!(load_history(Some(&utf32), 50).colours().is_empty());
        save_history(&utf32, &picked(&["#ABCDEF"]), 50).expect("undecodable content is replaced");
        assert_eq!(texts(&load_history(Some(&utf32), 50)), ["#ABCDEF"]);
        assert!(load_history(Some(&scratch.path.join("absent.ini")), 50).colours().is_empty());
        assert!(load_history(None, 50).colours().is_empty());
    }

    #[test]
    fn a_file_unreadable_at_load_keeps_its_colours_at_the_next_save() {
        let scratch = ScratchDirectory::new("hexpick_history_held_at_load");
        let path = scratch.write("history.ini", b"[history]\r\ncolours = #111111, #222222\r\n");
        let holder = held(&path);
        assert!(load_history(Some(&path), 50).colours().is_empty(), "read as empty while held");
        drop(holder);
        let saved = save_history(&path, &picked(&["#333333"]), 50).expect("saved");
        assert_eq!(texts(&saved), ["#333333", "#111111", "#222222"]);
        assert_eq!(load_history(Some(&path), 50), saved);
    }

    #[test]
    fn a_file_unreadable_at_the_save_or_a_held_lock_refuses_it_and_leaves_the_file_alone() {
        let scratch = ScratchDirectory::new("hexpick_history_held_at_save");
        let old = b"[history]\r\ncolours = #000000\r\n";
        let path = scratch.write("history.ini", old);
        let holder = held(&path);
        let refused = save_history(&path, &picked(&["#FFFFFF"]), 50);
        assert!(matches!(refused, Err(HistoryNotSaved::Unreadable(_))), "{refused:?}");
        let said = refused.unwrap_err().to_string();
        assert!(said.starts_with("history.ini could not be read (") && said.ends_with("it is kept as it is"), "{said}");
        drop(holder);
        assert_eq!(std::fs::read(&path).unwrap(), old);

        let lock = WriteLock::take(&path).expect("taken");
        let locked = save_history(&path, &picked(&["#FFFFFF"]), 50);
        assert!(matches!(locked, Err(HistoryNotSaved::Locked(LockRefused::Held))), "{locked:?}");
        let refusal = locked.unwrap_err();
        assert!(refusal.is_busy(), "a held lock is worth waiting for");
        assert!(!HistoryNotSaved::Failed("no room".to_owned()).is_busy());
        let said = refusal.to_string();
        assert_eq!(said, "history.ini was not saved: another writer holds the file");
        let failed = HistoryNotSaved::Failed("no room".to_owned()).to_string();
        assert_eq!(failed, "history.ini was not saved: no room");
        assert_eq!(std::fs::read(&path).unwrap(), old);
        drop(lock);
        let saved = save_history(&path, &picked(&["#FFFFFF"]), 50).expect("saved once the lock is free");
        assert_eq!(texts(&saved), ["#FFFFFF", "#000000"]);
    }
}
