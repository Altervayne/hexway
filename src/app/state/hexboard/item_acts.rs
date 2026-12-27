//! What the panel asks to be done with an item: it is put on the clipboard,
//! pinned, deleted with an Undo, opened or shown in its folder. What the
//! search field copies goes to the clipboard and into no history.

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::super::AppState;
use super::super::start_input::PasteTarget;
use super::super::start_runs::folder_request;
use super::super::timers::tool_timers::CLIPBOARD_BOARD_TIMER;
use super::moment;
use super::person_acts::{ActOutcome, PersonAct};
use crate::config::ClearLeft;
use crate::locale::TextKey;
use crate::platform::{LaunchRequest, copy_text_unkept};
use crate::ui::copy::{
    BOARD_ANSWER_FIRST, BOARD_CLEARED, BOARD_CLEARED_LEFT, BOARD_LEFT_ITEMS, BOARD_LEFT_KEY, BOARD_LEFT_LIST, BOARD_LEFT_LIST_AND_KEY,
    BOARD_NOT_CLEARED, BOARD_OPEN_RUNS,
};
use crate::ui::{BoardAct, BoardPanel, StatusPanel};

/// The step of an Undo running out and of an ask arming.
const BOARD_STEP: Duration = Duration::from_millis(100);
/// The seconds the panel says that the history was cleared, or was not.
pub(super) const CLEARED_SHOWN: u8 = 4;

/// What opens `target`, a link or a file as it was copied: nothing in it is a
/// variable. With `folder` it is shown in its folder.
fn open_request(target: String, folder: bool) -> LaunchRequest {
    if folder { folder_request(target) } else { LaunchRequest { literal: true, ..LaunchRequest::open(target) } }
}

/// What a clear that stopped half way says is gone and is not.
fn left_words(left: ClearLeft) -> TextKey {
    match left {
        ClearLeft::Items => BOARD_LEFT_ITEMS,
        ClearLeft::List => BOARD_LEFT_LIST,
        ClearLeft::ListAndKey => BOARD_LEFT_LIST_AND_KEY,
        ClearLeft::Key => BOARD_LEFT_KEY,
    }
}

impl AppState {
    pub(super) fn open_board_panel(&mut self) -> Option<&mut BoardPanel> {
        match self.status_flyout.panel.as_mut() {
            Some(StatusPanel::Hexboard(panel)) => Some(panel),
            _ => None,
        }
    }

    /// Do what the panel asked.
    pub(in crate::app::state) fn run_board_act(&mut self, act: BoardAct) {
        match act {
            BoardAct::Copy(id) => return self.copy_from_board(id),
            BoardAct::Pin { id, on } => {
                self.hexboard.act(PersonAct::Pin { id, on }, moment());
            }
            BoardAct::Delete { id, copies } => self.hexboard.hold_delete((id, copies), Instant::now(), moment()),
            BoardAct::Undo => {
                let back = self.hexboard.undo_delete();
                if let (Some(id), Some(panel)) = (back, self.open_board_panel()) {
                    panel.put_back(id);
                }
            }
            BoardAct::Open { id, folder } => {
                self.hexboard.act(PersonAct::Locate { id, folder }, moment());
            }
            BoardAct::NeverKeep { remove } => self.never_keep(remove),
            BoardAct::Clear { pinned } => self.clear_board(PersonAct::Clear { pinned }),
            BoardAct::ClearEverything => self.clear_board(PersonAct::ClearEverything),
            BoardAct::Pause(pause) => self.pause_board(pause),
            BoardAct::Resume => self.resume_board(),
            BoardAct::AskToKeep => self.hexboard.board.asking = true,
            BoardAct::NotNow => self.decline_keeping(),
            BoardAct::ToggleHidden => self.toggle_board_hiding(),
            BoardAct::AnswerHeld { remove } => self.answer_held(remove),
            BoardAct::Told => {
                self.hexboard.act(PersonAct::Told, moment());
            }
            BoardAct::CopyField => self.copy_board_field(),
            BoardAct::PasteField => self.paste_from_clipboard(self.status_flyout.handle, PasteTarget::Board),
        }
        self.refresh_board(true);
    }

