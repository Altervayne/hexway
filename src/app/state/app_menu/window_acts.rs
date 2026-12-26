//! What the rows of a window's menu do, always to the window the menu opened
//! for and only while it is that window. Minimize and close go as they do
//! from a window's button. Every other row is a placement by the arranger,
//! off this thread: the window is given the front first, since only a window
//! in front truly maximizes. A window with a dialog up keeps the dialog in
//! front, and does not close until the dialog is answered: the dialog shows
//! instead. That, and a placement that did not happen, is said on the run
//! chip. A window of Hexway's own is asked through `own_window` instead.

// -- Crate Imports --
use super::super::AppState;
use super::super::hive_flyout_words::CAPTURE_ADMINISTRATOR;
use super::super::run_words::{HELD_BY_DIALOG, NOT_MOVED, NOT_RESPONDING, NO_ARRANGER, SCREEN_GONE, UNMOVED, not_placed};
use super::{Named, NamedWindow};
use crate::app::arranger_jobs::ArrangeJob;
use crate::app::windows::request_follow::ArrangeAct;
use crate::platform::{
    ForeignWindow, PlaceFrame, PlaceOutcome, PlaceState, PlaceTarget, refocus_dialog, window_menu_state,
};
use crate::ui::copy::Phrase;
use crate::ui::{MenuAction, Side, WindowAct};

/// The halves of a work area, in ten-thousandths.
const LEFT_HALF: [u16; 4] = [0, 0, 5_000, 10_000];
const RIGHT_HALF: [u16; 4] = [5_000, 0, 5_000, 10_000];

/// Where `act` puts a window that is on `screen` and `maximized` or not,
/// `others` being the devices the menu offered; `None` for an act that is no
/// placement, or a screen it did not offer. A maximized window stays so on
/// the screen it moves to.
pub(super) fn target_of(act: WindowAct, screen: &str, maximized: bool, others: &[String]) -> Option<PlaceTarget> {
    let (screen, frame, state) = match act {
        WindowAct::Restore => (screen, PlaceFrame::Kept, PlaceState::Normal),
        WindowAct::Maximize => (screen, PlaceFrame::Kept, PlaceState::Maximized),
        WindowAct::Snap(Side::Left) => (screen, PlaceFrame::Fractions(LEFT_HALF), PlaceState::Normal),
        WindowAct::Snap(Side::Right) => (screen, PlaceFrame::Fractions(RIGHT_HALF), PlaceState::Normal),
        WindowAct::MoveTo { offered, .. } => {
            let state = if maximized { PlaceState::Maximized } else { PlaceState::Normal };
            (others.get(usize::from(offered))?.as_str(), PlaceFrame::Moved, state)
        }
        WindowAct::Minimize | WindowAct::Close => return None,
    };
    Some(PlaceTarget { screen: screen.to_owned(), frame, state })
}

/// What takes the front as `act` closes the menu of `window`: a window to be
/// placed does, since only a window in front truly maximizes, and so does one
/// `held` by a question that is asked to close, to show the question; for the rest
/// what had it before does, `before`.
pub(super) fn return_after(act: WindowAct, held: bool, window: ForeignWindow, before: Option<ForeignWindow>) -> Option<ForeignWindow> {
    match act {
        WindowAct::Minimize => before,
        WindowAct::Close if !held => before,
        _ => Some(window),
    }
}

/// Why a window the menu placed did not go, as the run chip says it of the
/// window `name`; nothing once it went, or is gone.
pub(super) fn unplaced_line(outcome: PlaceOutcome, name: &Phrase) -> Option<Phrase> {
    match outcome {
        PlaceOutcome::Placed(_) | PlaceOutcome::Clamped(_) | PlaceOutcome::Gone => None,
        PlaceOutcome::Refused => Some(Phrase::new(CAPTURE_ADMINISTRATOR)),
        PlaceOutcome::Hung => Some(not_placed(NOT_RESPONDING, name)),
        PlaceOutcome::Unmoved => Some(not_placed(UNMOVED, name)),
        PlaceOutcome::Failed => Some(not_placed(NOT_MOVED, name)),
        PlaceOutcome::NoScreen => Some(not_placed(SCREEN_GONE, name)),
    }
}

impl AppState {
    /// Run `action` chosen in a menu of the window a top bar names. Returns
    /// whether it was the menu's.
    pub(in crate::app::state) fn run_app_menu_choice(&mut self, action: MenuAction) -> bool {
        let MenuAction::Window(act) = action else {
            return self.run_entry_choice(action);
        };
        let subject = match self.app_menus.open.as_ref().map(|open| open.subject) {
            Some(Named::Own(subject)) => {
                self.run_own_choice(subject, act);
                return true;
            }
            Some(Named::App(subject)) => Some(subject),
            None => None,
        };
        let entry = subject.and_then(|subject| {
            let entry = self.windows.model.entry_of(subject.window)?;
            (entry.generation == subject.generation && subject.window.is_alive()).then_some(entry)
        });
        let (Some(subject), Some(entry)) = (subject, entry) else {
            self.close_flyout(true);
            return true;
        };
        let window = subject.window;
        let held = window_menu_state(window).is_some_and(|state| state.held && !state.hung);
        self.flyout.return_to = return_after(act, held, window, self.flyout.return_to);
        if act == WindowAct::Close && held {
            self.close_flyout(true);
            let name = self.arranged_name(window);
            self.say_on_chip(name.clone(), Phrase::new(HELD_BY_DIALOG).with_phrase("window", name));
            return true;
        }
        let request = match act {
            WindowAct::Minimize => Some(ArrangeAct::Minimize),
            WindowAct::Close => Some(ArrangeAct::Close),
            _ => None,
        };
        if let Some(request) = request {
            self.close_flyout(true);
            self.arrange(window, request);
            return true;
        }
        let screen = entry.reading.screen.clone().unwrap_or_default();
        let others = self.app_menus.open.as_ref().map_or(&[][..], |open| &open.screens);
        let target = target_of(act, &screen, window.flags().maximized, others);
        self.close_flyout(true);
        if let Some(target) = target {
            self.place_from_menu(subject, target);
        }
        true
    }

