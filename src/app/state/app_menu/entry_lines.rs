//! The lines of a program's own menus as the rows of Hexway's: each one known
//! by its place, its command and its words, the ones on its way too, for as long as the menu is open, so
//! a row keeps its name when its menu is read again, and one that says another
//! thing by then is another row: a press under way never chooses it.

// -- Std Imports --
use std::rc::Rc;

// -- Crate Imports --
use crate::app::windows::app_menus::{LineKind, ShownLine, bar_words, entry_at, shown_lines, under};
use crate::locale::Catalog;
use crate::platform::{MenuChoice, MenuEntry};
use crate::ui::copy::{MENU_BACK, NOT_ANSWERING, NOTHING_HERE};
use crate::ui::{AppLine, FlyoutRow, MenuAction};

/// Every line shown since the menu opened, by the number its row names it by.
#[derive(Default)]
pub(super) struct EntryLines {
    known: Vec<MenuChoice>,
    shown: Rc<Vec<AppLine>>,
}

impl EntryLines {
    /// The line a row names, as the person saw it.
    pub(super) fn line(&self, line: u16) -> Option<&MenuChoice> {
        self.known.get(usize::from(line))
    }

    /// What the rows carry besides themselves.
    pub(super) fn shown(&self) -> &Rc<Vec<AppLine>> {
        &self.shown
    }

    /// The rows of the submenu at `path` of `entries`, or `None` once it is
    /// gone; one `within` another ends with the way back, and one the program is
    /// too `slow` to open says so under what was read before.
    pub(super) fn rows(&mut self, entries: &[MenuEntry], path: &[usize], (within, slow): (bool, bool), catalog: &Catalog) -> Option<Vec<FlyoutRow>> {
        entry_at(entries, path).filter(|entry| entry.submenu.is_some())?;
        let held = under(entries, path)?;
        let lines = shown_lines(held);
        let on_the_way = (1..=path.len()).filter_map(|depth| entry_at(entries, &path[..depth]));
        let parents: Vec<String> = on_the_way.map(|entry| entry.words.clone()).collect();
        let mut rows: Vec<FlyoutRow> = lines.into_iter().map(|line| self.row(held, (path, &parents), line)).collect();
        let said = if slow { Some(NOT_ANSWERING) } else { rows.is_empty().then_some(NOTHING_HERE) };
        rows.extend(said.map(|key| FlyoutRow::Note { text: catalog.text(key).to_owned() }));
        if within {
            let label = catalog.text(MENU_BACK).to_owned();
            rows.push(FlyoutRow::Action { action: MenuAction::LevelBack, label, note: None, separated: true, confirm: None, access: None });
        }
        Some(rows)
    }

    /// The rows of the double arrow's menu: the entries of the menu bar past
    /// the first `shown` of the ones a bar shows.
    pub(super) fn rest_rows(&mut self, entries: &[MenuEntry], shown: usize) -> Vec<FlyoutRow> {
        let folded: Vec<usize> = bar_words(entries).into_iter().skip(shown).map(|(place, _)| place).collect();
        let lines = shown_lines(entries).into_iter().filter(|line| folded.contains(&line.place));
        lines.map(|line| self.row(entries, (&[], &[]), ShownLine { separated: false, ..line })).collect()
    }

