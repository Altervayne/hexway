//! The menu bars the top bars show: read while the setting is on, for the
//! window in front and only when a top bar names it, once each time it comes
//! to the front, never by a timer. An answer for a window no longer in front
//! is dropped. One too busy to open a submenu keeps what was read, that submenu
//! saying so. A window Windows calls hung, or that refuses, loses its menus
//! until another window was in front, and its name opens the window's menu as
//! any other's.

// -- Crate Imports --
use super::super::AppState;
use super::menu_worker::{MenuKey, MenuRequest};
use super::{Named, NamedWindow};
use crate::app::windows::app_menus::bar_words;
use crate::platform::{MenuEntry, MenuHeld, MenuStep, MenuTrouble};

impl AppState {
    /// The words of the menu bar of what a bar names.
    pub(super) fn menu_words_of(&self, named: Option<Named>) -> Vec<String> {
        let entries = match named {
            Some(Named::App(named)) if self.settings.effective.dock.app_menus => self.app_menus.reads.of(named),
            _ => None,
        };
        bar_words(entries.unwrap_or_default()).into_iter().map(|(_, words)| words).collect()
    }

    /// Ask for the menu bar of the window in front when a top bar names it and
    /// it was not asked for since it came there; a menu that closed is told so.
    pub(super) fn follow_menu_reads(&mut self) {
        let on = self.settings.effective.dock.app_menus;
        if let Some(front) = self.windows.model.active().map(NamedWindow::of) {
            self.app_menus.reads.forgive(front);
            self.app_menus.used.hear_front(front);
        }
        let menus = &mut self.app_menus;
        menus.reads.keep(|named| on && menus.named.iter().any(|(_, shown)| *shown == Named::App(named)));
        let front = self.windows.model.active().filter(|_| on).map(|entry| MenuKey { named: NamedWindow::of(entry), front: entry.last_active });
        let shown = |key: &MenuKey| self.app_menus.named.iter().any(|(_, named)| *named == Named::App(key.named));
        if let Some(key) = front.filter(shown).filter(|key| self.app_menus.reads.ask(*key)) {
            self.ask_app_menus(MenuRequest::Read(key));
        }
        // The setting went off or the window went: its open menu goes with them.
        let open = self.flyout.opened_for.and_then(|(bar, _)| self.open_part(bar));
        let subject = self.app_menus.open.as_ref().filter(|_| open.is_some()).map(|open| open.subject);
        let stands = matches!(subject, Some(Named::App(named)) if self.menus_stand(named));
        if self.entry_menu_open() && !stands {
            self.close_flyout(true);
        }
        // The name's menu is a stop among the others: the use goes on in it.
        if stands || self.app_menus.used.is_waiting() {
            return;
        }
        let begun = self.app_menus.used.begun;
        self.app_menus.used.end();
        if begun {
            self.ask_app_menus(MenuRequest::End);
        }
    }

    /// The menu bar asked for under `key` was read.
    pub(super) fn note_menu_bar(&mut self, key: MenuKey, entries: Option<Vec<MenuEntry>>) {
        let in_front = self.windows.model.active().is_none_or(|entry| NamedWindow::of(entry) == key.named);
        if in_front && self.app_menus.reads.answer(key, entries) {
            self.after_menu_change();
        }
    }

    /// The submenu at the end of `way` opened and was read, or did not open. An
    /// answer about an entry that says something else by now is dropped.
    pub(super) fn note_menu_opened(&mut self, named: NamedWindow, way: &[MenuStep], held: MenuHeld) {
        let path: Vec<usize> = way.iter().map(|(place, _)| *place).collect();
        if self.app_menus.reads.way(named, &path) != way {
            return;
        }
        match held {
            Ok(fresh) => {
                if self.app_menus.reads.renew(named, &path, fresh) {
                    self.after_menu_change();
                }
            }
            Err(MenuTrouble::Slow) => {
                self.app_menus.reads.set_slow(named, &path);
                self.after_menu_change();
            }
            Err(trouble) => self.note_menu_trouble(named, trouble),
        }
    }

    /// The menus of `named` failed: one that hangs or refuses is left alone,
    /// and one that is another by now is read afresh.
    pub(super) fn note_menu_trouble(&mut self, named: NamedWindow, trouble: MenuTrouble) {
        match trouble {
            MenuTrouble::Hung | MenuTrouble::Refused => {
                self.app_menus.reads.lose(named);
                self.after_menu_change();
            }
            MenuTrouble::Gone => {
                self.app_menus.used.end();
                if let Some(key) = self.app_menus.reads.key_of(named) {
                    self.ask_app_menus(MenuRequest::Read(key));
                }
            }
            MenuTrouble::Held | MenuTrouble::Slow | MenuTrouble::Behind => {}
        }
    }

    /// What was read of a menu bar changed: the bars follow, and what is open.
    fn after_menu_change(&mut self) {
        self.sync_app_names();
        if self.entry_menu_open() {
            self.refresh_app_menu();
        }
    }
}
