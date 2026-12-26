//! How the use of an app's menus begins. A program asks which part of it has
//! the keyboard to dim what cannot be done there, and finds none once a menu
//! of Hexway's took it: so a press asks the program for every submenu of its
//! menu bar first, while its window still has the front, and the menu opens
//! with the answer. An entry of the menu bar that is a command itself runs as
//! the pointer lets go of it, once for a double click.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::super::AppState;
use super::menu_worker::MenuRequest;
use super::open_menu::AppMenuPress;
use super::{Named, NamedWindow};
use crate::platform::{Foreground, MenuChoice, MenuHeld, MenuTrouble, WindowHandle, button_presses, double_click_time, foreground};
use crate::ui::AppMenuPart;

impl AppState {
    /// A press on a part of the app on `bar`: its menu opens. That of the name
    /// waits as an entry's does, so the ones beside it are as the app has them,
    /// and opens at once when the app has none.
    pub(in crate::app::state) fn open_app_menu(&mut self, bar: WindowHandle, press: AppMenuPress) {
        if press.part != AppMenuPart::Name {
            return self.open_entry_menu(bar, press);
        }
        let named = self.named_app(bar).filter(|named| !self.app_menus.reads.tops(*named, None).is_empty());
        if !named.is_some_and(|named| self.begin_menu_use(bar, press, (named, None))) {
            self.show_name_menu(bar, press, false);
        }
    }

    /// The person pressed elsewhere or the screen locked: a menu still waiting
    /// for its program does not open.
    pub(in crate::app::state) fn forget_waiting_menu(&mut self) {
        self.app_menus.used.forget();
    }

    /// The left button was let go on `bar` while a menu waits: over another
    /// part of the app that one opens, off them none does.
    pub(in crate::app::state) fn release_waiting_menu(&mut self, bar: WindowHandle) {
        if self.app_menus.used.waiting_on(bar).is_none() {
            return;
        }
        let over = self.bar_for(bar).and_then(|instance| instance.bar.hovered_app_part());
        if let Some(part) = over.filter(|part| self.opens_a_menu(bar, *part)) {
            self.app_menus.used.move_to(part);
        }
        self.app_menus.used.let_go(bar, over);
    }

    /// Ask the program of `named` for its submenus, that of `first` before the
    /// others, while its window has the front; the menu `press` asks for opens
    /// with the answer. Returns whether it was asked.
    pub(super) fn begin_menu_use(&mut self, bar: WindowHandle, press: AppMenuPress, (named, first): (NamedWindow, Option<usize>)) -> bool {
        if !has_front(named) {
            return false;
        }
        let tops = self.app_menus.reads.tops(named, first);
        let turn = self.app_menus.used.next_turn();
        if !self.ask_app_menus(MenuRequest::Begin { named, turn, tops }) {
            return false;
        }
        self.app_menus.used.wait(bar, press, (named, button_presses()));
        true
    }

    /// The program answered with what its submenus hold, which is kept whether
    /// or not a menu still waits for it: the one that does opens, while its
    /// window is in front.
    pub(super) fn note_menus_begun(&mut self, (named, turn): (NamedWindow, u64), held: Result<Vec<(usize, MenuHeld)>, MenuTrouble>) {
        let waited = self.app_menus.used.answered(turn, button_presses());
        let trouble = match held {
            Ok(menus) => {
                self.keep_menus(named, menus, waited.is_some());
                None
            }
            // It opens with what was read last; choosing says what is wrong.
            Err(MenuTrouble::Slow | MenuTrouble::Held | MenuTrouble::Behind) => None,
            Err(trouble) => Some(trouble),
        };
        if let Some(trouble) = trouble {
            self.note_menu_trouble(named, trouble);
        }
        // The name's menu is Hexway's own: it opens whatever the program said.
        let opens = waited.filter(|waiting| trouble.is_none() || waiting.press.part == AppMenuPart::Name);
        if let Some(waiting) = opens.filter(|_| has_front(named)) {
            self.show_part_of(waiting.bar, waiting.press, false);
        }
        // One that did not open ends the use here.
        self.follow_menu_reads();
    }

