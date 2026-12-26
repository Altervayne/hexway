//! The use of an app's menu bar, from the press that asks for a menu to the
//! close of the last one, and the menu that waits for the program's answer in
//! between. The wait ends as an open menu would close: by another press,
//! wherever it lands, by another window in front, or by letting go off the
//! name and the entries; over another of them its menu opens instead. An answer
//! nothing waits for opens nothing. Pure: what happened is told to it.

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::NamedWindow;
use super::open_menu::AppMenuPress;
use crate::platform::WindowHandle;
use crate::ui::AppMenuPart;

/// A menu that opens once its program answered.
pub(super) struct WaitingMenu {
    pub(super) bar: WindowHandle,
    pub(super) press: AppMenuPress,
    named: NamedWindow,
    /// Which asking it waits for: an answer to an earlier one opens nothing.
    turn: u64,
    /// How many presses of any mouse button were counted as it began.
    presses: u32,
}

/// The use of a menu bar under way.
#[derive(Default)]
pub(super) struct MenuUse {
    /// The program was told, and is still to hear that it ended.
    pub(super) begun: bool,
    waiting: Option<WaitingMenu>,
    turn: u64,
    /// The submenus of the menu bar it opened ahead, by their places.
    pub(super) ahead: Vec<usize>,
    /// The command of a menu bar that ran last, and when.
    ran: Option<(AppMenuPart, Instant)>,
}

impl MenuUse {
    /// The turn the next asking has.
    pub(super) fn next_turn(&self) -> u64 {
        self.turn + 1
    }

    /// The program was asked: the menu `press` asks for on `bar` waits for the
    /// answer, with `presses` counted so far.
    pub(super) fn wait(&mut self, bar: WindowHandle, press: AppMenuPress, (named, presses): (NamedWindow, u32)) {
        self.turn = self.next_turn();
        self.begun = true;
        self.ahead.clear();
        self.waiting = Some(WaitingMenu { bar, press, named, turn: self.turn, presses });
    }

    pub(super) fn is_waiting(&self) -> bool {
        self.waiting.is_some()
    }

    /// The part of the app on `bar` whose menu waits.
    pub(super) fn waiting_on(&self, bar: WindowHandle) -> Option<AppMenuPart> {
        self.waiting.as_ref().filter(|waiting| waiting.bar == bar).map(|waiting| waiting.press.part)
    }

    /// The menu that waits does not open.
    pub(super) fn forget(&mut self) {
        self.waiting = None;
    }

    /// The window of `named` is in front: a menu of another one's does not
    /// open, even once its own comes back.
    pub(super) fn hear_front(&mut self, named: NamedWindow) {
        self.waiting.take_if(|waiting| waiting.named != named);
    }

    /// The pointer came to `part`, the name or an entry that opens a menu: that one opens.
    pub(super) fn move_to(&mut self, part: AppMenuPart) {
        if let Some(waiting) = &mut self.waiting {
            waiting.press.part = part;
        }
    }

    /// The button was let go on `bar` over `part`, or over none that
    /// opens a menu, which ends the wait.
    pub(super) fn let_go(&mut self, bar: WindowHandle, over: Option<AppMenuPart>) {
        if self.waiting_on(bar).is_some_and(|part| over != Some(part)) {
            self.forget();
        }
    }

    /// The answer to the asking of `turn` came. Returns the menu that waited
    /// for it; `presses` counted since say the person moved on.
    pub(super) fn answered(&mut self, turn: u64, presses: u32) -> Option<WaitingMenu> {
        self.waiting.take_if(|waiting| waiting.turn == turn).filter(|waiting| waiting.presses == presses)
    }

    /// It is over: the next menu asks again. One that waits is a use of its own,
    /// still to be ended.
    pub(super) fn end(&mut self) {
        self.begun = self.is_waiting();
        self.ahead.clear();
    }

    /// Whether the submenu at `path` is known as the program shows it.
    pub(super) fn knows(&self, path: &[usize]) -> bool {
        matches!(path, [top] if self.ahead.contains(top))
    }

