//! Hexboard's page in Settings: what it shows of the history, and what its
//! controls do besides changing Hexboard's file. Showing it reads the list,
//! and records nothing: a yes comes only from the question its switch asks.

// -- Std Imports --
use std::path::Path;

// -- Crate Imports --
use super::super::AppState;
use super::super::setup::PathUse;
use super::person_acts::PersonAct;
use super::watch_host::HexboardSide;
use super::{moment, now};
use crate::hexboard::Listed;
use crate::locale::TextKey;
use crate::platform::windows_history_is_on;
use crate::ui::copy::{BOARD_NEVER_FAILED, Phrase};
use crate::ui::settings_copy::BOARD_NOT_A_PROGRAM;
use crate::ui::{BoardAction, BoardFacts, BoardPause, BoardPaused, Page, PathKind};

const HALF_HOUR_MS: u64 = 30 * 60_000;

/// What the page last showed, so news that changes none of it draws nothing.
#[derive(Default)]
pub(super) struct BoardPage {
    shown: bool,
    facts: BoardFacts,
}

/// How many items `listed` holds, and their size.
fn stored(listed: &Listed) -> (usize, u64) {
    let bytes = listed.items().iter().fold(0u64, |total, item| total.saturating_add(item.bytes));
    (listed.items().len(), bytes)
}

/// The length the page shows `paused` as: the one `asked` for in this run,
/// else the nearest to the time left at `now`.
fn length_of(paused: BoardPaused, asked: Option<BoardPause>, now: u64) -> BoardPause {
    match paused {
        BoardPaused::UntilResumed => BoardPause::UntilResumed,
        BoardPaused::Until(over) => asked.filter(|asked| *asked != BoardPause::UntilResumed).unwrap_or({
            if over.saturating_sub(now) <= HALF_HOUR_MS { BoardPause::HalfHour } else { BoardPause::Hour }
        }),
    }
}

/// The program `path` names and what it is shown as, `None` for a file that
/// is no program.
fn program_at(path: &str) -> Option<(String, String)> {
    let path = Path::new(path);
    path.extension().filter(|kind| kind.eq_ignore_ascii_case("exe"))?;
    let words = |part: Option<&std::ffi::OsStr>| part.map(|part| part.to_string_lossy().into_owned());
    Some((words(path.file_name())?, words(path.file_stem())?))
}

impl HexboardSide {
    /// The page came into view, or left it. Returns whether it came.
    fn page_came_into_view(&mut self, shown: bool) -> bool {
        !std::mem::replace(&mut self.page.shown, shown) && shown
    }

    pub(super) fn page_is_shown(&self) -> bool {
        self.page.shown
    }
}

impl AppState {
    /// What Hexboard's page shows.
    pub(in crate::app::state) fn board_facts(&self) -> BoardFacts {
        let (side, file) = (&self.hexboard, &self.settings_app.hexboard);
        let settings = file.board_settings();
        let keeps = side.records(&settings);
        let paused = side.paused_words(moment()).filter(|_| keeps);
        BoardFacts {
            keeps,
            setup_unfinished: side.waits_for_setup(),
            paused: paused.map(|paused| {
                let words = super::panel_feed::board_clock().paused_words(paused, self.catalog());
                (length_of(paused, side.asked_pause, now()), words)
            }),
            stored: side.model.as_ref().map(|model| stored(&model.listed)),
            past_limits: side.model.as_ref().map(|model| (model.standing.held, model.standing.about)).filter(|(held, _)| *held > 0),
            exclusions: file.exclusions().to_vec(),
            windows_history: windows_history_is_on(),
            adding: false,
            settings,
        }
    }

    /// The page came into view: the list is read, for what it says is stored.
    pub(in crate::app::state) fn follow_board_page(&mut self) {
        let shown = self.settings_app.instance.as_ref().is_some_and(|instance| instance.view.page_shown() == Page::Hexboard);
        if self.hexboard.page_came_into_view(shown) {
            self.open_hexboard_store();
            self.refresh_board_page();
        }
    }

    /// Show what changed of the history since the page last showed it.
    pub(super) fn refresh_board_page(&mut self) {
        if !self.hexboard.page_is_shown() {
            return;
        }
        let facts = self.board_facts();
        if self.hexboard.page.facts != facts {
            self.hexboard.page.facts = facts;
            self.refresh_settings_window();
        }
    }

