//! What a query finds: every word of it, folded as Start folds, somewhere in
//! an item's head, its file names or the app it came from. An item ranks by its
//! best word: at the start of the text, at the start of a word, then anywhere;
//! within a rank the last used comes first.

// -- Std Imports --
use std::cmp::Reverse;

// -- Crate Imports --
use super::item::{Item, app_name};
use crate::locale::folded_text;

/// The rank below which an item is found by no word at all.
const RANK_NONE: u8 = 3;

/// An item's text folded once, so a keystroke only compares.
/// Its `Debug` form gives sizes in place of anything copied.
#[derive(Clone, Default)]
pub struct Haystack {
    text: String,
}

impl std::fmt::Debug for Haystack {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "Haystack({} bytes)", self.text.len())
    }
}

impl Haystack {
    pub fn of(item: &Item) -> Haystack {
        let mut text = folded_text(&item.head);
        let app = item.source.as_deref().map(app_name);
        for name in item.names.iter().map(String::as_str).chain(app) {
            if !text.is_empty() {
                text.push('\n');
            }
            text.push_str(&folded_text(name));
        }
        Haystack { text }
    }

    /// The best rank `word` (folded) has here.
    fn rank(&self, word: &str) -> Option<u8> {
        let mut best = None;
        let mut before: Option<char> = None;
        for (at, character) in self.text.char_indices() {
            if self.text[at..].starts_with(word) {
                let rank = match before {
                    None => 0,
                    Some(previous) if !previous.is_alphanumeric() => 1,
                    Some(_) => 2,
                };
                best = Some(best.map_or(rank, |held: u8| held.min(rank)));
                if rank < 2 {
                    break;
                }
            }
            before = Some(character);
        }
        best
    }
}

/// The places in `items` of those `keep` lets through that hold every word of
/// `query`, best first. `haystacks` runs beside `items`. An empty query finds
/// every item kept, last used first.
pub fn search(items: &[Item], haystacks: &[Haystack], query: &str, keep: impl Fn(&Item) -> bool) -> Vec<usize> {
    let words: Vec<String> = query.split_whitespace().map(folded_text).filter(|word| !word.is_empty()).collect();
    let mut found: Vec<(u8, Reverse<u64>, usize)> = items
        .iter()
        .zip(haystacks)
        .enumerate()
        .filter(|(_, (item, _))| keep(item))
        .filter_map(|(at, (item, haystack))| {
            let mut best = RANK_NONE;
            for word in &words {
                best = best.min(haystack.rank(word)?);
            }
            Some((best, Reverse(item.used), at))
        })
        .collect();
    found.sort_unstable();
    found.into_iter().map(|(_, _, at)| at).collect()
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{Haystack, search};
    use crate::hexboard::item::{Item, Kind, sample};

    fn text(id: u64, used: u64, head: &str) -> Item {
        Item { head: head.to_owned(), ..sample(id, used) }
    }

    fn ids(items: &[Item], query: &str) -> Vec<u64> {
        let haystacks: Vec<Haystack> = items.iter().map(Haystack::of).collect();
        search(items, &haystacks, query, |_| true).into_iter().map(|at| items[at].id).collect()
    }

    #[test]
    fn a_match_ranks_by_where_it_falls_then_by_last_use() {
        let items = [
            text(1, 90, "shutter"),
            text(2, 10, "terminal"),
            text(3, 20, "Windows Terminal"),
            text(4, 30, "other, terse"),
            text(5, 40, "nothing"),
        ];
        assert_eq!(ids(&items, "TER"), [2, 4, 3, 1]);
        assert_eq!(ids(&items, ""), [1, 5, 4, 3, 2]);
        assert_eq!(ids(&items, "  "), [1, 5, 4, 3, 2]);
    }

    #[test]
    fn every_word_must_occur_and_accents_fold_away() {
        let items = [text(1, 1, "Param\u{e8}tres du clavier"), text(2, 2, "clavier")];
        assert_eq!(ids(&items, "parametres"), [1]);
        assert_eq!(ids(&items, "CLAVIER param"), [1]);
        assert_eq!(ids(&items, "clavier souris"), Vec::<u64>::new());
    }

    #[test]
    fn file_names_and_the_app_an_item_came_from_are_searched() {
        let files = Item { kind: Kind::Files, names: vec!["a.txt".into(), "R\u{e9}sum\u{e9}.pdf".into()], ..sample(1, 1) };
        let copied = Item { source: Some("Quill.exe".into()), ..text(2, 2, "a page") };
        let items = [files, copied, text(3, 3, "quilts")];
        assert_eq!(ids(&items, "resume"), [1]);
        assert_eq!(ids(&items, "quill"), [2]);
        assert_eq!(ids(&items, "quil"), [3, 2]);
        assert!(ids(&items, "exe").is_empty(), "a program is known by its name alone");
    }

    #[test]
    fn the_filter_applies_before_the_words() {
        let items = [text(1, 1, "a"), Item { pinned: true, ..text(2, 2, "a") }];
        let haystacks: Vec<Haystack> = items.iter().map(Haystack::of).collect();
        assert_eq!(search(&items, &haystacks, "a", |item| item.pinned), [1]);
    }
}
