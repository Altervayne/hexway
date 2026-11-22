//! Hexsnap's rows as the application backs them: what the Screen tools page
//! is told of Hexsnap's file and of Windows' Print Screen option, a folder
//! picked for captures or recordings written to Hexsnap's file, and the
//! countdown, pointer and click rings chosen on the pre-record bar
//! remembered there. The snapping mode
//! a magnet button or S flips on either tool's bar is remembered in that
//! tool's own file. Every change is a step of that file's own history.

// -- Std Imports --
use std::path::{Path, PathBuf};

// -- Crate Imports --
use crate::app::state::AppState;
use crate::app::state::screen_tool::recordings_folder_name;
use crate::app::state::setup::PathUse;
use crate::config::{
    HexpickKey, HexsnapKey, HexsnapSettings, StoreOperation, configured_folder, configured_record_folder, countdown_operation,
    folder_operation, picked_folder, record_folder_operation,
};
use crate::platform::{PrintScreenOwner, shown_recordings_folder, shown_screenshots_folder};
use crate::ui::copy::Phrase;
use crate::ui::settings_copy as copy;
use crate::ui::{ClipboardSpace, PathKind, SnapFacts};

/// `path` as text for the settings to show.
fn shown(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

/// The folder a row names: the one chosen, as written, else `default`.
fn folder_text(chosen: Option<&str>, default: Option<PathBuf>) -> String {
    chosen.map(str::to_owned).or_else(|| default.as_deref().map(shown)).unwrap_or_default()
}

/// The operation that makes `path` the folder of captures, or of recordings.
fn folder_change(recordings: bool, path: Option<&str>) -> StoreOperation {
    if recordings { record_folder_operation(path) } else { folder_operation(path) }
}

impl AppState {
    /// What the Screen tools page needs of Hexsnap: its settings, whether
    /// Windows holds Print Screen, where captures and recordings go now, and
    /// whether a recording can take the microphone, as last read.
    pub(in crate::app::state) fn snap_facts(&self) -> SnapFacts {
        let settings: HexsnapSettings = self.settings_app.hexsnap_settings();
        let recordings = recordings_folder_name(self.catalog());
        SnapFacts {
            save_folder: folder_text(settings.save_folder.as_deref(), shown_screenshots_folder()),
            record_folder: folder_text(settings.record.folder.as_deref(), shown_recordings_folder(recordings)),
            save_folder_refused: configured_folder(&settings).is_err(),
            record_folder_refused: configured_record_folder(&settings).is_err(),
            windows_holds_print_screen: self.hives.print_screen.owner() == PrintScreenOwner::Windows,
            clipboard_space: self.clipboard_space().map(|(bytes, images)| ClipboardSpace { bytes, images }),
            history_link_hidden: self.role.is_module(),
            sound: self.sound_offer(),
            countdown_field: false,
            settings,
        }
    }

    /// The Change button of a folder row: the Open dialog, over Settings.
    pub(in crate::app::state) fn pick_snap_folder(&mut self, recordings: bool) {
        self.pick_path_for(PathUse::SnapFolder { recordings }, PathKind::Folder);
    }

    /// The dialog picked `folder`: it becomes the folder of captures, or of
    /// recordings, unless it is one the products keep their own files in.
    pub(in crate::app::state) fn commit_snap_folder(&mut self, recordings: bool, folder: PathBuf) {
        let picked = match picked_folder(&folder) {
            Ok(picked) => picked,
            Err(refusal) => {
                eprintln!("hexway: the folder picked for Hexsnap is not used: {refusal}");
                self.announce_in_settings(Phrase::new(copy::SNAP_FOLDER_NOT_USED), None);
                return;
            }
        };
        let words = if recordings { copy::STEP_RECORD_FOLDER } else { copy::STEP_SAVE_FOLDER };
        let label = Phrase::new(words).with("folder", shown(&picked));
        let operation = folder_change(recordings, Some(&shown(&picked)));
        self.commit_hexpick_change(label, vec![operation], None);
    }

    /// The pre-record bar's countdown was changed: it becomes the countdown
    /// Hexsnap's settings hold, so the next recording starts from it.
    pub(in crate::app::state) fn remember_countdown(&mut self, seconds: u32) {
        let Some(operation) = countdown_change(self.settings_app.hexsnap_settings().record.countdown, seconds) else {
            return;
        };
        let label = Phrase::new(copy::STEP_COUNTDOWN_REMEMBERED).with("seconds", seconds.to_string());
        self.commit_hexpick_change(label, vec![operation], None);
    }

    /// Hexspan's magnet button or S turned snapping `on` or off: it becomes
    /// the mode Hexspan's settings hold, which its row shows and the next
    /// session opens with.
    pub(in crate::app::state) fn remember_span_snapping(&mut self, on: bool) {
        let stored = self.settings_app.hexpick_settings().ruler.snap;
        self.remember_snapping(snapping_change(stored, on, HexpickKey::Snap.operation(switch_text(on))), on);
    }

    /// Hexsnap's magnet button or S turned snapping `on` or off: it becomes
    /// the mode Hexsnap's settings hold, as `remember_span_snapping` does.
    pub(in crate::app::state) fn remember_snap_snapping(&mut self, on: bool) {
        let stored = self.settings_app.hexsnap_settings().capture.snap;
        self.remember_snapping(snapping_change(stored, on, HexsnapKey::Snap.operation(switch_text(on))), on);
    }

    /// The pre-record bar's Pointer or Clicks toggle, `key`, turned `on` or
    /// off: it becomes the value Hexsnap's settings hold, which its row shows
    /// and the next recording starts from. The step reads as the row's does.
    pub(in crate::app::state) fn remember_record_switch(&mut self, key: HexsnapKey, on: bool) {
        let record = self.settings_app.hexsnap_settings().record;
        let (stored, setting) = match key {
            HexsnapKey::Pointer => (record.pointer, copy::SNAP_POINTER.step),
            HexsnapKey::Clicks => (record.clicks, copy::SNAP_CLICKS.step),
            other => {
                eprintln!("hexway: {other:?} is not a switch of the pre-record bar; nothing is remembered");
                return;
            }
        };
        let (Some(operation), Some(setting)) = (snapping_change(stored, on, key.operation(switch_text(on))), setting) else {
            return;
        };
        let step = if on { copy::STEP_ON } else { copy::STEP_OFF };
        self.commit_hexpick_change(Phrase::new(step).with_copy("setting", setting), vec![operation], None);
    }

    /// Commit `change`, when there is one, as the step "Snap to edges on" or "off".
    fn remember_snapping(&mut self, change: Option<StoreOperation>, on: bool) {
        let Some(operation) = change else {
            return;
        };
        let step = if on { copy::STEP_ON } else { copy::STEP_OFF };
        let label = Phrase::new(step).with_copy("setting", copy::SNAP_TO_EDGES_STEP);
        self.commit_hexpick_change(label, vec![operation], None);
    }
}

/// How a switch is written in the file.
fn switch_text(on: bool) -> &'static str {
    if on { "true" } else { "false" }
}

