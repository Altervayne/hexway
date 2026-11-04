//! The pick history, `%LOCALAPPDATA%\Hexpick\history.ini`: one list of
//! colours under `[history]`, newest first, each `#RRGGBB`. A colour picked
//! again moves to the front, and past the size the settings give, the oldest
//! falls off. It is state, not intent: it never roams and keeps no save
//! point. A save is a change applied to the file as it reads under the
//! writer lock, so what another process or an earlier failed read missed is
//! never lost. An entry that does not read is dropped; a file that does not
//! decode counts as empty and is replaced by the next save, while a file that
//! cannot be read at all is never saved over.

// -- Std Imports --
use std::io;
use std::path::Path;

// -- Crate Imports --
use super::favourites::stored_colour;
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
const HEADER: &str = "; Hexpick keeps here the colours you picked, newest first. Deleting it clears the list.";

/// The colours picked, newest first, each once.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PickHistory {
    colours: Vec<HexColour>,
}

/// One change to the history, applied to the file as it reads at the save.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HistoryChange {
    /// Colours picked, oldest first, each put at the front in turn.
    Picked(Vec<HexColour>),
    #[cfg_attr(not(test), expect(dead_code, reason = "the colour history window removes a colour"))]
    Removed(HexColour),
    #[cfg_attr(not(test), expect(dead_code, reason = "the colour history window clears the list"))]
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
        matches!(self, HistoryNotSaved::Locked(LockRefused::Held))
    }
}

impl PickHistory {
    #[cfg_attr(not(test), expect(dead_code, reason = "the colour history window lists the colours"))]
    pub fn colours(&self) -> &[HexColour] {
        &self.colours
    }

    /// Put `colour` first, taking it out of its older place, and keep at
    /// most `size` colours; a size of zero keeps none.
    pub fn pick(&mut self, colour: HexColour, size: u32) {
        self.colours.retain(|kept| *kept != colour);
        self.colours.insert(0, colour);
        self.colours.truncate(size as usize);
    }

    /// This history with `change` applied, at most `size` colours.
    pub fn changed(mut self, change: &HistoryChange, size: u32) -> PickHistory {
        match change {
            HistoryChange::Picked(colours) => colours.iter().for_each(|colour| self.pick(*colour, size)),
            HistoryChange::Removed(colour) => self.colours.retain(|kept| kept != colour),
            HistoryChange::Cleared => self.colours.clear(),
        }
        self.colours.truncate(size as usize);
        self
    }

    /// The history a file's bytes hold, at most `size` colours; `None` when
    /// the bytes do not decode.
    fn from_bytes(bytes: &[u8], size: u32) -> Option<PickHistory> {
        let text = decode(bytes).ok()?;
        let document = parse(&text, &mut Vec::new());
        let mut history = PickHistory::default();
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
#[cfg_attr(not(test), expect(dead_code, reason = "the colour history window reads the list"))]
pub fn load_history(path: Option<&Path>, size: u32) -> PickHistory {
    let read = match path.map(read_settings_bytes) {
        Some(Ok(Some(bytes))) => PickHistory::from_bytes(&bytes, size),
        Some(Err(_)) => None,
        Some(Ok(None)) | None => return PickHistory::default(),
    };
    read.unwrap_or_else(|| {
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
    let history = stored.changed(change, size);
    let snapshot = snapshot_with(current, &[history.operation()], HEADER).map_err(HistoryNotSaved::Failed)?;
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
    use super::{HistoryChange, HistoryNotSaved, PickHistory, load_history, save_history};
    use crate::config::HexColour;
    use crate::config::scratch::ScratchDirectory;
    use crate::config::write_lock::{LockRefused, WriteLock};
    use std::fs::OpenOptions;
    use std::os::windows::fs::OpenOptionsExt;
    use std::path::Path;

    fn colour(text: &str) -> HexColour {
        HexColour::parse(text).expect("a fixture colour")
    }

    fn picked(texts: &[&str]) -> HistoryChange {
        HistoryChange::Picked(texts.iter().map(|text| colour(text)).collect())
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
            history.pick(colour(picked), 3);
        }
        assert_eq!(texts(&history), ["#333333", "#222222", "#111111"]);
        history.pick(colour("#111111"), 3);
        assert_eq!(texts(&history), ["#111111", "#333333", "#222222"], "moved, never doubled");
        history.pick(colour("#444444"), 3);
        assert_eq!(texts(&history), ["#444444", "#111111", "#333333"]);
        let removed = history.clone().changed(&HistoryChange::Removed(colour("#111111")), 3);
        assert_eq!(texts(&removed), ["#444444", "#333333"]);
        assert!(history.clone().changed(&HistoryChange::Cleared, 3).colours().is_empty());
        history.pick(colour("#555555"), 0);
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
        assert_eq!(texts(&load_history(Some(&path), 2)), ["#3CC4D8", "#F28C28"], "capped on read");
        let again = save_history(&path, &picked(&["#F28C28"]), 50).expect("saved");
        assert_eq!(texts(&again), ["#F28C28", "#3CC4D8", "#15120E"], "applied to the file as stored");
        save_history(&path, &HistoryChange::Cleared, 50).expect("saved");
        assert!(!std::fs::read_to_string(&path).unwrap().contains("colours ="));
        assert!(load_history(Some(&path), 50).colours().is_empty());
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
