//! Win+V for Hexboard, taken by the Windows key's hook: only while the person
//! turned it on in Hexboard's file, Hexboard is added and there is a folder to
//! keep its history in. The hook adds its own conditions, Hexway holding the
//! taskbar's place and the Windows key shortcuts. In every other case the
//! chord is Windows'. The welcome offers it too, and its yes turns it on in the
//! one save with the answer: the chord changes hands once the file holds both.
//! It opens the panel, which asks first until the person
//! has answered; nothing here records.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::super::AppState;
use super::paste_glue::LINE_SHOWN;
use super::watch_host::HexboardSide;
use crate::config::{HexboardKey, HexboardSettings, StoreOperation, WinKeyOwner, hexboard_store_path};
use crate::platform::windows_history_is_on;
use crate::ui::{WinVOffer, win_v_needs};
use crate::ui::copy::Phrase;
use crate::ui::settings_copy::WIN_V_WINDOWS_HISTORY;

impl HexboardSide {
    /// Whether Win+V is Hexboard's under `settings`, with `folder` when there
    /// is one to keep the history in.
    pub(super) fn wants_win_v(&self, settings: &HexboardSettings, folder: bool) -> bool {
        self.is_added() && settings.win_v && folder && !self.answer_owed.is_some_and(|owed| owed.takes_win_v)
    }

    /// What the welcome's yes writes for `ticked`, where the file has
    /// `chosen`; nothing where that is so already.
    pub(super) fn choose_win_v(&mut self, ticked: bool, chosen: Option<bool>) -> Option<StoreOperation> {
        if chosen == Some(ticked) {
            return None;
        }
        if let Some(owed) = self.answer_owed.as_mut() {
            owed.takes_win_v = ticked;
        }
        Some(HexboardKey::WinV.operation(if ticked { "true" } else { "false" }))
    }

    /// Take `wanted` as what the hook was last told. Returns whether it is news.
    fn win_v_changed(&mut self, wanted: bool) -> bool {
        std::mem::replace(&mut self.win_v, wanted) != wanted
    }
}

/// Whether `operation` turns Win+V on for Hexboard.
fn turns_win_v_on(operation: &StoreOperation) -> bool {
    *operation == HexboardKey::WinV.operation("true")
}

impl AppState {
    /// Whether Win+V is to open Hexboard, wherever the hook runs.
    pub(in crate::app::state) fn board_wants_win_v(&self) -> bool {
        self.hexboard.wants_win_v(&self.settings_app.hexboard.board_settings(), hexboard_store_path().is_some())
    }

    /// Tell the hook when Win+V became Hexboard's or went back to Windows.
    pub(super) fn follow_win_v(&mut self) {
        let wanted = self.board_wants_win_v();
        if self.hexboard.win_v_changed(wanted) {
            self.sync_win_key_hook();
        }
    }

    /// What the welcome offers of Win+V: nothing in a copy, whose answer is
    /// written nowhere.
    pub(super) fn win_v_offer(&self) -> Option<WinVOffer> {
        let shortcuts = self.effective_win_keys().shortcuts == WinKeyOwner::Hexway;
        let waits = win_v_needs(self.takeover.phase.holds(), shortcuts);
        self.hexboard.answers_in_file().then(|| WinVOffer { chosen: self.settings_app.hexboard.win_v_chosen(), waits })
    }

    /// The change the welcome's choice `win_v` adds to its yes.
    pub(super) fn with_win_v(&mut self, win_v: Option<bool>) -> Option<StoreOperation> {
        self.hexboard.choose_win_v(win_v?, self.settings_app.hexboard.win_v_chosen())
    }

    /// The file holds the welcome's yes with Win+V: the chord changes hands,
    /// and a history Windows keeps of its own is said to go on.
    pub(super) fn hand_over_win_v(&mut self) {
        self.follow_win_v();
        self.refresh_settings_window();
        if self.hexboard.win_v && windows_history_is_on() {
            self.runs.runner.note_line(Phrase::new(WIN_V_WINDOWS_HISTORY), None, LINE_SHOWN, Instant::now());
            self.after_runner_input(Vec::new());
        }
    }