/// `operation`, when the mode stored is not `on` already: a flip that changes
/// nothing writes nothing.
fn snapping_change(stored: bool, on: bool, operation: StoreOperation) -> Option<StoreOperation> {
    (stored != on).then_some(operation)
}

/// The operation that makes `seconds` the stored countdown, when it is not
/// the stored `stored` already: a choice that changes nothing writes nothing.
fn countdown_change(stored: u32, seconds: u32) -> Option<StoreOperation> {
    (stored != seconds).then(|| countdown_operation(seconds))
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{countdown_change, folder_text, snapping_change, switch_text};
    use crate::config::{HexpickKey, HexsnapKey, countdown_operation};
    use crate::locale::Catalog;
    use crate::ui::copy::Phrase;
    use crate::ui::settings_copy as copy;
    use std::path::PathBuf;

    #[test]
    fn a_flip_writes_its_tool_s_key_only_when_it_changes_the_mode_stored() {
        let hexsnap = |on: bool| HexsnapKey::Snap.operation(switch_text(on));
        let hexspan = |on: bool| HexpickKey::Snap.operation(switch_text(on));
        assert_eq!(snapping_change(true, true, hexsnap(true)), None, "the same mode writes nothing");
        assert_eq!(snapping_change(true, false, hexsnap(false)), Some(HexsnapKey::Snap.operation("false")));
        assert_eq!(snapping_change(false, true, hexspan(true)), Some(HexpickKey::Snap.operation("true")));
        assert_ne!(HexsnapKey::Snap.operation("false"), HexpickKey::Snap.operation("false"), "each tool has its own file");
    }

    #[test]
    fn the_step_a_flip_leaves_for_undo_reads_snap_to_edges_on_or_off() {
        let step = |on: bool| {
            let words = if on { copy::STEP_ON } else { copy::STEP_OFF };
            Phrase::new(words).with_copy("setting", copy::SNAP_TO_EDGES_STEP).render(Catalog::english())
        };
        assert_eq!((step(true).as_str(), step(false).as_str()), ("Snap to edges on", "Snap to edges off"));
    }

    #[test]
    fn a_record_switch_flipped_on_the_bar_writes_its_key_and_steps_as_its_row() {
        assert_eq!(snapping_change(false, true, HexsnapKey::Clicks.operation(switch_text(true))), Some(HexsnapKey::Clicks.operation("true")));
        assert_eq!(snapping_change(true, true, HexsnapKey::Pointer.operation(switch_text(true))), None, "the same value writes nothing");
        let step = |setting| Phrase::new(copy::STEP_OFF).with_copy("setting", setting).render(Catalog::english());
        assert_eq!(step(copy::SNAP_CLICKS.step.expect("a step")), "Show clicks off");
        assert_eq!(step(copy::SNAP_POINTER.step.expect("a step")), "Include the pointer off");
    }

    #[test]
    fn the_countdown_is_written_only_when_it_changes_and_never_past_30() {
        assert_eq!(countdown_change(3, 3), None, "the same value writes nothing");
        assert_eq!(countdown_change(3, 5), Some(countdown_operation(5)));
        assert_eq!(countdown_change(12, 0), Some(countdown_operation(0)), "Off is a value");
        assert_eq!(countdown_change(3, 99), Some(countdown_operation(30)), "clamped into range");
    }

    #[test]
    fn a_folder_is_shown_as_written_else_as_the_default() {
        assert_eq!(folder_text(Some(r"%USERPROFILE%\Shots"), Some(PathBuf::from(r"C:\Pictures"))), r"%USERPROFILE%\Shots");
        assert_eq!(folder_text(None, Some(PathBuf::from(r"C:\Pictures"))), r"C:\Pictures");
        assert_eq!(folder_text(None, None), "");
    }
}