    /// Say `line` on the page while it shows. Returns whether it does.
    pub(super) fn say_on_page(&mut self, line: TextKey) -> bool {
        let shown = self.hexboard.page_is_shown();
        if shown {
            self.announce_in_settings(Phrase::new(line), None);
        }
        shown
    }

    /// Carry out what the page asks for.
    pub(in crate::app::state) fn act_on_board_action(&mut self, action: BoardAction) {
        match action {
            BoardAction::Keep(true) => self.start_keeping(None),
            BoardAction::Keep(false) => self.stop_keeping(),
            BoardAction::Pause(Some(pause)) => self.pause_board(pause),
            BoardAction::Pause(None) => self.resume_board(),
            BoardAction::Clear => self.clear_board(PersonAct::Clear { pinned: false }),
            BoardAction::LeaveOut { program, app } => self.leave_out_from_page(&program, &app),
            BoardAction::BrowseProgram => self.pick_path_for(PathUse::ProgramLeftOut, PathKind::File),
        }
    }

    /// The Open dialog picked `path` as a program to leave out.
    pub(in crate::app::state) fn leave_out_file(&mut self, path: &str) {
        match program_at(path) {
            Some((program, app)) => self.leave_out_from_page(&program, &app),
            None => self.announce_in_settings(Phrase::new(BOARD_NOT_A_PROGRAM), None),
        }
    }

    fn leave_out_from_page(&mut self, program: &str, app: &str) {
        if !self.leave_out(program, app) {
            self.announce_in_settings(Phrase::new(BOARD_NEVER_FAILED), None);
        }
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{BoardPause, BoardPaused, HALF_HOUR_MS, HexboardSide, length_of, program_at};

    #[test]
    fn a_pause_shows_as_the_length_asked_for_or_the_nearest_to_what_is_left() {
        let until = |left: u64| BoardPaused::Until(1000 + left);
        assert_eq!(length_of(BoardPaused::UntilResumed, Some(BoardPause::Hour), 1000), BoardPause::UntilResumed);
        assert_eq!(length_of(until(60_000), Some(BoardPause::Hour), 1000), BoardPause::Hour, "near its end");
        assert_eq!(length_of(until(HALF_HOUR_MS), None, 1000), BoardPause::HalfHour);
        assert_eq!(length_of(until(HALF_HOUR_MS + 1), Some(BoardPause::UntilResumed), 1000), BoardPause::Hour);
    }

    #[test]
    fn a_picked_program_goes_by_its_file_s_name_and_nothing_else_is_taken() {
        let named = |program: &str, app: &str| Some((program.to_owned(), app.to_owned()));
        assert_eq!(program_at(r"C:\Program Files\Vault\Vault.EXE"), named("Vault.EXE", "Vault"));
        for refused in [r"C:\notes\exe", r"C:\notes\plan.txt", r"C:\", ""] {
            assert_eq!(program_at(refused), None, "{refused}");
        }
    }

    #[test]
    fn the_page_comes_into_view_once_each_time_it_shows() {
        let mut side = HexboardSide::default();
        let came = [true, true, false, true].map(|shown| side.page_came_into_view(shown));
        assert_eq!(came, [true, false, false, true]);
    }

    /// Showing the page reads the list; only the question's yes records.
    #[test]
    fn nothing_the_page_does_by_being_shown_says_yes() {
        let source = include_str!("board_page.rs").split_once("// # Tests #").expect("the tests follow").0;
        let shown = source.split_once("fn follow_board_page(").expect("defined").1.split_once("\n    }\n").expect("closed").0;
        assert!(shown.contains("self.open_hexboard_store();") && !shown.contains("keeping"));
        assert_eq!(source.matches("start_keeping").count(), 1, "from its own answer alone");
        let lifecycle = include_str!("../settings_lifecycle.rs");
        let (followed, history) = (lifecycle.matches("self.follow_board_page();"), lifecycle.matches("self.follow_history_space_page();"));
        assert_eq!(followed.count(), history.count(), "wherever a page comes into view");
    }
}
