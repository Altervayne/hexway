//! What the lines of an app's own menus do: a submenu opens beside its menu,
//! and a deeper one in that one's place with a way back; a line chosen closes
//! the menu, which gives the front back to the window, and only then is the
//! app sent it. The rows shown follow each fresh read of what they came from.

// -- Crate Imports --
use super::super::AppState;
use super::super::hive_flyout_words::CAPTURE_HUNG;
use super::super::run_words::{ACT_HELD_BY_DIALOG, ENTRY_BEHIND, ENTRY_GONE, ENTRY_REFUSED};
use super::entry_menu::OpenEntry;
use super::menu_worker::MenuRequest;
use super::{Named, NamedWindow};
use crate::platform::{MenuChoice, MenuTrouble, return_focus, window_menu_state};
use crate::ui::MenuAction;
use crate::ui::copy::Phrase;

impl AppState {
    /// Run `action` chosen in one of an app's own menus. Returns whether it
    /// was one of theirs.
    pub(super) fn run_entry_choice(&mut self, action: MenuAction) -> bool {
        if !self.entry_menu_open() {
            return false;
        }
        let Some((Named::App(named), entry)) = self.app_menus.open.as_ref().map(|open| (open.subject, &open.entry)) else {
            return false;
        };
        match action {
            MenuAction::AppSubmenu(line) => self.open_entry_submenu(line, self.flyout.submenu.by_keyboard),
            MenuAction::AppLine(line) => match entry.lines.line(line).cloned() {
                Some(choice) => self.choose_entry(named, choice),
                None => self.close_flyout(true),
            },
            MenuAction::LevelBack => {
                if let Some(child) = self.flyout.flyout.as_mut().and_then(|flyout| flyout.child_mut()) {
                    child.go_back();
                }
                self.place_and_draw_flyout();
            }
            _ => return false,
        }
        true
    }

    /// Open the submenu row `line` opens: beside the menu, or, from a row of
    /// the submenu there, in its place, with a way back.
    pub(in crate::app::state) fn open_entry_submenu(&mut self, line: u16, by_keyboard: bool) {
        let Some(mut open) = self.app_menus.open.take() else {
            return;
        };
        let path = open.entry.lines.line(line).map(|line| line.path.clone());
        if let (Named::App(named), Some(path)) = (open.subject, path) {
            let opener = self.flyout.flyout.as_ref().and_then(|flyout| flyout.row_of(MenuAction::AppSubmenu(line)));
            let catalog = self.catalog();
            let entries = self.app_menus.reads.of(named).unwrap_or_default();
            let slow = self.app_menus.reads.is_slow(named, &path);
            let rows = open.entry.lines.rows(entries, &path, (opener.is_none(), slow), catalog);
            if let (Some(rows), Some(flyout)) = (rows, self.flyout.flyout.as_mut()) {
                if opener.is_none() || flyout.opener() != opener {
                    flyout.set_app_lines(open.entry.lines.shown());
                    match (opener, flyout.child_mut()) {
                        (Some(opener), _) => {
                            flyout.close_child();
                            flyout.open_child(rows, opener, by_keyboard);
                            open.entry.beside = vec![path.clone()];
                        }
                        (None, Some(child)) => {
                            open.entry.beside.truncate(child.depth() + 1);
                            child.show_level(rows, by_keyboard);
                            open.entry.beside.push(path.clone());
                        }
                        (None, None) => {}
                    }
                    self.tell_menu_opens(named, &path);
                }
            }
        }
        self.app_menus.open = Some(open);
        self.place_and_draw_flyout();
    }

    /// As `refresh_app_menu`, for one of the app's own menus: it stays while its
    /// window is there, the setting is on and its menu bar can be used, looked
    /// at here since the bars follow a change only after this.
    pub(super) fn refresh_entry_menu(&mut self) {
        let style = self.settings.effective.look.start_style;
        let mut changed = None;
        if let Some(mut open) = self.app_menus.open.take() {
            if let (Named::App(named), true) = (open.subject, open.style == style)
                && self.menus_stand(named)
            {
                changed = self.renew_entry_rows(named, &mut open.entry);
            }
            self.app_menus.open = Some(open);
        }
        // Only once the menu is back is it known whose it is, and so its place.
        match changed {
            Some(true) => self.place_and_draw_flyout(),
            Some(false) => {}
            None => self.close_flyout(true),
        }
    }

