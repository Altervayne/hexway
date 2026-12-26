//! What Hexway makes of the menu bar of another program: whether there is
//! enough of it to show, and each entry as a line of one of Hexway's own
//! menus. The words are that program's, so they are cut to a size and hold no
//! control character, and an entry the program draws itself, whose words may
//! say anything, is left out. Pure: the menus are read by the platform.

// -- Crate Imports --
use crate::platform::MenuEntry;
use crate::ui::copy::{Access, AccessLabel};

/// The most of an entry's label and of its shortcut that is shown, and of an
/// entry in the bar itself.
const MOST_LABEL: usize = 80;
const MOST_SHORTCUT: usize = 24;
const MOST_ON_BAR: usize = 40;
/// What a cut label ends with.
const CUT: char = '\u{2026}';

/// What a line does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::app) enum LineKind {
    Command,
    Submenu,
}

/// One entry as a menu shows it.
#[derive(Clone, PartialEq, Eq)]
pub(in crate::app) struct ShownLine {
    /// Its place in the program's menu, the ones left out counted.
    pub(in crate::app) place: usize,
    pub(in crate::app) label: String,
    /// The letter that chooses it: its marked one, else its first.
    pub(in crate::app) access: Option<Access>,
    pub(in crate::app) shortcut: Option<String>,
    pub(in crate::app) kind: LineKind,
    pub(in crate::app) ticked: bool,
    pub(in crate::app) disabled: bool,
    /// A rule stands over it.
    pub(in crate::app) separated: bool,
}

/// Whether a menu bar of `entries`, `cut` by a limit or not, is worth showing:
/// more than half of its own entries, and of all of them, have words to show,
/// and more than half of its submenus hold something before they open.
pub(in crate::app) fn is_usable(entries: &[MenuEntry], cut: bool) -> bool {
    let mut counts = Counts::default();
    counts.add(entries);
    let top: Vec<_> = entries.iter().filter(|entry| !entry.separator).collect();
    let top_worded = top.iter().filter(|entry| has_words(entry)).count();
    let most = |some: usize, all: usize| some * 2 > all;
    !cut && counts.submenus > 0 && most(top_worded, top.len()) && most(counts.worded, counts.entries) && most(counts.filled, counts.submenus)
}

#[derive(Default)]
struct Counts {
    entries: usize,
    worded: usize,
    submenus: usize,
    filled: usize,
}

impl Counts {
    fn add(&mut self, entries: &[MenuEntry]) {
        for entry in entries.iter().filter(|entry| !entry.separator) {
            self.entries += 1;
            self.worded += usize::from(has_words(entry));
            self.submenus += usize::from(entry.submenu.is_some());
            self.filled += usize::from(!entry.children.is_empty());
            self.add(&entry.children);
        }
    }
}

/// Whether `entry` says something that can be shown as text.
fn has_words(entry: &MenuEntry) -> bool {
    !entry.owner_drawn && !entry.separator && entry.words.chars().any(|character| character.is_alphanumeric())
}

/// The lines a menu shows of `entries`, in their order.
pub(in crate::app) fn shown_lines(entries: &[MenuEntry]) -> Vec<ShownLine> {
    let mut lines: Vec<ShownLine> = Vec::new();
    let mut ruled = false;
    for (place, entry) in entries.iter().enumerate() {
        ruled |= entry.separator;
        if !has_words(entry) {
            continue;
        }
        let (label, shortcut) = split(&entry.words);
        let (label, access) = labelled(label, MOST_LABEL);
        let separated = std::mem::take(&mut ruled) && !lines.is_empty();
        lines.push(ShownLine {
            place,
            label,
            access,
            shortcut,
            kind: if entry.submenu.is_some() { LineKind::Submenu } else { LineKind::Command },
            ticked: entry.ticked,
            disabled: entry.disabled,
            separated,
        });
    }
    lines
}

