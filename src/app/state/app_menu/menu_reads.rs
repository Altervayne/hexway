//! The menu bars read of the windows the top bars name, one for each: what each
//! was read for, the submenus that did not answer, and the windows that hung or
//! refused, which are left alone until another window was in front.

// -- Crate Imports --
use super::NamedWindow;
use super::menu_worker::MenuKey;
use crate::app::windows::app_menus::{entry_at, renew};
use crate::platform::{MenuEntry, MenuStep};

/// The menu bars read last, one for each window a top bar names.
#[derive(Default)]
pub(super) struct MenuReads {
    read: Vec<ReadBar>,
    /// The windows that hung or refused, until another one was in front.
    lost: Vec<NamedWindow>,
}

struct ReadBar {
    /// The window, and which coming to the front it was asked for.
    key: MenuKey,
    entries: Option<Vec<MenuEntry>>,
    /// The submenus that did not answer when they last opened.
    slow: Vec<Vec<usize>>,
}

impl MenuReads {
    /// The menu bar of `named`, once it is read and while it can be shown.
    pub(super) fn of(&self, named: NamedWindow) -> Option<&[MenuEntry]> {
        self.read.iter().find(|read| read.key.named == named)?.entries.as_deref()
    }

    /// Whether the submenu at `path` did not answer when it last opened.
    pub(super) fn is_slow(&self, named: NamedWindow, path: &[usize]) -> bool {
        self.read.iter().any(|read| read.key.named == named && read.slow.iter().any(|slow| slow == path))
    }

    pub(super) fn set_slow(&mut self, named: NamedWindow, path: &[usize]) {
        if let Some(read) = self.read.iter_mut().find(|read| read.key.named == named).filter(|read| !read.slow.iter().any(|slow| slow == path)) {
            read.slow.push(path.to_vec());
        }
    }

    /// The way to the submenu at `path`, with what each entry on it says.
    pub(super) fn way(&self, named: NamedWindow, path: &[usize]) -> Vec<MenuStep> {
        let entries = self.of(named).unwrap_or_default();
        let step = |depth: usize| Some((path[depth], entry_at(entries, &path[..=depth])?.words.clone()));
        (0..path.len()).map_while(step).collect()
    }

    /// The submenus of the menu bar of `named`, that of `first` before the
    /// others.
    pub(super) fn tops(&self, named: NamedWindow, first: Option<usize>) -> Vec<MenuStep> {
        let entries = self.of(named).unwrap_or_default().iter().enumerate();
        let mut tops: Vec<MenuStep> = entries.filter(|(_, entry)| entry.submenu.is_some()).map(|(place, entry)| (place, entry.words.clone())).collect();
        tops.sort_by_key(|(place, _)| Some(*place) != first);
        tops
    }

    /// Another window is in front than the ones that hung or refused, unless it
    /// is one: the others may be asked again as they come back.
    pub(super) fn forgive(&mut self, front: NamedWindow) {
        self.lost.retain(|lost| *lost == front);
    }

    /// What the menu bar of `named` was last read for.
    pub(super) fn key_of(&self, named: NamedWindow) -> Option<MenuKey> {
        self.read.iter().find(|read| read.key.named == named).map(|read| read.key)
    }

    /// Keep the windows `stays` says, and those alone.
    pub(super) fn keep(&mut self, stays: impl Fn(NamedWindow) -> bool) {
        self.read.retain(|read| stays(read.key.named));
    }

    /// Note a read of `key` asked for, unless it was before; what an earlier
    /// one gave stays until the answer. Returns whether it is to be asked.
    pub(super) fn ask(&mut self, key: MenuKey) -> bool {
        if self.lost.contains(&key.named) {
            return false;
        }
        match self.read.iter_mut().find(|read| read.key.named == key.named) {
            Some(read) if read.key == key => return false,
            Some(read) => read.key = key,
            None => self.read.push(ReadBar { key, entries: None, slow: Vec::new() }),
        }
        true
    }

    /// Take the answer to the read of `key`, when it is the last one asked.
    pub(super) fn answer(&mut self, key: MenuKey, entries: Option<Vec<MenuEntry>>) -> bool {
        let Some(read) = self.read.iter_mut().find(|read| read.key == key).filter(|_| !self.lost.contains(&key.named)) else {
            return false;
        };
        (read.entries, read.slow) = (entries, Vec::new());
        true
    }

    /// The menus of `named` cannot be used now.
    pub(super) fn lose(&mut self, named: NamedWindow) {
        if !self.lost.contains(&named) {
            self.lost.push(named);
        }
        if let Some(read) = self.read.iter_mut().find(|read| read.key.named == named) {
            read.entries = None;
        }
    }

