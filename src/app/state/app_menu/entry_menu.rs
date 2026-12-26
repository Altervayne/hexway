//! The menus of the app's own entries in a top bar: each opens under its
//! entry with its ticks and disabled lines as the app has them now, or from
//! what was read last while the app is asked (`entry_use`). The
//! pointer sliding along the bar and the left and right keys go from one menu
//! to the next. What its lines do is in `entry_choice`.

// -- Crate Imports --
use super::super::AppState;
use super::entry_lines::EntryLines;
use super::menu_worker::MenuRequest;
use super::open_menu::AppMenuPress;
use super::NamedWindow;
use crate::app::windows::app_menus::bar_words;
use crate::platform::{MenuEntry, MenuStep, WindowHandle};
use crate::ui::{AppMenuPart, FlyoutKey, FlyoutRow, MenuWalk};

/// What an open menu of an app's own entries knows of itself.
#[derive(Default)]
pub(super) struct OpenEntry {
    pub(super) lines: EntryLines,
    /// The entry it hangs from, by its place in the app's menu bar and what it
    /// says; none for the double arrow's.
    from: Option<MenuStep>,
    /// How many entries the bar shows, before the double arrow's.
    shown: usize,
    /// The submenu beside it, then each level gone into in its place.
    pub(super) beside: Vec<Vec<usize>>,
}

impl OpenEntry {
    /// Where the entry is in the app's menus.
    pub(super) fn path(&self) -> Vec<usize> {
        self.from.iter().map(|(place, _)| *place).collect()
    }
}

/// The part whose menu is beside the one of `open`, round at both ends: the
/// name, then the parts `shown` after it, those that `opens` a menu.
fn stop_beside(shown: Vec<AppMenuPart>, open: AppMenuPart, walk: MenuWalk, opens: impl Fn(AppMenuPart) -> bool) -> Option<AppMenuPart> {
    let stops: Vec<_> = [AppMenuPart::Name].into_iter().chain(shown).filter(|part| opens(*part)).collect();
    let at = stops.iter().position(|part| *part == open)?;
    let next = match walk {
        MenuWalk::Next => (at + 1) % stops.len(),
        MenuWalk::Previous => (at + stops.len() - 1) % stops.len(),
    };
    Some(stops[next]).filter(|part| *part != open)
}

impl AppState {
    /// The part of the app whose menu is open on `bar`.
    pub(super) fn open_part(&self, bar: WindowHandle) -> Option<AppMenuPart> {
        self.app_menus.open.as_ref().filter(|_| self.app_menu_open(bar)).map(|open| open.part)
    }

    /// Whether one of an app's own menus is open.
    pub(in crate::app::state) fn entry_menu_open(&self) -> bool {
        let part = self.flyout.opened_for.and_then(|(bar, _)| self.open_part(bar));
        part.is_some_and(|part| part != AppMenuPart::Name)
    }

    /// Whether the double arrow's menu is open.
    pub(in crate::app::state) fn rest_menu_open(&self) -> bool {
        self.flyout.opened_for.and_then(|(bar, _)| self.open_part(bar)) == Some(AppMenuPart::Rest)
    }

    /// The window `bar` names and the entries read of its menu bar.
    fn entries_on(&self, bar: WindowHandle) -> Option<(NamedWindow, &[MenuEntry])> {
        let named = self.named_app(bar)?;
        Some((named, self.app_menus.reads.of(named)?))
    }

    /// What the menu of `part` on `bar` starts from, and the entry itself.
    pub(super) fn entry_of_part(&self, bar: WindowHandle, part: AppMenuPart) -> Option<(NamedWindow, OpenEntry, Option<&MenuEntry>)> {
        let (named, entries) = self.entries_on(bar)?;
        let instance = self.bars.iter().find(|instance| instance.handle == bar)?;
        let shown = instance.bar.app_entries_shown().iter().filter(|part| matches!(part, AppMenuPart::Entry(_))).count();
        let place = match part {
            AppMenuPart::Entry(slot) => Some(bar_words(entries).get(usize::from(slot))?.0),
            _ => None,
        };
        let entry = place.and_then(|place| entries.get(place));
        let from = place.zip(entry.map(|entry| entry.words.clone()));
        Some((named, OpenEntry { from, shown, ..OpenEntry::default() }, entry))
    }