/// The entries of the menu bar itself, as the bar shows them: each one's place
/// and its words.
pub(in crate::app) fn bar_words(entries: &[MenuEntry]) -> Vec<(usize, String)> {
    let shown = entries.iter().enumerate().filter(|(_, entry)| has_words(entry) && !entry.disabled);
    shown.map(|(place, entry)| (place, labelled(split(&entry.words).0, MOST_ON_BAR).0)).collect()
}

/// The entry at `path`, a place in the menu bar and then in each submenu.
pub(in crate::app) fn entry_at<'menu>(entries: &'menu [MenuEntry], path: &[usize]) -> Option<&'menu MenuEntry> {
    let (last, on_the_way) = path.split_last()?;
    under(entries, on_the_way)?.get(*last)
}

/// What the submenu at `path` holds, or the bar itself for no path.
pub(in crate::app) fn under<'menu>(entries: &'menu [MenuEntry], path: &[usize]) -> Option<&'menu [MenuEntry]> {
    path.iter().try_fold(entries, |entries, place| Some(entries.get(*place)?.children.as_slice()))
}

/// The submenu at `path` now holds `fresh`. Returns whether there is one.
pub(in crate::app) fn renew(entries: &mut [MenuEntry], path: &[usize], fresh: Vec<MenuEntry>) -> bool {
    let Some((first, rest)) = path.split_first() else {
        return false;
    };
    match entries.get_mut(*first) {
        Some(entry) if rest.is_empty() => {
            entry.children = fresh;
            true
        }
        Some(entry) => renew(&mut entry.children, rest, fresh),
        None => false,
    }
}

/// An entry's label, and its shortcut after the tab, or after the mark that
/// sets one at the menu's right.
fn split(words: &str) -> (&str, Option<String>) {
    match words.split_once(['\t', '\u{8}']) {
        Some((label, shortcut)) => {
            let shortcut = cut(&plain(shortcut), MOST_SHORTCUT);
            (label, Some(shortcut).filter(|shortcut| !shortcut.is_empty()))
        }
        None => (words, None),
    }
}

/// A label as it draws, `most` characters at most, and its access key.
fn labelled(label: &str, most: usize) -> (String, Option<Access>) {
    let marked = AccessLabel::parse(&plain(label));
    let shown = cut(marked.text(), most);
    let first = || shown.chars().next().map(|letter| Access { letter, at: None });
    let within = |access: Access| Access { at: access.at.filter(|at| *at + 1 < shown.chars().count() || shown == marked.text()), ..access };
    let access = marked.access().map(within).or_else(first);
    (shown, access)
}

/// `words` on one line: every control character a space, no mark that turns
/// the direction of the text after it, no space at the ends.
fn plain(words: &str) -> String {
    let turns = |character: char| matches!(character, '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}');
    let shown = words.chars().filter(|character| !turns(*character));
    shown.map(|character| if character.is_control() { ' ' } else { character }).collect::<String>().trim().to_owned()
}