    /// Put the item on the clipboard for the person to paste, and close.
    fn copy_from_board(&mut self, id: u64) {
        self.hexboard.paste_target = None;
        self.paste_history_item(id, false);
        self.close_status_flyout(true);
    }

    fn copy_board_field(&mut self) {
        let Some(text) = self.open_board_panel().and_then(BoardPanel::take_copied) else {
            return;
        };
        let owner = self.status_flyout.handle;
        let scheduled = self.host.handle().run_outside_handler(move || {
            if let Err(error) = copy_text_unkept(owner, &text) {
                eprintln!("hexway: the text could not be copied: {error}");
            }
        });
        if let Err(error) = scheduled {
            eprintln!("hexway: the text could not be copied: {error}");
        }
    }

    /// Text read from the clipboard for the search field.
    pub(in crate::app::state) fn paste_in_board(&mut self, text: &str) {
        if !self.board_open() {
            return;
        }
        if let Some(outcome) = self.open_board_panel().map(|panel| panel.paste_text(text)) {
            self.act_on_panel_outcome(outcome);
            self.refresh_board(false);
        }
    }

    pub(super) fn clear_board(&mut self, act: PersonAct) {
        self.hexboard.end_hold(moment());
        if !self.hexboard.act(act, moment()) {
            self.say_or_keep(BOARD_NOT_CLEARED);
        }
    }

    /// Say `line`, that something was not done, now, in the panel or on its
    /// page in Settings, or as the panel next opens where it closed first.
    pub(super) fn say_or_keep(&mut self, line: TextKey) {
        self.say_or_keep_as([line, line]);
    }

    /// `say_or_keep` with the panel's line, then the page's.
    pub(super) fn say_or_keep_as(&mut self, [line, on_page]: [TextKey; 2]) {
        if self.board_open() {
            self.say_on_board(self.catalog().text(line).to_owned(), CLEARED_SHOWN);
        } else if !self.say_on_page(on_page) {
            self.hexboard.board.unsaid = Some(line);
        }
    }

    pub(super) fn say_on_board(&mut self, words: String, seconds: u8) {
        if let Some(panel) = self.open_board_panel() {
            panel.say(words, seconds);
        }
    }

    /// Take what became of the acts. One whose panel closed meanwhile opens
    /// nothing, and says only what was not erased, at the next opening.
    pub(super) fn take_act_outcomes(&mut self) {
        for outcome in std::mem::take(&mut self.hexboard.acted) {
            let line = match outcome {
                ActOutcome::ClearedInPart(left) => {
                    self.drop_board_pictures();
                    self.say_or_keep(left_words(left));
                    continue;
                }
                ActOutcome::NotCleared => {
                    self.say_or_keep(BOARD_NOT_CLEARED);
                    continue;
                }
                ActOutcome::NotTold => {
                    self.say_or_keep(BOARD_ANSWER_FIRST);
                    continue;
                }
                ActOutcome::Cleared { left } if !self.board_open() => {
                    self.say_on_page(if left { BOARD_CLEARED_LEFT } else { BOARD_CLEARED });
                    continue;
                }
                _ if !self.board_open() => continue,
                ActOutcome::PinRefused => {
                    self.open_board_panel().into_iter().for_each(BoardPanel::refuse_pin);
                    continue;
                }
                ActOutcome::Located { target, folder } => {
                    self.open_located(target, folder);
                    continue;
                }
                ActOutcome::NotLocated => {
                    self.open_board_panel().into_iter().for_each(BoardPanel::say_gone);
                    continue;
                }
                ActOutcome::Cleared { left } => {
                    self.drop_board_pictures();
                    if left { BOARD_CLEARED_LEFT } else { BOARD_CLEARED }
                }
                ActOutcome::Runs => BOARD_OPEN_RUNS,
            };
            self.say_on_board(self.catalog().text(line).to_owned(), CLEARED_SHOWN);
        }
    }

    /// The panel closes first: what opens takes the focus.
    fn open_located(&mut self, target: String, folder: bool) {
        self.close_status_flyout(false);
        let request = open_request(target, folder);
        if folder {
            self.request_launch("a clipboard item's folder", request);
        } else {
            self.request_launch("a clipboard item", request);
        }
    }

