//! Hexsnap's state, `%LOCALAPPDATA%\Hexsnap\state.ini`: under `[state]`, the
//! capture kind and mode last used and whether the loupe was on; the editor's
//! own section is `editor_state`, saved the same way. It is state, not
//! intent: it never roams and keeps no save point. A change is applied to the
//! file as it reads under the writer lock and every key is written, so what
//! another process or an earlier failed read missed is never lost. A value
//! that does not read is its default; a file that does not decode counts as
//! empty and is replaced by the next save, while a file that cannot be read
//! at all is never saved over.

// -- Std Imports --
use std::io;
use std::path::Path;

// -- Crate Imports --
use super::editor_state::{EditorChange, EditorState};
use super::tokens::{CAPTURE_KINDS, CAPTURE_MODES, CaptureKind, CaptureMode, parse_token};
use crate::config::decode::decode;
use crate::config::ini::parse;
use crate::config::settings::{
    SaveOutcome, SettingsPaths, StoreOperation, read_settings_bytes, save_without_save_points,
};
use crate::config::state_file::snapshot_with;
use crate::config::values::parse_bool;
use crate::config::write_lock::{LockRefused, WriteLock};

const SECTION_STATE: &str = "state";
const KEY_KIND: &str = "kind";
const KEY_MODE: &str = "mode";
const KEY_LOUPE: &str = "loupe";
const HEADER: &str = "; Hexsnap keeps here the capture kind, mode and loupe you used last, and the editor's last tool, ink and thickness. Deleting it resets them.";

/// What Hexsnap remembers between captures.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SnapState {
    /// Whether the next capture opens as a photo or a video.
    pub kind: CaptureKind,
    /// The mode the next capture opens in.
    pub mode: CaptureMode,
    pub loupe: bool,
}

impl Default for SnapState {
    fn default() -> SnapState {
        SnapState { kind: CaptureKind::Photo, mode: CaptureMode::Region, loupe: false }
    }
}

/// One change to the state, applied to the file as it reads at the save.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StateChange {
    Kind(CaptureKind),
    Mode(CaptureMode),
    Loupe(bool),
}

/// Why a save wrote nothing. The file on disk is as it was.
#[derive(Debug)]
pub enum StateNotSaved {
    Locked(LockRefused),
    /// The file is there but could not be read, so its content is kept.
    Unreadable(io::Error),
    Failed(String),
}

impl std::fmt::Display for StateNotSaved {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            StateNotSaved::Locked(refused) => write!(formatter, "state.ini was not saved: {refused}"),
            StateNotSaved::Unreadable(error) => {
                write!(formatter, "state.ini could not be read ({error}); it is kept as it is")
            }
            StateNotSaved::Failed(reason) => write!(formatter, "state.ini was not saved: {reason}"),
        }
    }
}

impl SnapState {
    /// This state with `change` applied.
    pub fn changed(mut self, change: StateChange) -> SnapState {
        match change {
            StateChange::Kind(kind) => self.kind = kind,
            StateChange::Mode(mode) => self.mode = mode,
            StateChange::Loupe(loupe) => self.loupe = loupe,
        }
        self
    }

    /// The state a file's bytes hold; `None` when the bytes do not decode.
    fn from_bytes(bytes: &[u8]) -> Option<SnapState> {
        let text = decode(bytes).ok()?;
        let document = parse(&text, &mut Vec::new());
        let value = |key: &str| {
            document
                .section(SECTION_STATE)
                .and_then(|section| section.entry(key))
                .map(|entry| entry.value.as_str())
                .unwrap_or_default()
        };
        let mut state = SnapState::default();
        if let Ok(kind) = parse_token(&CAPTURE_KINDS, "")(value(KEY_KIND)) {
            state.kind = kind;
        }
        if let Ok(mode) = parse_token(&CAPTURE_MODES, "")(value(KEY_MODE)) {
            state.mode = mode;
        }
        if let Ok(loupe) = parse_bool(value(KEY_LOUPE)) {
            state.loupe = loupe;
        }
        Some(state)
    }

    /// The operations that write every key.
    fn operations(self) -> [StoreOperation; 3] {
        let set = |key: &str, value: &str| StoreOperation::SetKey {
            section: SECTION_STATE.to_owned(),
            key: key.to_owned(),
            value: value.to_owned(),
        };
        [set(KEY_KIND, self.kind.token()), set(KEY_MODE, self.mode.token()), set(KEY_LOUPE, if self.loupe { "true" } else { "false" })]
    }
}

/// Read the state at `path`. A missing file holds nothing; one that cannot
/// be read or decoded holds nothing too, said once.
pub fn load_state(path: Option<&Path>) -> SnapState {
    let read = match path.map(read_settings_bytes) {
        Some(Ok(Some(bytes))) => SnapState::from_bytes(&bytes),
        Some(Err(_)) => None,
        Some(Ok(None)) | None => return SnapState::default(),
    };
    read.unwrap_or_else(|| {
        eprintln!("hexway: Hexsnap's state.ini could not be read; the last mode and loupe start as new");
        SnapState::default()
    })
}