    fn row(&mut self, held: &[MenuEntry], (path, parents): (&[usize], &[String]), line: ShownLine) -> FlyoutRow {
        let entry = &held[line.place];
        let path = path.iter().copied().chain([line.place]).collect();
        let choice = MenuChoice { path, parents: parents.to_vec(), command: entry.command, words: entry.words.clone() };
        let at = self.known.iter().position(|known| *known == choice).unwrap_or(self.known.len());
        let carried = AppLine { shortcut: line.shortcut, ticked: line.ticked };
        let shown = Rc::make_mut(&mut self.shown);
        match shown.get_mut(at) {
            Some(shown) => *shown = carried,
            None => {
                self.known.push(choice);
                shown.push(carried);
            }
        }
        let named = u16::try_from(at).unwrap_or(u16::MAX);
        FlyoutRow::Action {
            action: if line.kind == LineKind::Submenu { MenuAction::AppSubmenu(named) } else { MenuAction::AppLine(named) },
            label: line.label,
            note: line.disabled.then(String::new),
            separated: line.separated,
            confirm: None,
            access: line.access,
        }
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{EntryLines, FlyoutRow, MenuAction, MenuEntry};
    use crate::locale::Catalog;

    fn entry(words: &str, command: u32) -> MenuEntry {
        MenuEntry { words: words.to_owned(), command, ..MenuEntry::default() }
    }

    fn menu(words: &str, children: Vec<MenuEntry>) -> MenuEntry {
        MenuEntry { submenu: Some(1), children, ..entry(words, 0) }
    }

    fn actions(rows: &[FlyoutRow]) -> Vec<MenuAction> {
        rows.iter().filter_map(|row| if let FlyoutRow::Action { action, .. } = row { Some(*action) } else { None }).collect()
    }

    fn entries() -> Vec<MenuEntry> {
        let recent = menu("Recent", vec![entry("One", 5)]);
        let ticked = MenuEntry { ticked: true, ..entry("&Wrap\tAlt+Z", 6) };
        vec![menu("File", vec![entry("Open", 4), recent, ticked]), menu("Edit", Vec::new()), menu("Help", vec![entry("About", 7)])]
    }

    #[test]
    fn a_line_keeps_its_name_when_read_again_and_another_in_its_place_gets_its_own() {
        let (mut lines, english) = (EntryLines::default(), Catalog::english());
        let rows = lines.rows(&entries(), &[0], (false, false), english).expect("a menu");
        assert_eq!(actions(&rows), [MenuAction::AppLine(0), MenuAction::AppSubmenu(1), MenuAction::AppLine(2)]);
        assert!(lines.shown()[2].ticked && lines.shown()[2].shortcut.as_deref() == Some("Alt+Z"));
        let deeper = lines.rows(&entries(), &[0, 1], (true, false), english).expect("a menu");
        assert_eq!(actions(&deeper), [MenuAction::AppLine(3), MenuAction::LevelBack]);
        assert!(lines.line(3).is_some_and(|line| line.parents == ["File", "Recent"]) && lines.line(0).is_some_and(|line| line.parents == ["File"]));
        let mut fresh = entries();
        fresh[0].children[0] = entry("New", 3);
        fresh[0].children[2].ticked = false;
        let rows = lines.rows(&fresh, &[0], (false, false), english).expect("a menu");
        assert_eq!(actions(&rows), [MenuAction::AppLine(4), MenuAction::AppSubmenu(1), MenuAction::AppLine(2)]);
        assert!(lines.line(4).is_some_and(|line| line.words == "New" && line.command == 3 && line.path == [0, 0]));
        assert!(lines.line(0).is_some_and(|line| line.words == "Open"), "what a press on the old row meant");
        assert!(!lines.shown()[2].ticked && lines.line(9).is_none());
    }

    #[test]
    fn an_empty_menu_says_so_and_a_place_that_opens_nothing_has_no_rows() {
        let (mut lines, english) = (EntryLines::default(), Catalog::english());
        let rows = lines.rows(&entries(), &[1], (false, false), english).expect("a menu");
        assert!(matches!(&rows[..], [FlyoutRow::Note { text }] if text == "Nothing here"));
        assert!(lines.rows(&entries(), &[0, 0], (false, false), english).is_none() && lines.rows(&entries(), &[8], (false, false), english).is_none());
    }

    #[test]
    fn a_submenu_that_did_not_answer_keeps_its_lines_and_says_so() {
        let (mut lines, english) = (EntryLines::default(), Catalog::english());
        let rows = lines.rows(&entries(), &[0], (false, true), english).expect("a menu");
        assert_eq!(actions(&rows).len(), 3);
        assert!(matches!(rows.last(), Some(FlyoutRow::Note { text }) if text == "Not answering"));
        let empty = lines.rows(&entries(), &[1], (true, true), english).expect("a menu");
        assert!(matches!(&empty[..], [FlyoutRow::Note { text }, FlyoutRow::Action { action: MenuAction::LevelBack, .. }] if text == "Not answering"));
    }

    #[test]
    fn the_double_arrow_holds_the_entries_the_bar_does_not_show() {
        let mut lines = EntryLines::default();
        let rows = lines.rest_rows(&entries(), 1);
        assert_eq!(actions(&rows), [MenuAction::AppSubmenu(0), MenuAction::AppSubmenu(1)]);
        assert_eq!(lines.line(1).map(|line| line.path.clone()), Some(vec![2]));
    }
}
