//! A menu as a tree of plain data, and how it is read from whatever holds it,
//! within a depth, a count and a time. Pure: Windows' menus are one source,
//! made-up ones another.

/// No menu goes deeper or holds more than this; one that says so is cut.
const DEEPEST: usize = 6;
const MOST: usize = 2000;

/// One entry of a menu, as its program wrote it.
#[derive(Clone, Default, PartialEq, Eq)]
pub struct MenuEntry {
    /// Its words, `&` marks, shortcut and all.
    pub words: String,
    pub separator: bool,
    /// Its program draws it: what words it has are not what it shows.
    pub owner_drawn: bool,
    pub ticked: bool,
    pub disabled: bool,
    pub command: u32,
    /// The submenu it opens, by its handle bits.
    pub submenu: Option<isize>,
    /// What that submenu holds, each entry at its own place.
    pub children: Vec<MenuEntry>,
}

/// What holds menus.
pub(super) trait Menus {
    fn count(&self, menu: isize) -> Option<usize>;
    /// The entry at `place`, nothing under it.
    fn entry(&self, menu: isize, place: usize) -> Option<MenuEntry>;
}

/// Read `menu` and everything under it, until `over` says the time is up:
/// its entries, and whether something was left out.
pub(super) fn read(source: &impl Menus, menu: isize, over: &dyn Fn() -> bool) -> (Vec<MenuEntry>, bool) {
    let mut reading = Reading { source, over, left: MOST, cut: false };
    let entries = reading.menu(menu, 1);
    (entries, reading.cut)
}

struct Reading<'read, Source> {
    source: &'read Source,
    over: &'read dyn Fn() -> bool,
    left: usize,
    cut: bool,
}

impl<Source: Menus> Reading<'_, Source> {
    fn menu(&mut self, menu: isize, depth: usize) -> Vec<MenuEntry> {
        let mut entries = Vec::new();
        for place in 0..self.source.count(menu).unwrap_or(0) {
            if self.left == 0 || (self.over)() {
                self.cut = true;
                break;
            }
            self.left -= 1;
            // One that went while the menu is read keeps its place, empty, so
            // the ones after it keep theirs.
            let mut entry = self.source.entry(menu, place).unwrap_or_default();
            match entry.submenu {
                Some(_) if depth == DEEPEST => self.cut = true,
                Some(submenu) => entry.children = self.menu(submenu, depth + 1),
                None => {}
            }
            entries.push(entry);
        }
        entries
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{DEEPEST, MOST, MenuEntry, Menus, read};
    use std::cell::Cell;
    use std::collections::HashMap;

    /// Menus by their number; a `None` entry went while it was read.
    #[derive(Default)]
    struct Made(HashMap<isize, Vec<Option<MenuEntry>>>);

    impl Menus for Made {
        fn count(&self, menu: isize) -> Option<usize> {
            self.0.get(&menu).map(Vec::len)
        }

        fn entry(&self, menu: isize, place: usize) -> Option<MenuEntry> {
            self.0.get(&menu)?.get(place)?.clone()
        }
    }

    fn worded(words: &str) -> Option<MenuEntry> {
        Some(MenuEntry { words: words.to_owned(), ..MenuEntry::default() })
    }

    fn opening(words: &str, submenu: isize) -> Option<MenuEntry> {
        Some(MenuEntry { submenu: Some(submenu), ..worded(words).expect("made") })
    }

    #[test]
    fn a_menu_is_read_with_all_under_it_and_each_entry_keeps_its_place() {
        let made = Made(HashMap::from([(1, vec![opening("File", 2), None, worded("Help")]), (2, vec![worded("Open"), opening("Recent", 9)])]));
        let (entries, cut) = read(&made, 1, &|| false);
        assert!(!cut);
        assert_eq!(entries.iter().map(|entry| entry.words.as_str()).collect::<Vec<_>>(), ["File", "", "Help"]);
        assert_eq!(entries[0].children.len(), 2);
        assert!(entries[0].children[1].children.is_empty(), "a submenu that is gone holds nothing");
        assert_eq!(read(&made, 7, &|| false).0.len(), 0);
    }

    #[test]
    fn a_menu_in_itself_ends_at_the_deepest_level_and_says_it_was_cut() {
        let made = Made(HashMap::from([(1, vec![opening("Again", 1)])]));
        let (mut entries, cut) = read(&made, 1, &|| false);
        assert!(cut);
        let mut depth = 0;
        while let Some(entry) = entries.pop() {
            (depth, entries) = (depth + 1, entry.children);
        }
        assert_eq!(depth, DEEPEST);
    }

    #[test]
    fn a_menu_of_too_many_entries_or_too_slow_a_one_is_cut() {
        let made = Made(HashMap::from([(1, vec![worded("One"); MOST + 5]), (2, vec![worded("One"); MOST])]));
        let (entries, cut) = read(&made, 1, &|| false);
        assert_eq!((entries.len(), cut), (MOST, true));
        assert!(!read(&made, 2, &|| false).1);
        let asked = Cell::new(0);
        let over = || {
            asked.set(asked.get() + 1);
            asked.get() > 3
        };
        let (entries, cut) = read(&made, 2, &over);
        assert_eq!((entries.len(), cut), (3, true));
    }
}