fn cut(words: &str, most: usize) -> String {
    if words.chars().count() <= most {
        return words.to_owned();
    }
    let kept: String = words.chars().take(most - 1).collect();
    format!("{}{CUT}", kept.trim_end())
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{LineKind, MOST_LABEL, MenuEntry, bar_words, entry_at, is_usable, renew, shown_lines, under};

    fn entry(words: &str) -> MenuEntry {
        MenuEntry { words: words.to_owned(), ..MenuEntry::default() }
    }

    fn menu(words: &str, children: Vec<MenuEntry>) -> MenuEntry {
        MenuEntry { submenu: Some(1), children, ..entry(words) }
    }

    fn rule() -> MenuEntry {
        MenuEntry { separator: true, ..MenuEntry::default() }
    }

    fn drawn(words: &str) -> MenuEntry {
        MenuEntry { owner_drawn: true, ..entry(words) }
    }

    #[test]
    fn a_menu_bar_is_shown_only_when_most_of_it_can_be() {
        let good = || vec![menu("&File", vec![entry("&Open"), rule(), entry("E&xit")]), menu("&Edit", vec![entry("Undo")])];
        assert!(is_usable(&good(), false));
        assert!(!is_usable(&good(), true), "cut");
        assert!(!is_usable(&[], false) && !is_usable(&[entry("Open")], false), "no submenu");
        assert!(!is_usable(&[menu("File", vec![]), menu("Edit", vec![entry("Undo")])], false), "filled only as they open");
        assert!(!is_usable(&[menu("File", vec![drawn("a"), drawn("b"), drawn("c")])], false), "drawn by the app");
        assert!(!is_usable(&[menu("", vec![entry("One")]), menu(" ", vec![entry("Two")])], false), "a bar of pictures");
    }

    #[test]
    fn a_line_shows_its_label_its_letter_its_shortcut_and_its_rule() {
        let ticked = MenuEntry { ticked: true, disabled: true, ..entry("&Word wrap") };
        let lines = shown_lines(&[rule(), entry("&Open...\tCtrl+O"), rule(), rule(), ticked, drawn("Hidden"), menu("Recent", vec![]), rule()]);
        let [open, wrap, recent] = &lines[..] else { panic!("three lines") };
        assert!(open.label == "Open..." && open.shortcut.as_deref() == Some("Ctrl+O") && open.place == 1);
        assert_eq!((open.access.map(|access| (access.letter, access.at)), open.kind, open.separated), (Some(('O', Some(0))), LineKind::Command, false));
        assert!(wrap.ticked && wrap.disabled && wrap.separated && wrap.place == 4);
        assert_eq!((recent.kind, recent.separated, recent.place), (LineKind::Submenu, false, 6));
        assert_eq!(recent.access.map(|access| (access.letter, access.at)), Some(('R', None)), "its first letter, unmarked");
    }

    #[test]
    fn words_that_cannot_be_trusted_are_cut_and_cleaned() {
        let long = "&x".to_owned() + &"y".repeat(500);
        let lines = shown_lines(&[entry(&long), entry("Two\r\nlines\u{1b}[31m"), entry("a\u{202e}bc"), entry("\t"), entry("&"), entry("Key\t\u{7}")]);
        assert!(lines[0].label.chars().count() == MOST_LABEL && lines[0].label.ends_with('\u{2026}'));
        assert_eq!(lines[0].access.map(|access| access.at), Some(Some(0)));
        assert!(lines[1].label == "Two  lines [31m" && lines[2].label == "abc");
        assert!(lines.len() == 4 && lines[3].label == "Key" && lines[3].shortcut.is_none(), "words of marks alone say nothing");
        assert!(lines.iter().all(|line| !line.label.contains(char::is_control)));
        let late = shown_lines(&[entry(&("y".repeat(200) + "&z"))]);
        assert_eq!(late[0].access.map(|access| (access.letter, access.at)), Some(('z', None)), "its letter answers, unseen");
    }

    #[test]
    fn the_bar_shows_the_entries_that_open_and_keeps_their_places() {
        let entries = [menu("&File", vec![]), drawn("x"), MenuEntry { disabled: true, ..menu("Off", vec![]) }, entry("&Help\tF1")];
        assert_eq!(bar_words(&entries), [(0, "File".to_owned()), (3, "Help".to_owned())]);
    }

    #[test]
    fn a_submenu_read_again_takes_the_place_of_what_it_held() {
        let mut entries = vec![menu("File", vec![entry("Open"), menu("Recent", vec![entry("One")])])];
        assert!(entry_at(&entries, &[0, 1, 0]).is_some_and(|entry| entry.words == "One"));
        assert!(renew(&mut entries, &[0, 1], vec![entry("Two"), entry("Three")]));
        assert_eq!(under(&entries, &[0, 1]).map(<[MenuEntry]>::len), Some(2));
        assert!(entry_at(&entries, &[0, 1, 1]).is_some_and(|entry| entry.words == "Three"));
        assert!(!renew(&mut entries, &[4], Vec::new()) && !renew(&mut entries, &[], Vec::new()));
        assert!(entry_at(&entries, &[0, 9]).is_none() && under(&entries, &[3, 1]).is_none());
    }
}