    /// A step of the panel's own timer.
    pub(in crate::app::state) fn on_board_step(&mut self) {
        let resting = matches!(&self.status_flyout.panel, Some(StatusPanel::Hexboard(panel)) if panel.rests_on_undo());
        self.hexboard.step_hold(Instant::now(), resting, moment());
        if self.board_open() {
            self.refresh_board(true);
        } else {
            self.stop_board_step();
        }
    }

    /// Give `panel` the time its Undo has left, and keep the steps coming
    /// while that runs, an ask arms or the pointer passes over rows. Returns
    /// whether it changed.
    pub(super) fn follow_board_steps(&mut self, panel: &mut BoardPanel) -> bool {
        let share = self.hexboard.undo_share();
        let changed = panel.set_undo(share) | panel.settle_pointer(Instant::now());
        let wanted = share.is_some() || panel.is_arming() || panel.is_passing();
        if !wanted {
            self.stop_board_step();
        } else if !self.hexboard.board.stepping {
            match self.host.handle().start_interval_timer(CLIPBOARD_BOARD_TIMER, BOARD_STEP) {
                Ok(()) => self.hexboard.board.stepping = true,
                Err(error) => eprintln!("hexway: a delete is written as the clipboard history closes, its timer refused: {error}"),
            }
        }
        changed
    }

    /// The panel closed: what it held to be deleted goes.
    pub(super) fn end_board_acts(&mut self) {
        self.hexboard.end_hold(moment());
        self.stop_board_step();
    }

    fn stop_board_step(&mut self) {
        if std::mem::take(&mut self.hexboard.board.stepping) {
            self.host.handle().stop_timer(CLIPBOARD_BOARD_TIMER);
        }
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::open_request;
    use crate::app::state::launch_serve::gone_code;

    #[test]
    fn a_link_and_a_file_open_as_they_are_and_only_a_file_is_looked_for() {
        for link in ["https://a.example/%PATH%", "mailto:a@b.example"] {
            let request = open_request(link.to_owned(), false);
            assert!(request.literal && request.target == link && request.arguments.is_empty(), "{link}");
            assert_eq!(gone_code(&request), None, "{link}");
        }
        let gone = open_request(r"C:\hexway-no-such-folder\%PATH%.txt".to_owned(), false);
        assert!(gone.literal && gone_code(&gone).is_some());
        let shown = open_request(r"C:\a\%PATH%.txt".to_owned(), true);
        assert_eq!(shown.arguments, [r#"/select,"C:\a\%PATH%.txt""#]);
    }

    #[test]
    fn the_steps_run_while_the_pointer_passes_over_rows_and_see_it_rest() {
        let steps = include_str!("item_acts.rs").split_once("fn follow_board_steps(").expect("defined").1;
        let steps = steps.split_once("fn end_board_acts(").expect("the next").0;
        let (before, after) = steps.split_once("panel.settle_pointer(").expect("settled there");
        assert!(!before.contains("is_passing") && after.contains("|| panel.is_passing();"));
    }

    #[test]
    fn what_was_not_erased_is_said_at_the_next_opening_when_the_panel_closed_first() {
        let acts = include_str!("item_acts.rs");
        let taken = acts.split_once("fn take_act_outcomes(").expect("defined").1;
        let (kept, dropped) = taken.split_once("_ if !self.board_open() => continue,").expect("the rest is let go");
        for outcome in ["ActOutcome::ClearedInPart(left)", "ActOutcome::NotCleared", "ActOutcome::NotTold"] {
            assert!(kept.contains(outcome) && !dropped.split("// # Tests #").next().is_some_and(|rest| rest.contains(outcome)), "{outcome}");
        }
        let open = include_str!("panel_open.rs").split_once("fn open_board(").expect("defined").1;
        let said = open.split_once("board.unsaid.take()").expect("said as it opens").1;
        assert!(said.split_once("self.show_status_panel(").expect("then shown").0.contains("panel.say("));
    }
}