    /// Keep what the submenus of `named` held as they opened; `for_menu`, the
    /// menu about to open need not ask for them again.
    fn keep_menus(&mut self, named: NamedWindow, menus: Vec<(usize, MenuHeld)>, for_menu: bool) {
        for (place, held) in menus {
            match held {
                Ok(fresh) => {
                    self.app_menus.reads.renew(named, &[place], fresh);
                    if for_menu {
                        self.app_menus.used.ahead.push(place);
                    }
                }
                Err(_) => self.app_menus.reads.set_slow(named, &[place]),
            }
        }
    }

    /// The pointer let go of `part` on `bar`, where it was pressed: an entry
    /// that is a command of the menu bar itself runs.
    pub(in crate::app::state) fn run_bar_command(&mut self, bar: WindowHandle, part: AppMenuPart) {
        let Some((named, open, Some(entry))) = self.entry_of_part(bar, part) else {
            return;
        };
        if entry.submenu.is_some() {
            return;
        }
        let choice = MenuChoice { path: open.path(), parents: Vec::new(), command: entry.command, words: entry.words.clone() };
        if self.app_menus.used.runs(part, Instant::now(), double_click_time()) {
            self.choose_entry(named, choice);
        }
    }

    /// Whether the menus of `named` can be used: its window is the one a bar
    /// named and still listed, and the setting is on.
    pub(super) fn menus_stand(&self, named: NamedWindow) -> bool {
        let entry = self.windows.model.entry_of(named.window);
        let listed = entry.is_some_and(|entry| entry.generation == named.generation && entry.is_listed());
        self.settings.effective.dock.app_menus && listed && named.window.is_alive()
    }

    /// The window a bar names, when it is another program's.
    pub(super) fn named_app(&self, bar: WindowHandle) -> Option<NamedWindow> {
        match self.app_menus.named.iter().find(|(on, _)| *on == bar)?.1 {
            Named::App(named) => Some(named),
            Named::Own(_) => None,
        }
    }
}

/// Whether the window of `named` itself is in front.
fn has_front(named: NamedWindow) -> bool {
    matches!(foreground(), Foreground::Window(bits) if bits == named.window.bits())
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    /// Whether `words` stand in `source` after `start`, in their order.
    fn in_order(source: &str, start: &str, words: &[&str]) -> bool {
        let mut rest = source.split_once(start).expect(start).1;
        words.iter().all(|word| rest.split_once(word).inspect(|(_, after)| rest = after).is_some())
    }

    #[test]
    fn every_press_on_a_bar_a_release_and_a_lock_reach_the_menu_that_waits() {
        let pointer = include_str!("../pointer_input.rs");
        assert!(in_order(pointer, "fn on_bar_mouse_input", &["MouseEvent::Pressed", "self.forget_waiting_menu();", "self.on_bar_other_button", "self.release_waiting_menu(window);", "state.open_app_menu"]));
        let lock = include_str!("../tick_work.rs").split_once("SystemEvent::SessionLocked |").expect("the lock").1;
        assert!(lock.split_once('}').is_some_and(|(arm, _)| arm.contains("self.forget_waiting_menu();")));
        assert!(in_order(include_str!("menu_follow.rs"), "fn follow_menu_reads", &["model.active()", "used.hear_front(front);", "used.is_waiting()"]));
    }

    #[test]
    fn an_answer_nothing_waits_for_is_kept_and_ends_the_use() {
        let source = include_str!("entry_use.rs").split("#[cfg(test)]").next().expect("the code");
        assert!(in_order(source, "fn note_menus_begun", &["used.answered(", "self.keep_menus(", "self.note_menu_trouble(", "self.show_part_of(", "self.follow_menu_reads();"]));
        let body = source.split_once("fn note_menus_begun").and_then(|(_, body)| body.split_once("fn keep_menus")).expect("the answer").0;
        assert!(!body.contains("return"), "whatever it says, the use is looked at after");
    }
}
