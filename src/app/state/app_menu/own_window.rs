//! The menu of one of Hexway's own app windows: the settings window, the
//! editor window, the colour history, the converter, the modules history and
//! each Hexsnap editor. Everything it asks runs on the thread the window
//! belongs to, so nothing here waits for the window or goes to the arranger:
//! minimize, maximize, restore and close are posted as its caption's buttons
//! post them, a close then asking what the window asks before it goes, and a
//! placement is made at once, the sizes it causes read back after it. While a
//! dialog is up over the window it takes nothing: the dialog comes to the
//! front instead, and the run chip says so, whatever the row.

// -- Crate Imports --
use super::super::AppState;
use super::super::own_window_keys::OwnWindow;
use super::super::run_words::{ACT_HELD_BY_DIALOG, HELD_BY_DIALOG};
use super::menu_facts::{Standing, facts_of};
use super::window_acts::{return_after, target_of, unplaced_line};
use crate::locale::TemplateKey;
use crate::platform::{ForeignWindow, PlaceTarget, SystemCommand, WindowHandle, place_window};
use crate::ui::copy::Phrase;
use crate::ui::{AppMenuFacts, WindowAct};

/// An own app window as it was when a bar named it: opened again, it is
/// another window.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) struct OwnNamed {
    pub(super) own: OwnWindow,
    pub(super) handle: WindowHandle,
}

/// How an act reaches the window.
#[derive(Clone, Debug, PartialEq, Eq)]
enum OwnStep {
    /// Not at all: a dialog must be answered first, as this line says.
    Held(TemplateKey<1>),
    Post(SystemCommand),
    Place(PlaceTarget),
}

/// How `act` reaches a window on `screen`, `held` by a dialog or not,
/// `maximized` or not, `others` being the devices the menu offered; `None` for
/// a screen it did not offer.
fn step_of(act: WindowAct, held: bool, screen: &str, maximized: bool, others: &[String]) -> Option<OwnStep> {
    if held {
        let line = if act == WindowAct::Close { HELD_BY_DIALOG } else { ACT_HELD_BY_DIALOG };
        return Some(OwnStep::Held(line));
    }
    let command = match act {
        WindowAct::Restore => SystemCommand::Restore,
        WindowAct::Minimize => SystemCommand::Minimize,
        WindowAct::Maximize => SystemCommand::Maximize,
        WindowAct::Close => SystemCommand::Close,
        WindowAct::Snap(_) | WindowAct::MoveTo { .. } => {
            return target_of(act, screen, maximized, others).map(OwnStep::Place);
        }
    };
    Some(OwnStep::Post(command))
}

/// What takes the front as `act` closes the menu of `window`: `held` by a
/// dialog, the window, which gives way to its dialog; one that `asks` before
/// it closes, to show its question; else as for any window, `before` having
/// had it.
fn front_after(act: WindowAct, (held, asks): (bool, bool), window: ForeignWindow, before: Option<ForeignWindow>) -> Option<ForeignWindow> {
    if held { Some(window) } else { return_after(act, asks, window, before) }
}

/// The one of the `open` own windows that is in front, as `leads` tells.
fn leading<Handle: Copy>(open: impl Iterator<Item = (OwnWindow, Handle)>, leads: impl Fn(Handle) -> bool) -> Option<(OwnWindow, Handle)> {
    open.into_iter().find(|(_, handle)| leads(*handle))
}

/// Whether the own window `named` is still among those `open`, and still the
/// same window.
fn still_open<Handle: PartialEq>(mut open: impl Iterator<Item = (OwnWindow, Handle)>, named: (OwnWindow, Handle)) -> bool {
    open.any(|open| open == named)
}

impl AppState {
    /// The own app window in front, itself or with a dialog of its own.
    pub(super) fn own_in_front(&self) -> Option<OwnNamed> {
        leading(self.own_app_windows(), WindowHandle::leads_front).map(|(own, handle)| OwnNamed { own, handle })
    }

    pub(super) fn is_own_open(&self, named: OwnNamed) -> bool {
        still_open(self.own_app_windows(), (named.own, named.handle))
    }

