//! How results rank: a match at the start of a name, then at the start of a
//! word, then anywhere, with what was opened lately first within each rank;
//! otherwise the list keeps its own order. Names fold to their full lower case
//! as the query does, and a match covers whole characters of the name.

// -- Crate Imports --
use super::catalog::{Entry, EntryRun};
use crate::config::TileTarget;

/// The entries whose title holds `needle`, best first, each with its matched
/// run.
pub(super) fn rank(entries: Vec<Entry>, needle: &[char], recent: &[TileTarget]) -> Vec<Entry> {
    let recency = |entry: &Entry| {
        let target = match &entry.run {
            EntryRun::Open(target, _) | EntryRun::Command(target) => target,
            EntryRun::Quick(..) | EntryRun::SwitchTo(_) | EntryRun::NewWindow(_) => {
                return usize::MAX;
            }
        };
        recent
            .iter()
            .position(|opened| opened == target)
            .unwrap_or(usize::MAX)
    };
    let mut ranked: Vec<(u8, usize, Entry)> = entries
        .into_iter()
        .filter_map(|mut entry| {
            let (start, end, rank) = locate(&entry.title, needle)?;
            entry.matched = (start, end);
            Some((rank, recency(&entry), entry))
        })
        .collect();
    ranked.sort_by_key(|(rank, recency, _)| (*rank, *recency));
    ranked.into_iter().map(|(_, _, entry)| entry).collect()
}

/// Where `needle` (lower case) falls in `title`, ignoring case: the byte range
/// of the match and its rank (0 at the start, 1 at a word's start, 2 anywhere).
/// The title folds as the needle does, each character to its full lower case,
/// and a match begins and ends on whole title characters.
pub(super) fn locate(title: &str, needle: &[char]) -> Option<(usize, usize, u8)> {
    let characters: Vec<(usize, char)> = title.char_indices().collect();
    // Each folded character, with the index of the title character it is from.
    let lower: Vec<(usize, char)> = characters
        .iter()
        .enumerate()
        .flat_map(|(index, (_, character))| {
            character.to_lowercase().map(move |folded| (index, folded))
        })
        .collect();
    let source_of = |position: usize| lower.get(position).map(|(index, _)| *index);
    let mut best: Option<(usize, usize, u8)> = None;
    for start in 0..lower.len() {
        let end = start + needle.len();
        if needle.is_empty() || end > lower.len() {
            break;
        }
        let first = lower[start].0;
        let last = lower[end - 1].0;
        let whole =
            (start == 0 || source_of(start - 1) != Some(first)) && source_of(end) != Some(last);
        if !whole
            || !lower[start..end]
                .iter()
                .map(|(_, folded)| *folded)
                .eq(needle.iter().copied())
        {
            continue;
        }
        let rank = if first == 0 {
            0
        } else if !characters[first - 1].1.is_alphanumeric() {
            1
        } else {
            2
        };
        if best.is_none_or(|(_, _, best_rank)| rank < best_rank) {
            best = Some((first, last, rank));
        }
    }
    let (first, last, rank) = best?;
    let byte_end = characters
        .get(last + 1)
        .map_or(title.len(), |(index, _)| *index);
    Some((characters[first].0, byte_end, rank))
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::locate;

    fn found(title: &str, needle: &str) -> Option<(usize, usize, u8)> {
        let needle: Vec<char> = needle.chars().collect();
        locate(title, &needle)
    }

    #[test]
    fn a_match_ranks_by_where_it_falls() {
        assert_eq!(found("Terminal", "ter"), Some((0, 3, 0)));
        assert_eq!(found("Windows Terminal", "ter"), Some((8, 11, 1)));
        assert_eq!(found("Shutter", "ter"), Some((4, 7, 2)));
        assert_eq!(found("Files", "x"), None);
        assert_eq!(found("Caf\u{C9} Noir", "caf\u{E9}"), Some((0, 5, 0)));
    }

    #[test]
    fn a_title_folds_to_its_full_lower_case_as_the_needle_does() {
        // U+0130 folds to "i" and a combining dot, two characters.
        let needle: Vec<char> = "\u{130}stanbul"
            .chars()
            .flat_map(char::to_lowercase)
            .collect();
        assert_eq!(locate("\u{130}stanbul", &needle), Some((0, 9, 0)));
        assert_eq!(locate("Old \u{130}stanbul", &needle), Some((4, 13, 1)));
        // A match never ends inside one title character's fold.
        assert_eq!(found("\u{130}x", "i"), None);
    }
}