    fn place_from_menu(&mut self, subject: NamedWindow, target: PlaceTarget) {
        let job = ArrangeJob::PlaceInFront { generation: subject.generation, target };
        if self.send_arrangement(subject.window, job) {
            self.app_menus.placing.push(subject);
            return;
        }
        let name = self.arranged_name(subject.window);
        let line = not_placed(NO_ARRANGER, &name);
        self.say_on_chip(name, line);
    }

    /// The arranger answered a placement no routine asked for: one the menu
    /// sent that did not happen is said.
    pub(in crate::app::state) fn note_menu_placement(&mut self, window: ForeignWindow, generation: u32, outcome: PlaceOutcome) {
        let sent = NamedWindow { window, generation };
        let placing = &mut self.app_menus.placing;
        let Some(index) = placing.iter().position(|placing| *placing == sent) else {
            return;
        };
        placing.remove(index);
        refocus_dialog(window);
        let name = self.arranged_name(window);
        if let Some(line) = unplaced_line(outcome, &name) {
            self.say_on_chip(name, line);
        }
    }

    /// The arranger was stuck and replaced: what the menu had sent it is lost
    /// with it, and said.
    pub(in crate::app::state) fn drop_menu_placements(&mut self) {
        for sent in self.app_menus.placing.clone() {
            self.note_menu_placement(sent.window, sent.generation, PlaceOutcome::Hung);
        }
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{LEFT_HALF, RIGHT_HALF, return_after, target_of, unplaced_line};
    use crate::locale::Catalog;
    use crate::platform::{ForeignWindow, PlaceFrame, PlaceOutcome, PlaceState, ScreenRectangle};
    use crate::ui::copy::Phrase;
    use crate::ui::{Side, WindowAct};

    const OWN: &str = "\\\\.\\DISPLAY1";

    fn sent(act: WindowAct, maximized: bool) -> Option<(String, PlaceFrame, PlaceState)> {
        let others = ["\\\\.\\DISPLAY2".to_owned(), "\\\\.\\DISPLAY3".to_owned()];
        target_of(act, OWN, maximized, &others).map(|target| (target.screen, target.frame, target.state))
    }

    #[test]
    fn a_row_places_the_window_on_its_own_screen_or_the_one_it_names() {
        let own = OWN.to_owned();
        assert_eq!(sent(WindowAct::Restore, true), Some((own.clone(), PlaceFrame::Kept, PlaceState::Normal)));
        assert_eq!(sent(WindowAct::Maximize, false), Some((own.clone(), PlaceFrame::Kept, PlaceState::Maximized)));
        assert_eq!(sent(WindowAct::Snap(Side::Left), true), Some((own.clone(), PlaceFrame::Fractions(LEFT_HALF), PlaceState::Normal)));
        assert_eq!(sent(WindowAct::Snap(Side::Right), false), Some((own, PlaceFrame::Fractions(RIGHT_HALF), PlaceState::Normal)));
        let to = |offered| WindowAct::MoveTo { offered, toward: None };
        assert_eq!(sent(to(1), false), Some(("\\\\.\\DISPLAY3".to_owned(), PlaceFrame::Moved, PlaceState::Normal)));
        assert_eq!(sent(to(0), true).map(|target| target.2), Some(PlaceState::Maximized), "maximized there too");
        assert_eq!(sent(to(2), false), None, "a screen the menu never offered");
        assert_eq!(sent(WindowAct::Close, false), None);
        assert_eq!(sent(WindowAct::Minimize, false), None);
    }

    #[test]
    fn a_placed_window_takes_the_front_and_one_asked_to_go_gives_it_back() {
        let (window, before) = (ForeignWindow::for_test(4, 1), Some(ForeignWindow::for_test(9, 2)));
        let left = |act, held| return_after(act, held, window, before);
        for held in [false, true] {
            for act in [WindowAct::Restore, WindowAct::Maximize, WindowAct::Snap(Side::Left), WindowAct::MoveTo { offered: 0, toward: None }] {
                assert_eq!(left(act, held), Some(window), "{act:?}");
            }
            assert_eq!(left(WindowAct::Minimize, held), before);
        }
        assert_eq!(left(WindowAct::Close, false), before);
        assert_eq!(left(WindowAct::Close, true), Some(window), "its dialog shows");
    }

    #[test]
    fn a_placement_that_did_not_happen_is_said_and_one_that_did_is_not() {
        let name = Phrase::verbatim("Notes");
        let frame = ScreenRectangle { left: 0, top: 0, right: 10, bottom: 10 };
        for quiet in [PlaceOutcome::Placed(frame), PlaceOutcome::Clamped(frame), PlaceOutcome::Gone] {
            assert_eq!(unplaced_line(quiet, &name).map(|line| line.render(Catalog::english())), None);
        }
        for said in [PlaceOutcome::Refused, PlaceOutcome::Hung, PlaceOutcome::Unmoved, PlaceOutcome::Failed, PlaceOutcome::NoScreen] {
            let line = unplaced_line(said, &name).map(|line| line.render(Catalog::english()));
            assert!(line.is_some_and(|line| !line.is_empty()), "{said:?}");
        }
    }
}