    /// As `operation` turns Win+V on, say that a history Windows keeps of its
    /// own goes on.
    pub(in crate::app::state) fn note_win_v_operation(&mut self, operation: &StoreOperation) {
        if turns_win_v_on(operation) && windows_history_is_on() {
            self.announce_in_settings(Phrase::new(WIN_V_WINDOWS_HISTORY), None);
        }
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{HexboardSide, turns_win_v_on};
    use crate::app::module_presence::{InstalledModules, RecordHealth};
    use crate::app::standalone::AppRole;
    use crate::config::{HexboardKey, HexboardSettings, ModuleSet};

    fn side(set: ModuleSet, health: RecordHealth) -> HexboardSide {
        HexboardSide::starting(AppRole::Hexway, InstalledModules { set, health })
    }

    fn settings(win_v: bool) -> HexboardSettings {
        HexboardSettings { win_v, ..HexboardSettings::default() }
    }

    #[test]
    fn win_v_is_hexboard_s_only_when_it_is_added_turned_on_and_has_a_folder() {
        for added in [false, true] {
            let side = side(if added { ModuleSet::ALL } else { ModuleSet::NONE }, RecordHealth::Read);
            for win_v in [false, true] {
                for folder in [false, true] {
                    let wants = side.wants_win_v(&settings(win_v), folder);
                    assert_eq!(wants, added && win_v && folder, "{added} {win_v} {folder}");
                }
            }
        }
        assert!(!HexboardSettings::default().win_v, "off until turned on");
    }

    #[test]
    fn before_an_answer_win_v_opens_the_ask_and_records_nothing() {
        for health in [RecordHealth::Read, RecordHealth::NoInstall] {
            let side = side(ModuleSet::ALL, health);
            let asked = settings(true);
            assert!(side.wants_win_v(&asked, true) && side.shows_ask(&asked), "{health:?}");
            assert!(!side.records(&asked), "{health:?}");
        }
    }

    #[test]
    fn the_hook_is_told_once_for_each_change() {
        let mut side = side(ModuleSet::ALL, RecordHealth::Read);
        let told = [false, true, true, false, false].map(|wanted| side.win_v_changed(wanted));
        assert_eq!(told, [false, true, false, true, false]);
    }

    #[test]
    fn only_turning_it_on_brings_the_line_about_windows_own_history() {
        assert!(turns_win_v_on(&HexboardKey::WinV.operation("true")));
        assert!(!turns_win_v_on(&HexboardKey::WinV.operation("false")));
        assert!(!turns_win_v_on(&HexboardKey::Capture.operation("true")));
    }

    /// The source of `name`'s body in `source`.
    fn body<'a>(source: &'a str, name: &str) -> &'a str {
        let start = source.find(&format!("fn {name}(")).unwrap_or_else(|| panic!("{name} is defined"));
        &source[start..start + source[start..].find("\n    }\n").expect("closed")]
    }

    /// Nothing else tests the way from Hexboard's file and the install's
    /// record to the hook, nor from the hook to the panel.
    #[test]
    fn each_step_between_the_file_the_hook_and_the_panel_is_made() {
        let keys = include_str!("../win_key.rs");
        for (source, name, call) in [
            (include_str!("mod.rs"), "sync_hexboard", "self.follow_win_v();"),
            (include_str!("record_retry.rs"), "retry_install_record", "self.sync_hexboard();"),
            (include_str!("../hexpick_files/walk.rs"), "walk_side_history", "self.follow_hexpick_change();"),
            (keys, "sync_win_key_hook", "clipboard: shortcuts && self.board_wants_win_v(),"),
            (keys, "on_win_chords", "WinChord::ClipboardHistory => self.toggle_board(),"),
            (include_str!("panel_open.rs"), "toggle_board", "self.open_board();"),
        ] {
            assert!(body(source, name).contains(call), "{name}: {call}");
        }
        assert!(!body(include_str!("panel_open.rs"), "toggle_board").contains("keeping"), "it answers nothing");
        let hand_edit = body(include_str!("../hexpick_files/outcomes.rs"), "take_disk_change");
        let reloaded = hand_edit.split_once("HexpickDisk::Reloaded(").expect("a hand edit").1.split_once("HexpickDisk::").expect("the next").0;
        assert!(reloaded.contains("self.sync_hexboard();"), "a hand edit read again rules the hook, a pause read or not");
    }
}
