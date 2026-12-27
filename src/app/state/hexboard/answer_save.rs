//! The person's answer about recording on its way to Hexboard's file. It holds
//! at once; where the file does not take it, a no would come back as the yes
//! still written there. So that is said wherever the person is, tried again as
//! Hexway quits, and a no still not written then leaves the next start paused.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::super::AppState;
use super::super::hexpick_files::{HexpickSide, SettingsFile, SideSaved};
use super::panel_open::UNSAID_SHOWN;
use super::paste_glue::LINE_SHOWN;
use super::privacy_acts::save_state;
use crate::config::{HexboardKey, HexboardStateChange, Pause};
use crate::locale::TextKey;
use crate::ui::copy::{
    BOARD_NEVER_FAILED, BOARD_NEVER_LOST_HEADER, BOARD_NEVER_UNSAVED, BOARD_OFF_LOST_HEADER, BOARD_OFF_UNSAVED, BOARD_ON_LOST_HEADER,
    BOARD_ON_UNSAVED, Phrase,
};
use crate::ui::settings_copy::HEXBOARD_LOST_HEADER;

/// An answer the file is not known to hold.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct OwedAnswer {
    yes: bool,
    /// Win+V becomes Hexboard's once the file holds the answer.
    pub(super) takes_win_v: bool,
    /// The person was told that it is not saved.
    said: bool,
}

impl OwedAnswer {
    pub(super) fn new(yes: bool) -> OwedAnswer {
        OwedAnswer { yes, takes_win_v: false, said: false }
    }
}

/// How `file` stands to the last answer; `given_up` is the newest save its
/// writer just gave up.
pub(super) fn answer_saved(file: &HexpickSide, given_up: Option<u64>) -> SideSaved {
    let parts = [HexboardKey::Capture, HexboardKey::Answered].map(|key| file.saved(key.operation("true").subject(), given_up));
    [SideSaved::Unsaved, SideSaved::OnItsWay].into_iter().find(|part| parts.contains(part)).unwrap_or(SideSaved::Saved)
}

/// What the panel, then Hexboard's page, say of a change its file does not
/// hold, by whether the file has `lost_header`.
pub(super) fn unsaved_words(lost_header: bool) -> [TextKey; 2] {
    if lost_header { [BOARD_NEVER_LOST_HEADER, HEXBOARD_LOST_HEADER] } else { [BOARD_NEVER_UNSAVED; 2] }
}

/// What the status line says of the answer `yes` its file does not hold.
pub(super) fn unsaved_answer_words(yes: bool, lost_header: bool) -> TextKey {
    match (yes, lost_header) {
        (true, false) => BOARD_ON_UNSAVED,
        (false, false) => BOARD_OFF_UNSAVED,
        (true, true) => BOARD_ON_LOST_HEADER,
        (false, true) => BOARD_OFF_LOST_HEADER,
    }
}

/// What the next start is to find in Hexboard's state, once the writer of
/// `file` ended: paused, where the file does not hold the no in `owed`.
pub(super) fn left_for_next_start(owed: Option<OwedAnswer>, file: &mut HexpickSide) -> Option<HexboardStateChange> {
    owed.filter(|owed| !owed.yes)?;
    file.take_last_saves();
    (answer_saved(file, None) != SideSaved::Saved).then_some(HexboardStateChange::Pause(Pause::On))
}

impl AppState {
    /// An answer was just given: it is on its way, or said not to be.
    pub(super) fn settle_new_answer(&mut self) {
        let Some(owed) = self.hexboard.answer_owed else {
            return;
        };
        if self.settings_app.hexboard.board_settings().says_yes() != owed.yes {
            // The file's text refused the change, so what it says holds.
            self.hexboard.answer_owed = None;
            return self.say_or_keep(BOARD_NEVER_FAILED);
        }
        // The same answer again, after a save that failed, is no change.
        if answer_saved(&self.settings_app.hexboard, None) == SideSaved::Unsaved {
            self.save_owed(SettingsFile::Hexboard);
        }
        self.settle_answer(None);
    }

    /// Hexboard's file was written, or its writer gave up the saves up to
    /// `given_up`: an answer it does not hold is said, once.
    pub(in crate::app::state) fn settle_answer(&mut self, given_up: Option<u64>) {
        let Some(owed) = self.hexboard.answer_owed else {
            return;
        };
        match answer_saved(&self.settings_app.hexboard, given_up) {
            SideSaved::Saved => {
                self.hexboard.answer_owed = None;
                if owed.takes_win_v {
                    self.hand_over_win_v();
                }
            }
            SideSaved::OnItsWay => {}
            SideSaved::Unsaved if owed.said => {}
            SideSaved::Unsaved => {
                self.hexboard.answer_owed = Some(OwedAnswer { said: true, ..owed });
                self.say_answer_unsaved(owed.yes);
            }
        }
    }

    /// Say it in the panel or on Hexboard's page, else on the status line: the
    /// panel may not open again before Hexway closes.
    fn say_answer_unsaved(&mut self, yes: bool) {
        let lost_header = self.settings_app.hexboard.lost_header();
        let [in_panel, on_page] = unsaved_words(lost_header);
        if self.board_open() {
            self.say_on_board(self.catalog().text(in_panel).to_owned(), UNSAID_SHOWN);
            self.refresh_board(true);
        } else if !self.say_on_page(on_page) {
            let line = Phrase::new(unsaved_answer_words(yes, lost_header));
            self.runs.runner.note_failed_line(line, None, LINE_SHOWN, Instant::now());
            self.after_runner_input(Vec::new());
        }
    }

    /// A quit began: an answer the file does not hold yet is tried again.
    pub(super) fn save_owed_answer(&mut self) {
        if self.hexboard.answer_owed.is_some() {
            self.save_owed(SettingsFile::Hexboard);
        }
    }

    /// The last saves are done: a no that is not among them pauses the next
    /// start, which would read the old yes.
    pub(in crate::app::state) fn pause_unsaved_off(&mut self) {
        if let Some(change) = left_for_next_start(self.hexboard.answer_owed.take(), &mut self.settings_app.hexboard) {
            eprintln!("hexway: Hexboard's file still says to record; the next start is paused");
            save_state(change);
        }
    }
}