    /// Bring the rows of the open menu and of the submenu beside it in line
    /// with what was read last. Returns whether they changed, or `None` once
    /// the menu cannot stay open.
    fn renew_entry_rows(&mut self, named: NamedWindow, open: &mut OpenEntry) -> Option<bool> {
        let rows = self.entry_rows(named, open)?;
        let depth = self.flyout.flyout.as_ref().and_then(|flyout| flyout.child()).map(|child| child.depth());
        open.beside.truncate(depth.map_or(0, |depth| depth + 1));
        let beside = match (depth, open.beside.last()) {
            (Some(depth), Some(path)) => {
                let entries = self.app_menus.reads.of(named).unwrap_or_default();
                let slow = self.app_menus.reads.is_slow(named, path);
                open.lines.rows(entries, path, (depth > 0, slow), self.catalog())
            }
            _ => None,
        };
        let flyout = self.flyout.flyout.as_mut()?;
        let mut changed = flyout.set_app_lines(open.lines.shown());
        if flyout.rows() != rows.as_slice() {
            flyout.renew_rows(rows);
            changed = true;
        }
        match (flyout.child_mut(), beside) {
            (Some(child), Some(rows)) if child.rows() != rows.as_slice() => {
                child.renew_rows(rows);
                changed = true;
            }
            (Some(_), None) => changed |= flyout.close_child(),
            _ => {}
        }
        Some(changed)
    }

    /// Close the menu, give the front back to the window of `named`, and send
    /// it `choice`; one a dialog holds shows its dialog instead, and says so.
    pub(super) fn choose_entry(&mut self, named: NamedWindow, choice: MenuChoice) {
        let window = named.window;
        if !self.menus_stand(named) {
            return self.close_flyout(true);
        }
        let held = window_menu_state(window).is_some_and(|state| state.held && !state.hung);
        // The choice itself ends the use of the menus.
        self.app_menus.used.begun &= held;
        match self.flyout.visible {
            true => {
                self.flyout.return_to = Some(window);
                self.close_flyout(true);
            }
            false => return_focus(window),
        }
        if held {
            return self.note_menu_not_chosen(named, MenuTrouble::Held);
        }
        self.ask_app_menus(MenuRequest::Choose { named, choice });
    }

    /// A line was not sent to its app: the run chip says why.
    pub(super) fn note_menu_not_chosen(&mut self, named: NamedWindow, trouble: MenuTrouble) {
        let name = self.arranged_name(named.window);
        let of_window = |key| Phrase::new(key).with_phrase("window", name.clone());
        let line = match trouble {
            MenuTrouble::Held => of_window(ACT_HELD_BY_DIALOG),
            MenuTrouble::Hung | MenuTrouble::Slow => Phrase::new(CAPTURE_HUNG),
            MenuTrouble::Gone => of_window(ENTRY_GONE),
            MenuTrouble::Refused => of_window(ENTRY_REFUSED),
            MenuTrouble::Behind => of_window(ENTRY_BEHIND),
        };
        self.say_on_chip(name, line);
        self.note_menu_trouble(named, trouble);
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    #[test]
    fn a_menu_read_again_is_placed_once_it_is_known_whose_it_is() {
        let source = include_str!("entry_choice.rs");
        let body = source.split("fn refresh_entry_menu").nth(1).and_then(|body| body.split("fn renew_entry_rows").next()).expect("the refresh");
        let place = |words: &str| body.find(words).expect(words);
        assert!(place("self.app_menus.open = Some(open)") < place("place_and_draw_flyout"));
        let renewing = source.split("fn renew_entry_rows").nth(1).and_then(|body| body.split("fn choose_entry").next()).expect("the rows");
        assert!(!renewing.contains("place_and_draw_flyout"));
    }

    #[test]
    fn a_line_is_sent_only_once_the_menu_closed_onto_its_window() {
        let source = include_str!("entry_choice.rs");
        let body = source.split("fn choose_entry").nth(1).expect("the choice");
        let place = |words: &str| body.find(words).expect(words);
        let steps = ["self.menus_stand(named)", "used.begun &= held", "return_to = Some(window)", "close_flyout(true);\n            }", "if held", "MenuRequest::Choose"];
        assert!(steps.map(place).is_sorted(), "{:?}", steps.map(place));
    }
}
