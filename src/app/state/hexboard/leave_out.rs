//! An app the person never wants copies of again. It is left out at once; that
//! it is, and the removal of what it gave, wait until Hexboard's file holds
//! it. Where the file cannot be written, that is said and nothing is removed:
//! the app is left out until Hexway ends.

// -- Crate Imports --
use super::super::AppState;
use super::super::hexpick_files::{SettingsFile, SideSaved};
use super::answer_save::unsaved_words;
use super::moment;
use super::person_acts::PersonAct;
use crate::config::{exclusion_operations, exclusion_record};
use crate::ui::BoardPanel;
use crate::ui::copy::{BOARD_NEVER_DONE, BOARD_NEVER_FAILED, Phrase};

/// The seconds the panel says that an app is left out.
const NEVER_SHOWN: u8 = 6;

/// An app left out whose exclusion is on its way to the file.
pub(super) struct Leaving {
    program: String,
    app: String,
    /// What it gave goes too.
    remove: bool,
}

impl AppState {
    /// Keep nothing more from the app the panel names, then with `remove`
    /// delete what it gave.
    pub(super) fn never_keep(&mut self, remove: bool) {
        let Some((program, app)) = self.open_board_panel().and_then(BoardPanel::take_left_out) else {
            return;
        };
        if !self.leave_out(&program, &app) {
            return self.say_on_board(self.catalog().text(BOARD_NEVER_FAILED).to_owned(), NEVER_SHOWN);
        }
        self.hexboard.leaving.push(Leaving { program, app, remove });
        self.settle_leaving(None);
    }

    /// Whether `program` is left out now, added to the exclusions if needed.
    pub(super) fn leave_out(&mut self, program: &str, app: &str) -> bool {
        match exclusion_operations(self.settings_app.hexboard.exclusions(), program, Some(app)) {
            // An earlier save may have failed.
            Ok(operations) if operations.is_empty() => self.save_owed(SettingsFile::Hexboard),
            Ok(operations) => {
                self.commit_hexpick_change(Phrase::new(BOARD_NEVER_DONE).with("app", app), operations, None);
            }
            Err(refused) => {
                eprintln!("hexway: an app is not left out of the clipboard history: {refused:?}");
                return false;
            }
        }
        self.is_left_out(program)
    }

    fn is_left_out(&self, program: &str) -> bool {
        let again = exclusion_operations(self.settings_app.hexboard.exclusions(), program, None);
        again.is_ok_and(|operations| operations.is_empty())
    }

    /// Hexboard's file was written, or its writer gave up the saves up to
    /// `given_up`: finish the apps left out whose own exclusion that decides.
    pub(in crate::app::state) fn settle_leaving(&mut self, given_up: Option<u64>) {
        for left in std::mem::take(&mut self.hexboard.leaving) {
            // It may have been taken back meanwhile.
            if !self.is_left_out(&left.program) {
                continue;
            }
            let record = exclusion_record(&left.program).unwrap_or_default();
            match self.settings_app.hexboard.saved(&record, given_up) {
                SideSaved::OnItsWay => self.hexboard.leaving.push(left),
                SideSaved::Unsaved => self.say_or_keep_as(unsaved_words(self.settings_app.hexboard.lost_header())),
                SideSaved::Saved => {
                    if left.remove {
                        self.hexboard.end_hold(moment());
                        self.hexboard.act(PersonAct::DeleteFrom(left.program), moment());
                    }
                    self.say_on_board(self.catalog().fill(BOARD_NEVER_DONE, [&left.app]), NEVER_SHOWN);
                }
            }
        }
        self.refresh_board(true);
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    #[test]
    fn an_app_is_said_to_be_left_out_only_once_the_file_holds_it() {
        let source = include_str!("leave_out.rs");
        let settled = source.split_once("fn settle_leaving(").expect("defined").1;
        let settled = settled.split_once("# Tests #").expect("the tests follow").0;
        let (before, saved) = settled.split_once("SideSaved::Saved => {").expect("a save finishes it");
        assert!(!before.contains("DeleteFrom") && !before.contains("BOARD_NEVER_DONE"));
        assert!(saved.contains("PersonAct::DeleteFrom(left.program)") && saved.contains("BOARD_NEVER_DONE"));
        let outcomes = include_str!("../hexpick_files/outcomes.rs");
        assert!(outcomes.contains("self.settle_leaving(given_up);"), "each save is heard of");
    }
}