    /// Whether `part` on `bar` opens a menu beside the app's others: no command
    /// of the menu bar does, nor the name while the app has no menus to show.
    pub(super) fn opens_a_menu(&self, bar: WindowHandle, part: AppMenuPart) -> bool {
        self.entry_of_part(bar, part).is_some_and(|(_, _, entry)| entry.is_none_or(|entry| entry.submenu.is_some()))
    }

    /// The rows of the menu `open` shows of `named`, or `None` once its entry
    /// is gone or another.
    pub(super) fn entry_rows(&self, named: NamedWindow, open: &mut OpenEntry) -> Option<Vec<FlyoutRow>> {
        let entries = self.app_menus.reads.of(named)?;
        match &open.from {
            Some((place, words)) => {
                entries.get(*place).filter(|entry| entry.words == *words)?;
                let slow = self.app_menus.reads.is_slow(named, &[*place]);
                open.lines.rows(entries, &[*place], (false, slow), self.catalog())
            }
            None => Some(open.lines.rest_rows(entries, open.shown)).filter(|rows| !rows.is_empty()),
        }
    }

    /// A press on an entry, or on the double arrow, of `bar`: its menu opens
    /// once the program said what its menus hold, or at once from what was read
    /// last when it cannot be asked. A command of the menu bar waits for the
    /// release.
    pub(super) fn open_entry_menu(&mut self, bar: WindowHandle, press: AppMenuPress) {
        let Some((named, open, entry)) = self.entry_of_part(bar, press.part) else {
            return;
        };
        if entry.is_some_and(|entry| entry.submenu.is_none()) {
            return;
        }
        let first = open.from.map(|(place, _)| place);
        if !self.begin_menu_use(bar, press, (named, first)) {
            self.show_entry_of(bar, press, false);
        }
    }

    /// Show the menu of the part `press` names on `bar`, in place of the one open.
    pub(super) fn show_part_of(&mut self, bar: WindowHandle, press: AppMenuPress, by_keyboard: bool) {
        match press.part {
            AppMenuPart::Name => self.show_name_menu(bar, press, by_keyboard),
            _ => self.show_entry_of(bar, press, by_keyboard),
        }
    }

    /// Show the menu of an entry, or of the double arrow, on `bar`; opened
    /// `by_keyboard`, its first row is marked.
    fn show_entry_of(&mut self, bar: WindowHandle, press: AppMenuPress, by_keyboard: bool) {
        let Some((named, mut open, _)) = self.entry_of_part(bar, press.part) else {
            return;
        };
        let Some(rows) = self.entry_rows(named, &mut open) else {
            return;
        };
        let path = open.path();
        self.show_entry_menu((bar, press), named, (rows, open, by_keyboard));
        if self.entry_menu_open() && !path.is_empty() {
            self.tell_menu_opens(named, &path);
        }
    }

    /// The program hears that the submenu at `path` opens, and answers with
    /// what it holds now, unless it did before the menu took the front.
    pub(super) fn tell_menu_opens(&mut self, named: NamedWindow, path: &[usize]) {
        if self.app_menus.used.knows(path) {
            return;
        }
        self.app_menus.used.begun = true;
        let way = self.app_menus.reads.way(named, path);
        self.ask_app_menus(MenuRequest::Open { named, way });
    }

