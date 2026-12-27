//! `%LOCALAPPDATA%\Hexway\state.ini`: the one-time notices the person has
//! dismissed, each `name = shown` under `[notices]`, when Quiet mode and Focus
//! end, under `[quiet]`, whether Hexway was kept as the taskbar on this PC,
//! under `[shell]`, and the tab each tab panel last showed, under
//! `[open_tabs]`, and when the modules' history was last opened, under
//! `[history]`, and which modules were added at the last start and how their
//! list in Settings was left, under `[modules]`, and which install's answer on
//! looking for updates was taken, under `[updates]`. It is state, not intent: it
//! never roams, keeps no save point, and is written only on the person's act
//! (dismissing a notice, turning Quiet mode or Focus on or off, keeping the
//! takeover or turning it off, switching a tab, opening the history, opening or
//! closing the modules' list) or the first start after a module was added or
//! removed or Setup ran, never when a screen is plugged in or a time passes. Each writer
//! touches only its own section. A file that cannot be read counts as empty and
//! is replaced by the next write; losing it costs a notice shown once more,
//! turns Quiet mode and Focus off, and brings the Windows taskbar back.

// Submodules.
mod history_seen;
mod modules_fold;
mod modules_seen;
mod open_tabs;
mod quiet_record;
mod shell_choice;
mod updates_answered;

pub use history_seen::{HistorySeen, save_history_seen};
pub use modules_fold::save_modules_fold;
pub use modules_seen::save_modules_seen;
pub use open_tabs::{OpenTabs, save_open_tabs};
pub use quiet_record::{FOCUS_LENGTHS, QuietRecord, QuietUntil, save_quiet};
pub(in crate::config) use quiet_record::{format_instant, parse_instant};
pub use shell_choice::{
    ShellChoice, ShellWinKeys, WinKeyOwner, installation_of, save_shell_kept, save_shell_keys_off,
    save_shell_off, save_shell_win_keys,
};
pub use updates_answered::save_updates_answered;

// -- Std Imports --
use std::path::{Path, PathBuf};

// -- Crate Imports --
use super::decode::{DecodedLine, TextEncoding, decode};
use super::install_record::ModuleSet;
use super::ini::parse;
use super::settings::{
    LineEditor, SaveOutcome, SaveSnapshot, SettingsPaths, StoreOperation, read_settings_bytes,
    save_without_save_points,
};

const STATE_FILE_NAME: &str = "state.ini";
const SECTION_NOTICES: &str = "notices";
const SHOWN: &str = "shown";
const HEADER: &str = "; Hexway keeps here the notices you have dismissed, when Quiet mode and Focus end, and \
                      whether it replaces the Windows taskbar on this PC. Deleting it shows the notices again, \
                      turns both off and brings the Windows taskbar back.";

/// The notice a screen gets the first time Hexway gives it a bar of its own.
pub const NOTICE_NEW_SCREEN: &str = "new_screen";

/// `%LOCALAPPDATA%\Hexway\state.ini`.
pub fn default_state_path() -> Option<PathBuf> {
    Some(super::hexway_folder("LOCALAPPDATA")?.join(STATE_FILE_NAME))
}

/// The notices dismissed, by name, in lower case, and Quiet mode's and
/// Focus's ends.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct StateFile {
    dismissed: Vec<String>,
    pub quiet: QuietRecord,
    pub shell: ShellChoice,
    pub open_tabs: OpenTabs,
    pub history_seen: HistorySeen,
    /// The modules added at the last start; none before the first one that
    /// kept them.
    pub modules_seen: Option<ModuleSet>,
    /// The modules' list in the Settings rail was left closed.
    pub modules_list_closed: bool,
    /// The install whose answer on updates is done with, by when it was made.
    pub updates_answered: Option<i64>,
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
        let quiet = QuietRecord::from_document(&document);
        let shell = ShellChoice::from_document(&document);
        let open_tabs = OpenTabs::from_document(&document);
        let history_seen = HistorySeen::from_document(&document);
        let modules_seen = modules_seen::from_document(&document);
        let modules_list_closed = modules_fold::from_document(&document);
        StateFile {
            dismissed,
            quiet,
            shell,
            open_tabs,
            history_seen,
            modules_seen,
            modules_list_closed,
            updates_answered: updates_answered::from_document(&document),
        }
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
    let operation = StoreOperation::SetKey {
        section: SECTION_NOTICES.to_owned(),
        key: notice.to_ascii_lowercase(),
        value: SHOWN.to_owned(),
    };
    save_state_operations(path, &[operation])
}

/// Apply `operations` to the `state.ini` at `path`, keeping every other
/// line; a file that cannot be read is started afresh. A file another
/// writer changed meanwhile is read again once.
fn save_state_operations(path: &Path, operations: &[StoreOperation]) -> Result<(), String> {
    save_state_planned(path, |_| operations.to_vec())
}

/// As `save_state_operations`, with the operations `plan` makes of the file
/// as it reads at the moment it is written.
fn save_state_planned(path: &Path, plan: impl Fn(&StateFile) -> Vec<StoreOperation>) -> Result<(), String> {
    let paths = SettingsPaths {
        settings_file: path.to_path_buf(),
        backup_directory: None,
    };
    for _ in 0..2 {
        let current = read_settings_bytes(path).map_err(|error| error.to_string())?;
        let state = current.as_deref().map(StateFile::from_bytes).unwrap_or_default();
        let snapshot = snapshot_with(current, &plan(&state), HEADER)?;
        match save_without_save_points(&paths, &snapshot) {
            SaveOutcome::Saved { .. } => return Ok(()),
            SaveOutcome::ChangedOnDisk { .. } => continue,
            SaveOutcome::Refused(refused) => return Err(format!("{refused:?}")),
            SaveOutcome::Failed(failed) => return Err(format!("{failed:?}")),
        }
    }
    Err("state.ini kept changing while Hexway saved it".to_owned())
}

/// The file `current` becomes with `operations` applied; a file that does
/// not read starts afresh under `header`.
pub(in crate::config) fn snapshot_with(
    current: Option<Vec<u8>>,
    operations: &[StoreOperation],
    header: &str,
) -> Result<SaveSnapshot, String> {
    let readable = current
        .as_ref()
        .and_then(|bytes| decode(bytes).ok())
        .filter(|text| text.lines.iter().all(|line| line.is_valid()));
    let (encoding, lines) = match readable {
        Some(text) => (text.encoding, text.lines),
        None => (
            TextEncoding::Utf8,
            vec![DecodedLine::from_text(header.to_owned())],
        ),
    };
    let mut editor = LineEditor::new(encoding, lines);
    for operation in operations {
        editor.apply(operation).map_err(|refused| refused.to_string())?;
    }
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