/// Apply `change` to the `state.ini` at `path` and write it, keeping any
/// line of the person's own. The file is read again under the writer lock,
/// which is held until the rename; a file that does not decode is started
/// afresh, and one that cannot be read refuses the save. Returns the state as
/// written.
pub fn save_state(path: &Path, change: StateChange) -> Result<SnapState, StateNotSaved> {
    save_as_read(path, HEADER, |current| {
        let state = current.and_then(SnapState::from_bytes).unwrap_or_default().changed(change);
        (state, state.operations().into())
    })
}

/// Apply `change` to the editor's `[editor]` section of the `state.ini` at
/// `path` the same way: read again under the writer lock, every key written,
/// the capture state and the person's own lines kept. Returns the editor's
/// state as written.
pub fn save_editor_state(path: &Path, change: EditorChange) -> Result<EditorState, StateNotSaved> {
    save_as_read(path, HEADER, |current| {
        let state = current.and_then(EditorState::from_bytes).unwrap_or_default().changed(change);
        (state, state.operations())
    })
}

/// Write what `apply` makes of the file as it reads under the writer lock,
/// a new file headed by `header`.
pub(in crate::config) fn save_as_read<State>(
    path: &Path,
    header: &str,
    apply: impl FnOnce(Option<&[u8]>) -> (State, Vec<StoreOperation>),
) -> Result<State, StateNotSaved> {
    let _lock = WriteLock::take(path).map_err(StateNotSaved::Locked)?;
    let current = read_settings_bytes(path).map_err(StateNotSaved::Unreadable)?;
    let (state, operations) = apply(current.as_deref());
    let snapshot = snapshot_with(current, &operations, header).map_err(StateNotSaved::Failed)?;
    let paths = SettingsPaths {
        settings_file: path.to_path_buf(),
        backup_directory: None,
    };
    match save_without_save_points(&paths, &snapshot) {
        SaveOutcome::Saved { .. } => Ok(state),
        SaveOutcome::ChangedOnDisk { .. } => Err(StateNotSaved::Failed("state.ini changed while it was saved".to_owned())),
        SaveOutcome::Refused(refused) => Err(StateNotSaved::Failed(format!("{refused:?}"))),
        SaveOutcome::Failed(failed) => Err(StateNotSaved::Failed(format!("{failed:?}"))),
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{SnapState, StateChange, StateNotSaved, load_state, save_state};
    use crate::config::hexsnap::tokens::{CaptureKind, CaptureMode};
    use crate::config::scratch::ScratchDirectory;
    use crate::config::write_lock::{LockRefused, WriteLock};
    use std::fs::OpenOptions;
    use std::os::windows::fs::OpenOptionsExt;
    use std::path::Path;

    /// The file opened with no sharing, as another program holding it would.
    fn held(path: &Path) -> std::fs::File {
        OpenOptions::new().read(true).share_mode(0).open(path).expect("the file opens")
    }

    #[test]
    fn a_new_state_is_region_with_the_loupe_off_and_a_change_replaces_one_field() {
        let state = SnapState::default();
        assert_eq!((state.kind, state.mode, state.loupe), (CaptureKind::Photo, CaptureMode::Region, false));
        assert_eq!(state.changed(StateChange::Kind(CaptureKind::Video)).kind, CaptureKind::Video);
        let text = state.changed(StateChange::Mode(CaptureMode::Text));
        assert_eq!(text, SnapState { mode: CaptureMode::Text, loupe: false, ..SnapState::default() });
        assert_eq!(text.changed(StateChange::Loupe(true)), SnapState { mode: CaptureMode::Text, loupe: true, ..SnapState::default() });
    }

    #[test]
    fn a_saved_state_reads_back_and_keeps_the_person_s_own_lines() {
        let scratch = ScratchDirectory::new("hexsnap_state_round_trip");
        let path = scratch.path.join("Hexsnap").join("state.ini");
        let saved = save_state(&path, StateChange::Mode(CaptureMode::AllScreens)).expect("saved");
        let written = std::fs::read_to_string(&path).unwrap();
        assert!(written.starts_with("; Hexsnap keeps here the capture kind"));
        assert!(written.contains("[state]\r\nkind = photo\r\nmode = all_screens\r\nloupe = false\r\n"), "{written:?}");
        assert_eq!(load_state(Some(&path)), saved);
        let video = save_state(&path, StateChange::Kind(CaptureKind::Video)).expect("saved");
        assert_eq!(video, SnapState { kind: CaptureKind::Video, mode: CaptureMode::AllScreens, loupe: false });
        assert!(std::fs::read_to_string(&path).unwrap().contains("kind = video\r\n"));
        assert_eq!(load_state(Some(&path)), video);
        assert_eq!(save_state(&path, StateChange::Kind(CaptureKind::Photo)).expect("saved").kind, CaptureKind::Photo);
        let again = save_state(&path, StateChange::Loupe(true)).expect("saved");
        assert_eq!(again, SnapState { mode: CaptureMode::AllScreens, loupe: true, ..SnapState::default() }, "applied to the file as stored");
        assert_eq!(load_state(Some(&path)), again);

        let mine = scratch.write("mine.ini", b"; mine\r\n[state]\r\nmode = window\r\nnote = x\r\n");
        let kept = save_state(&mine, StateChange::Loupe(true)).expect("saved");
        assert_eq!(kept, SnapState { mode: CaptureMode::Window, loupe: true, ..SnapState::default() });
        let text = std::fs::read_to_string(&mine).unwrap();
        assert!(text.starts_with("; mine\r\n") && text.contains("note = x\r\n"), "{text:?}");
    }

    #[test]
    fn values_that_do_not_read_are_their_defaults_and_unreadable_content_reads_empty() {
        let scratch = ScratchDirectory::new("hexsnap_state_unreadable");
        let odd = scratch.write("odd.ini", b"[state]\nmode = freehand\nloupe = maybe\n");
        assert_eq!(load_state(Some(&odd)), SnapState::default());
        let odd_kind = scratch.write("odd_kind.ini", b"[state]\nkind = audio\n");
        assert_eq!(load_state(Some(&odd_kind)), SnapState::default());
        let mixed = scratch.write("mixed.ini", b"[state]\nKIND = Video\nMODE = TEXT\nloupe = on\n");
        let expected = SnapState { kind: CaptureKind::Video, mode: CaptureMode::Text, loupe: true };
        assert_eq!(load_state(Some(&mixed)), expected);
        let utf32 = scratch.write("broken.ini", &[0xFF, 0xFE, 0x00, 0x00, 0x5B, 0x00, 0x00, 0x00]);
        assert_eq!(load_state(Some(&utf32)), SnapState::default());
        save_state(&utf32, StateChange::Mode(CaptureMode::Screen)).expect("undecodable content is replaced");
        assert_eq!(load_state(Some(&utf32)).mode, CaptureMode::Screen);
        assert_eq!(load_state(Some(&scratch.path.join("absent.ini"))), SnapState::default());
        assert_eq!(load_state(None), SnapState::default());
    }

    #[test]
    fn a_file_unreadable_at_load_keeps_its_content_at_the_next_save() {
        let scratch = ScratchDirectory::new("hexsnap_state_held_at_load");
        let path = scratch.write("state.ini", b"[state]\r\nmode = window\r\nloupe = true\r\n");
        let holder = held(&path);
        assert_eq!(load_state(Some(&path)), SnapState::default(), "read as empty while held");
        drop(holder);
        let saved = save_state(&path, StateChange::Mode(CaptureMode::Text)).expect("saved");
        assert_eq!(saved, SnapState { mode: CaptureMode::Text, loupe: true, ..SnapState::default() });
        assert_eq!(load_state(Some(&path)), saved);
    }

    #[test]
    fn a_file_unreadable_at_the_save_or_a_held_lock_refuses_it_and_leaves_the_file_alone() {
        let scratch = ScratchDirectory::new("hexsnap_state_held_at_save");
        let old = b"[state]\r\nmode = window\r\nloupe = false\r\n";
        let path = scratch.write("state.ini", old);
        let holder = held(&path);
        let refused = save_state(&path, StateChange::Loupe(true));
        assert!(matches!(refused, Err(StateNotSaved::Unreadable(_))), "{refused:?}");
        let said = refused.unwrap_err().to_string();
        assert!(said.starts_with("state.ini could not be read (") && said.ends_with("it is kept as it is"), "{said}");
        drop(holder);
        assert_eq!(std::fs::read(&path).unwrap(), old);

        let lock = WriteLock::take(&path).expect("taken");
        let locked = save_state(&path, StateChange::Loupe(true));
        assert!(matches!(locked, Err(StateNotSaved::Locked(LockRefused::Held))), "{locked:?}");
        assert_eq!(locked.unwrap_err().to_string(), "state.ini was not saved: another writer holds the file");
        assert_eq!(StateNotSaved::Failed("no room".to_owned()).to_string(), "state.ini was not saved: no room");
        assert_eq!(std::fs::read(&path).unwrap(), old);
        drop(lock);
        let saved = save_state(&path, StateChange::Loupe(true)).expect("saved once the lock is free");
        assert_eq!(saved, SnapState { mode: CaptureMode::Window, loupe: true, ..SnapState::default() });
    }
}
