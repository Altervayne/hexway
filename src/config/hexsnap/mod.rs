//! Hexsnap's own files, apart from Hexway's and Hexpick's: its `settings.ini`
//! (the capture shortcut, what Snip opens, whether captures are saved, and
//! where, and the recording options) and its `state.ini` (the kind, mode and
//! loupe used last, and the editor's own section). The settings file is one
//! of the side files (`hexpick::side_file`): read, edited and saved by the
//! same store, the same save sequence and the same writer lock across
//! processes as Hexpick's and Hexspan's, under Hexsnap's header, in Hexsnap's
//! folders. This module holds its key table, its tokens, the folders its keys
//! name and the state file. Hexway's own key table never writes this file, and this one
//! never writes Hexway's or Hexpick's.

// Submodules.
mod capture_after;
mod editor_state;
mod keys;
mod paths;
mod record_keys;
mod save_folder;
mod state;
mod tokens;

// -- Crate Imports --
pub use capture_after::CaptureAfter;
pub use editor_state::{
    EditorChange, EditorDone, EditorInk, EditorState, EditorThickness, EditorTool, FamilyThickness, HighlighterInk,
    load_editor_state,
};
pub use keys::{
    HexsnapKey, HexsnapSettings, countdown_operation, folder_operation, record_folder_operation,
};
pub(in crate::config) use keys::{is_hexsnap_key, read_settings as read_snap_settings};
pub use paths::hexsnap_state_path;
pub use save_folder::{configured_folder, configured_record_folder, past_record_folder, picked_folder};
pub use state::{SnapState, StateChange, load_state, save_editor_state, save_state};
pub(in crate::config) use state::{StateNotSaved, save_as_read};
pub(in crate::config) use tokens::{parse_token, token_of};
pub use tokens::{CaptureKind, CaptureMode, SnipOpens};

/// Say, once, each folder of `settings` that is refused: the save folder,
/// and the recordings folder.
pub(in crate::config) fn report_unusable_folders(settings: &HexsnapSettings, reported: &str) {
    if let Err(refusal) = configured_folder(settings) {
        eprintln!("hexway: the folder in {reported} is not used: {refusal}");
    }
    if let Err(refusal) = configured_record_folder(settings) {
        eprintln!("hexway: the recordings folder in {reported} is not used: {refusal}");
    }
}