    /// Whether `named` is in sight on `screen`.
    pub(super) fn own_stands_on(&self, named: OwnNamed, screen: &str) -> bool {
        self.is_own_open(named)
            && named.handle.is_in_sight()
            && named.handle.monitor_device_name().is_some_and(|own| own.eq_ignore_ascii_case(screen))
    }

    /// The windows changed, or a press is on the name: an own window that took
    /// the front without its own activation saying so, through a dialog it has
    /// up, is named before anything acts on the name.
    pub(in crate::app::state) fn own_window_took_front(&mut self) {
        let count = self.windows.model.count();
        if self.own_in_front().is_some_and(|front| !self.app_menus.fronts.knows(front, count)) {
            self.sync_app_names();
        }
    }

    /// One of Hexway's own app windows changed place, size or sight with no
    /// change of what is in front: the names and an open menu follow it.
    pub(in crate::app::state) fn own_windows_placed(&mut self, placed: &[(isize, bool)]) {
        let own = |bits: isize| self.own_app_windows().any(|(_, handle)| handle.as_foreign().is_some_and(|window| window.bits() == bits));
        if placed.iter().any(|(bits, _)| own(*bits)) {
            self.sync_app_names();
            self.refresh_open_flyout();
        }
    }

    /// What the menu of `named` shows now, and the devices its move rows go
    /// to; `None` once the window is closed or out of sight.
    pub(super) fn own_menu_facts(&self, named: OwnNamed) -> Option<(AppMenuFacts, Vec<String>)> {
        if !self.is_own_open(named) || !named.handle.is_in_sight() {
            return None;
        }
        let state = named.handle.menu_state()?;
        let (others, devices) = self.screens_beside(named.handle.monitor_device_name().as_deref());
        Some((facts_of(state, Standing { refused: false, accepts: true }, others), devices))
    }

    /// Do `act` to `named`, closing the menu; nothing but the menu goes once
    /// the window is closed.
    pub(super) fn run_own_choice(&mut self, named: OwnNamed, act: WindowAct) {
        let window = named.handle.as_foreign().filter(|_| self.is_own_open(named));
        let (Some(window), Some(state)) = (window, named.handle.menu_state()) else {
            self.close_flyout(true);
            return;
        };
        let asks = matches!(named.own, OwnWindow::SnapEditor(_)) && self.snap_editors.asks_before_closing(named.handle);
        self.flyout.return_to = front_after(act, (state.held, asks), window, self.flyout.return_to);
        let screen = named.handle.monitor_device_name().unwrap_or_default();
        let others = self.app_menus.open.as_ref().map_or(&[][..], |open| &open.screens);
        let step = step_of(act, state.held, &screen, state.maximized, others);
        self.close_flyout(true);
        // What closing the menu gave way to may have closed the window.
        if !self.is_own_open(named) {
            return;
        }
        match step {
            Some(OwnStep::Held(line)) => {
                let name = Phrase::verbatim(self.own_window_name(named.own));
                self.say_on_chip(name.clone(), Phrase::new(line).with_phrase("window", name));
            }
            Some(OwnStep::Post(command)) => named.handle.post_system_command(command),
            Some(OwnStep::Place(target)) => self.place_own(named, window, &target),
            None => {}
        }
    }

