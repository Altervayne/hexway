//! `%LOCALAPPDATA%\Hexway\state.ini`: the one-time notices the person has
//! dismissed, each `name = shown` under `[notices]`. It is state, not intent:
//! it never roams, keeps no save point, and is written only when the person
//! dismisses a notice, never when a screen is plugged in. A file that cannot
//! be read counts as empty and is replaced by the next write; losing it costs
//! a notice shown once more.

// -- Std Imports --
use std::path::{Path, PathBuf};

// -- Crate Imports --
use super::decode::{DecodedLine, TextEncoding, decode};
use super::ini::parse;
use super::settings::{
    LineEditor, SaveOutcome, SaveSnapshot, SettingsPaths, StoreOperation, read_settings_bytes,
    save_without_save_points,
};

const STATE_FILE_NAME: &str = "state.ini";
const SECTION_NOTICES: &str = "notices";
const SHOWN: &str = "shown";
const HEADER: &str = "; Hexway keeps here the notices you have dismissed. Deleting it shows them again.";

/// The notice a screen gets the first time Hexway gives it a bar of its own.
pub const NOTICE_NEW_SCREEN: &str = "new_screen";

/// `%LOCALAPPDATA%\Hexway\state.ini`.
pub fn default_state_path() -> Option<PathBuf> {
    Some(super::hexway_folder("LOCALAPPDATA")?.join(STATE_FILE_NAME))
}

/// The notices dismissed, by name, in lower case.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct StateFile {
    dismissed: Vec<String>,
}

impl StateFile {
    /// Whether `notice` was dismissed.
    pub fn dismissed(&self, notice: &str) -> bool {
        self.dismissed
            .iter()
            .any(|name| name.eq_ignore_ascii_case(notice))
    }

    /// Remember `notice` as dismissed for this run.
    pub fn dismiss(&mut self, notice: &str) {
        if !self.dismissed(notice) {
            self.dismissed.push(notice.to_ascii_lowercase());
        }
    }

    fn from_bytes(bytes: &[u8]) -> StateFile {
        let Ok(text) = decode(bytes) else {
            return StateFile::default();
        };
        let document = parse(&text, &mut Vec::new());
        let dismissed = document
            .section(SECTION_NOTICES)
            .map(|section| {
                section
                    .entries()
                    .iter()
                    .filter(|entry| entry.value.eq_ignore_ascii_case(SHOWN))
                    .map(|entry| entry.key.to_ascii_lowercase())
                    .collect()
            })
            .unwrap_or_default();
        StateFile { dismissed }
    }
}

/// Read `state.ini`. A missing or unreadable file holds nothing.
pub fn load_state(path: Option<&Path>) -> StateFile {
    match path.map(read_settings_bytes) {
        Some(Ok(Some(bytes))) => StateFile::from_bytes(&bytes),
        _ => StateFile::default(),
    }
}

/// Write `notice` as dismissed into the `state.ini` at `path`, keeping every
/// other line; a file that cannot be read is started afresh.
pub fn save_dismissed(path: &Path, notice: &str) -> Result<(), String> {
    let paths = SettingsPaths {
        settings_file: path.to_path_buf(),
        backup_directory: None,
    };
    for _ in 0..2 {
        let current = read_settings_bytes(path).map_err(|error| error.to_string())?;
        let snapshot = dismissed_snapshot(current, notice)?;
        match save_without_save_points(&paths, &snapshot) {
            SaveOutcome::Saved { .. } => return Ok(()),
            SaveOutcome::ChangedOnDisk { .. } => continue,
            SaveOutcome::Refused(refused) => return Err(format!("{refused:?}")),
            SaveOutcome::Failed(failed) => return Err(format!("{failed:?}")),
        }
    }
    Err("state.ini kept changing while Hexway saved it".to_owned())
}

/// The file `current` becomes with `notice` dismissed.
fn dismissed_snapshot(current: Option<Vec<u8>>, notice: &str) -> Result<SaveSnapshot, String> {
    let readable = current
        .as_ref()
        .and_then(|bytes| decode(bytes).ok())
        .filter(|text| text.lines.iter().all(|line| line.is_valid()));
    let (encoding, lines) = match readable {
        Some(text) => (text.encoding, text.lines),
        None => (
            TextEncoding::Utf8,
            vec![DecodedLine::from_text(HEADER.to_owned())],
        ),
    };
    let mut editor = LineEditor::new(encoding, lines);
    editor
        .apply(&StoreOperation::SetKey {
            section: SECTION_NOTICES.to_owned(),
            key: notice.to_ascii_lowercase(),
            value: SHOWN.to_owned(),
        })
        .map_err(|refused| refused.to_string())?;
    let lines: Vec<String> = editor.into_lines().into_iter().map(|line| line.text).collect();
    let mut bytes = Vec::new();
    for line in &lines {
        bytes.extend_from_slice(line.as_bytes());
        bytes.extend_from_slice(b"\r\n");
    }
    Ok(SaveSnapshot {
        revision: 0,
        bytes,
        lines,
        baseline: current,
        pins: Vec::new(),
    })
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{NOTICE_NEW_SCREEN, StateFile, load_state, save_dismissed};
    use crate::config::scratch::ScratchDirectory;

    #[test]
    fn a_dismissal_is_written_and_read_back_keeping_other_lines() {
        let folder = ScratchDirectory::new("state_file");
        let path = folder.path.join("state.ini");
        assert_eq!(load_state(Some(&path)), StateFile::default());
        folder.write("state.ini", b"; mine\r\n[notices]\r\npop_out.aa = shown\r\n");
        save_dismissed(&path, NOTICE_NEW_SCREEN).expect("saved");
        let state = load_state(Some(&path));
        assert!(state.dismissed("new_screen") && state.dismissed("POP_OUT.AA"));
        let text = std::fs::read_to_string(&path).expect("read");
        assert!(text.starts_with("; mine\r\n"), "{text}");
    }

    #[test]
    fn only_a_notice_marked_shown_counts_as_dismissed() {
        let state = StateFile::from_bytes(b"[notices]\nnew_screen = no\npop_out.aa = Shown\n");
        assert!(!state.dismissed(NOTICE_NEW_SCREEN));
        assert!(state.dismissed("pop_out.aa"));
    }

    #[test]
    fn an_unreadable_file_holds_nothing_and_is_started_afresh() {
        let folder = ScratchDirectory::new("state_file_unreadable");
        let path = folder.write("state.ini", &[0xFF, 0xFE, 0x00]);
        assert!(!load_state(Some(&path)).dismissed(NOTICE_NEW_SCREEN));
        save_dismissed(&path, NOTICE_NEW_SCREEN).expect("saved");
        assert!(load_state(Some(&path)).dismissed(NOTICE_NEW_SCREEN));
    }
}