    /// The submenu at `path` answered with `fresh`.
    pub(super) fn renew(&mut self, named: NamedWindow, path: &[usize], fresh: Vec<MenuEntry>) -> bool {
        let Some(read) = self.read.iter_mut().find(|read| read.key.named == named) else {
            return false;
        };
        read.slow.retain(|slow| slow != path);
        read.entries.as_mut().is_some_and(|entries| renew(entries, path, fresh))
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{MenuEntry, MenuKey, MenuReads, NamedWindow};
    use crate::platform::ForeignWindow;

    fn key(bits: isize, front: u64) -> MenuKey {
        MenuKey { named: NamedWindow { window: ForeignWindow::for_test(bits, 9), generation: 1 }, front }
    }

    fn bar(words: &str) -> Option<Vec<MenuEntry>> {
        Some(vec![MenuEntry { words: words.to_owned(), ..MenuEntry::default() }])
    }

    fn words(reads: &MenuReads, key: MenuKey) -> Option<&str> {
        reads.of(key.named).map(|entries| entries[0].words.as_str())
    }

    #[test]
    fn a_window_is_read_once_each_time_it_comes_to_the_front() {
        let mut reads = MenuReads::default();
        assert!(reads.ask(key(1, 5)) && !reads.ask(key(1, 5)));
        assert_eq!(words(&reads, key(1, 5)), None, "not read yet");
        assert!(reads.answer(key(1, 5), bar("File")));
        assert!(reads.ask(key(1, 8)), "in front again");
        assert_eq!(words(&reads, key(1, 8)), Some("File"), "it stays until the answer");
        assert!(!reads.answer(key(1, 5), bar("Old")), "an answer to an earlier read");
        assert!(reads.answer(key(1, 8), bar("New")));
        assert_eq!(words(&reads, key(1, 8)), Some("New"));
    }

    #[test]
    fn a_late_answer_for_a_window_no_bar_names_is_dropped() {
        let mut reads = MenuReads::default();
        reads.ask(key(1, 5));
        reads.ask(key(2, 6));
        reads.keep(|named| named == key(2, 6).named);
        assert!(!reads.answer(key(1, 5), bar("File")));
        assert!(reads.of(key(1, 5).named).is_none());
    }

    #[test]
    fn a_window_that_hangs_has_no_menus_until_it_comes_to_the_front_again() {
        let mut reads = MenuReads::default();
        reads.ask(key(1, 5));
        reads.answer(key(1, 5), bar("File"));
        reads.lose(key(1, 5).named);
        assert!(reads.of(key(1, 5).named).is_none() && !reads.ask(key(1, 5)), "not asked again now");
        assert!(!reads.renew(key(1, 5).named, &[0], Vec::new()), "a late submenu brings nothing back");
        assert!(!reads.answer(key(1, 5), bar("File")), "nor does a late read");
        reads.forgive(key(1, 7).named);
        assert!(!reads.ask(key(1, 7)), "the front only came back from a menu of its own");
        reads.forgive(key(2, 8).named);
        assert!(reads.ask(key(1, 9)), "back after another window");
        assert!(reads.answer(key(1, 9), bar("File")));
    }

    #[test]
    fn a_submenu_that_did_not_answer_is_marked_until_it_does() {
        let mut reads = MenuReads::default();
        let named = key(1, 5).named;
        reads.ask(key(1, 5));
        reads.answer(key(1, 5), bar("File"));
        reads.set_slow(named, &[0]);
        reads.set_slow(named, &[0]);
        assert!(reads.is_slow(named, &[0]) && !reads.is_slow(named, &[0, 1]) && reads.of(named).is_some());
        reads.renew(named, &[0], Vec::new());
        assert!(!reads.is_slow(named, &[0]));
        reads.set_slow(named, &[0]);
        reads.answer(key(1, 5), bar("File"));
        assert!(!reads.is_slow(named, &[0]), "the menu bar was read afresh");
    }

    #[test]
    fn the_way_to_a_submenu_says_what_each_entry_on_it_did() {
        let entry = |words: &str, children| MenuEntry { words: words.to_owned(), submenu: Some(1), children, ..MenuEntry::default() };
        let mut reads = MenuReads::default();
        let named = key(1, 5).named;
        reads.ask(key(1, 5));
        let command = MenuEntry { words: "Go".to_owned(), ..MenuEntry::default() };
        reads.answer(key(1, 5), Some(vec![entry("File", vec![entry("New", Vec::new())]), command, entry("Edit", Vec::new())]));
        assert_eq!(reads.way(named, &[0, 0]), [(0, "File".to_owned()), (0, "New".to_owned())]);
        assert_eq!(reads.way(named, &[0, 7]).len(), 1, "one that is gone ends it");
        let places = |first| reads.tops(named, first).into_iter().map(|(place, _)| place).collect::<Vec<_>>();
        assert_eq!((places(None), places(Some(2))), (vec![0, 2], vec![2, 0]));
    }
}