    /// Place an own window now, never later. Its size messages meet the
    /// handler this runs in and are lost, so what it became is read back.
    fn place_own(&mut self, named: OwnNamed, window: ForeignWindow, target: &PlaceTarget) {
        let outcome = place_window(window, target);
        if let OwnWindow::SnapEditor(_) = named.own {
            self.sync_snap_editor(named.handle);
        }
        self.on_settings_moved();
        self.weigh_docks();
        let name = Phrase::verbatim(self.own_window_name(named.own));
        if let Some(line) = unplaced_line(outcome, &name) {
            self.say_on_chip(name, line);
        }
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{ACT_HELD_BY_DIALOG, HELD_BY_DIALOG, OwnStep, front_after, leading, step_of, still_open};
    use crate::app::state::own_window_keys::OwnWindow;
    use crate::app::state::settings_window::Pane;
    use crate::platform::{ForeignWindow, PlaceState, SystemCommand};
    use crate::ui::{Side, WindowAct};

    const OWN: &str = "\\\\.\\DISPLAY1";
    const SETTINGS: OwnWindow = OwnWindow::Pane(Pane::Settings);

    fn step(act: WindowAct, maximized: bool) -> Option<OwnStep> {
        step_of(act, false, OWN, maximized, &["\\\\.\\DISPLAY2".to_owned()])
    }

    #[test]
    fn what_a_caption_does_is_posted_as_its_buttons_post_it() {
        for (act, command) in [
            (WindowAct::Restore, SystemCommand::Restore),
            (WindowAct::Minimize, SystemCommand::Minimize),
            (WindowAct::Maximize, SystemCommand::Maximize),
            (WindowAct::Close, SystemCommand::Close),
        ] {
            assert_eq!(step(act, false), Some(OwnStep::Post(command)));
        }
    }

    #[test]
    fn a_snap_or_a_move_is_a_placement_on_a_screen_the_menu_offered() {
        let place = |act, maximized| match step(act, maximized) {
            Some(OwnStep::Place(target)) => Some((target.screen, target.state)),
            _ => None,
        };
        let to = |offered| WindowAct::MoveTo { offered, toward: None };
        assert_eq!(place(WindowAct::Snap(Side::Left), true), Some((OWN.to_owned(), PlaceState::Normal)));
        assert_eq!(place(to(0), true), Some(("\\\\.\\DISPLAY2".to_owned(), PlaceState::Maximized)));
        assert_eq!(step(to(1), false), None);
    }

    #[test]
    fn only_an_own_app_window_that_leads_is_in_front_a_bar_or_a_menu_never_is() {
        let open = [(SETTINGS, 5), (OwnWindow::SnapEditor(0), 6), (OwnWindow::SnapEditor(1), 7)];
        let front = |bits: i32| leading(open.into_iter(), |handle| handle == bits);
        assert_eq!(front(5), Some((SETTINGS, 5)));
        assert_eq!(front(7), Some((OwnWindow::SnapEditor(1), 7)));
        assert_eq!(front(9), None, "a surface of Hexway's, or another program");
    }

    #[test]
    fn every_row_of_a_window_held_by_a_dialog_shows_the_dialog_and_does_nothing_more() {
        let (window, before) = (ForeignWindow::for_test(4, 1), Some(ForeignWindow::for_test(9, 2)));
        let others = ["\\\\.\\DISPLAY2".to_owned()];
        let to_other = WindowAct::MoveTo { offered: 0, toward: None };
        for act in [
            WindowAct::Restore,
            WindowAct::Minimize,
            WindowAct::Maximize,
            WindowAct::Snap(Side::Left),
            WindowAct::Snap(Side::Right),
            to_other,
            WindowAct::Close,
        ] {
            let line = if act == WindowAct::Close { HELD_BY_DIALOG } else { ACT_HELD_BY_DIALOG };
            assert_eq!(step_of(act, true, OWN, false, &others), Some(OwnStep::Held(line)), "{act:?}");
            assert_eq!(front_after(act, (true, false), window, before), Some(window), "{act:?}: the dialog shows");
        }
        assert_eq!(front_after(WindowAct::Minimize, (false, true), window, before), before);
        assert_eq!(front_after(WindowAct::Close, (false, false), window, before), before);
        assert_eq!(front_after(WindowAct::Close, (false, true), window, before), Some(window), "its question shows");
    }

    #[test]
    fn a_window_closed_or_opened_again_is_not_the_one_named() {
        let open = [(SETTINGS, 5), (OwnWindow::SnapEditor(3), 6)];
        let same = |own, handle| still_open(open.into_iter(), (own, handle));
        assert!(same(SETTINGS, 5));
        assert!(!same(SETTINGS, 4), "opened again since");
        assert!(!same(OwnWindow::SnapEditor(2), 6), "another editor on a handle used again");
        assert!(!same(OwnWindow::Pane(Pane::Record), 5));
    }
}