    /// The command `part` of the menu bar is clicked at `now`. Returns whether
    /// it runs: the second click of a double click, `within` the first, does
    /// not.
    pub(super) fn runs(&mut self, part: AppMenuPart, now: Instant, within: Duration) -> bool {
        let before = self.ran.replace((part, now));
        before.is_none_or(|(last, at)| last != part || now.saturating_duration_since(at) >= within)
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{AppMenuPart, AppMenuPress, Duration, Instant, MenuUse, NamedWindow, WindowHandle};
    use crate::platform::ForeignWindow;

    const FILE: AppMenuPart = AppMenuPart::Entry(0);
    const EDIT: AppMenuPart = AppMenuPart::Entry(1);

    fn bar() -> WindowHandle {
        WindowHandle::for_test(7)
    }

    fn named(bits: isize) -> NamedWindow {
        NamedWindow { window: ForeignWindow::for_test(bits, 9), generation: 1 }
    }

    /// A press on the first entry at three presses counted.
    fn pressed() -> MenuUse {
        let mut used = MenuUse::default();
        press(&mut used, FILE, 3);
        used
    }

    fn press(used: &mut MenuUse, part: AppMenuPart, presses: u32) {
        used.forget();
        used.wait(bar(), AppMenuPress { part, return_to: None }, (named(1), presses));
    }

    fn opened(used: &mut MenuUse, turn: u64, presses: u32) -> Option<AppMenuPart> {
        used.answered(turn, presses).map(|waiting| waiting.press.part)
    }

    #[test]
    fn a_menu_opens_with_the_answer_to_its_own_press_once() {
        let mut used = pressed();
        used.let_go(bar(), Some(FILE));
        assert_eq!(opened(&mut used, 1, 3), Some(FILE));
        assert_eq!(opened(&mut used, 1, 3), None);
    }

    #[test]
    fn a_press_anywhere_since_or_another_window_in_front_ends_the_wait() {
        let mut elsewhere = pressed();
        assert!(opened(&mut elsewhere, 1, 4).is_none() && !elsewhere.is_waiting());
        let mut switched = pressed();
        switched.hear_front(named(1));
        assert!(switched.is_waiting());
        switched.hear_front(named(2));
        switched.hear_front(named(1));
        assert_eq!(opened(&mut switched, 1, 3), None, "back in front, but the person moved on");
        let mut forgotten = pressed();
        forgotten.forget();
        assert_eq!(opened(&mut forgotten, 1, 3), None);
    }

    #[test]
    fn letting_go_off_the_entries_ends_the_wait_and_over_another_opens_that_one() {
        for over in [None, Some(AppMenuPart::Name)] {
            let mut used = pressed();
            used.let_go(bar(), over);
            assert!(!used.is_waiting(), "{over:?}");
        }
        let mut used = pressed();
        used.move_to(EDIT);
        used.let_go(bar(), Some(EDIT));
        assert_eq!(opened(&mut used, 1, 3), Some(EDIT));
        let mut back = pressed();
        back.move_to(AppMenuPart::Name);
        back.let_go(bar(), Some(AppMenuPart::Name));
        assert_eq!(opened(&mut back, 1, 3), Some(AppMenuPart::Name));
        let mut other_bar = pressed();
        other_bar.let_go(WindowHandle::for_test(8), None);
        assert!(other_bar.is_waiting());
    }

    #[test]
    fn a_second_press_waits_for_an_answer_of_its_own() {
        let mut used = pressed();
        press(&mut used, EDIT, 4);
        assert_eq!(opened(&mut used, 1, 4), None, "the first one's answer");
        assert!(used.is_waiting() && used.begun);
        used.end();
        assert!(used.begun, "the first one ended, not this one");
        assert_eq!(opened(&mut used, 2, 4), Some(EDIT));
    }

    #[test]
    fn a_double_click_runs_a_command_of_the_menu_bar_once() {
        let (now, within) = (Instant::now(), Duration::from_millis(500));
        let later = |ms| now + Duration::from_millis(ms);
        let mut used = MenuUse::default();
        assert!(used.runs(FILE, now, within));
        assert!(!used.runs(FILE, later(200), within));
        assert!(used.runs(FILE, later(800), within), "a click of its own");
        assert!(used.runs(EDIT, later(900), within));
    }

    #[test]
    fn only_a_submenu_of_the_menu_bar_opened_ahead_is_not_asked_again() {
        let mut used = MenuUse { begun: true, ahead: vec![0, 3], ..MenuUse::default() };
        assert!(used.knows(&[3]) && !used.knows(&[2]) && !used.knows(&[3, 1]) && !used.knows(&[]));
        used.end();
        assert!(!used.begun && !used.knows(&[3]));
    }
}