    /// The pointer came to another part of the app on `bar` while one of its
    /// menus is open there, or waits to: the menu of that part takes its place.
    pub(in crate::app::state) fn slide_app_menu(&mut self, bar: WindowHandle, before: Option<AppMenuPart>) {
        let waiting = self.app_menus.used.waiting_on(bar);
        let Some(open) = self.open_part(bar).or(waiting) else {
            return;
        };
        let hovered = self.bar_for(bar).and_then(|instance| instance.bar.hovered_app_part());
        let onto = hovered.filter(|part| hovered != before && *part != open);
        if let Some(part) = onto.filter(|part| self.opens_a_menu(bar, *part)) {
            if waiting.is_some() {
                return self.app_menus.used.move_to(part);
            }
            let press = AppMenuPress { part, return_to: self.flyout.return_to };
            self.show_part_of(bar, press, false);
        }
    }

    /// Left or Right in one of the app's menus, its name's included: the one
    /// beside it opens. Returns whether the key was that; the name's menu
    /// alone, with no other beside it, leaves the key to its rows.
    pub(in crate::app::state) fn walk_app_menu(&mut self, key: FlyoutKey) -> bool {
        let walk = self.flyout.flyout.as_ref().and_then(|flyout| flyout.walk_of(key));
        let (Some(walk), Some((bar, _))) = (walk, self.flyout.opened_for) else {
            return false;
        };
        let Some(open) = self.open_part(bar) else {
            return false;
        };
        let shown = self.bar_for(bar).map(|instance| instance.bar.app_entries_shown()).unwrap_or_default();
        let Some(part) = stop_beside(shown, open, walk, |part| self.opens_a_menu(bar, part)) else {
            return open != AppMenuPart::Name;
        };
        self.show_part_of(bar, AppMenuPress { part, return_to: self.flyout.return_to }, true);
        true
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{AppMenuPart, MenuWalk, stop_beside};

    const NAME: AppMenuPart = AppMenuPart::Name;
    const REST: AppMenuPart = AppMenuPart::Rest;

    fn entry(slot: u8) -> AppMenuPart {
        AppMenuPart::Entry(slot)
    }

    /// Every stop from the name on until the name comes again.
    fn round(shown: &[AppMenuPart], walk: MenuWalk, opens: impl Fn(AppMenuPart) -> bool) -> Vec<AppMenuPart> {
        let next = |open: &AppMenuPart| stop_beside(shown.to_vec(), *open, walk, &opens).filter(|part| *part != NAME);
        std::iter::successors(Some(NAME), next).collect()
    }

    #[test]
    fn the_keys_go_round_the_name_and_every_menu_at_both_ends() {
        let all = [entry(0), entry(1), entry(2)];
        assert_eq!(round(&all, MenuWalk::Next, |_| true), [NAME, entry(0), entry(1), entry(2)]);
        assert_eq!(round(&all, MenuWalk::Previous, |_| true), [NAME, entry(2), entry(1), entry(0)]);
        assert_eq!(stop_beside(all.to_vec(), entry(2), MenuWalk::Next, |_| true), Some(NAME));
        assert_eq!(stop_beside(all.to_vec(), entry(0), MenuWalk::Previous, |_| true), Some(NAME));
    }

    #[test]
    fn the_double_arrow_is_the_last_stop_and_a_command_is_none() {
        let folded = [entry(0), entry(1), REST];
        assert_eq!(round(&folded, MenuWalk::Next, |_| true), [NAME, entry(0), entry(1), REST]);
        assert_eq!(round(&folded, MenuWalk::Previous, |part| part != entry(0)), [NAME, REST, entry(1)]);
        assert_eq!(stop_beside(folded.to_vec(), REST, MenuWalk::Next, |_| true), Some(NAME));
    }

    #[test]
    fn a_name_with_no_menus_beside_it_goes_nowhere() {
        for walk in [MenuWalk::Next, MenuWalk::Previous] {
            assert_eq!(stop_beside(Vec::new(), NAME, walk, |_| false), None);
            assert_eq!(stop_beside(vec![entry(0)], NAME, walk, |part| part == NAME), None, "commands alone");
        }
    }
}
