//! The search fold: case, accents, ligatures and typographic variants folded
//! away, the same for every language, so "parametres" finds the word with its accent and
//! a language change never reorders a list. Each folded character remembers
//! the source character it came from, so a match maps back to whole source
//! characters for its bold run.

// Submodules.
mod fold_table;

// -- Crate Imports --
use fold_table::FOLDS;

/// One folded character and the index, in characters, of the source character
/// it came from.
pub type FoldedChar = (usize, char);

/// `text` folded, each character with its source index.
pub fn fold(text: &str) -> Vec<FoldedChar> {
    let mut folded = Vec::with_capacity(text.len());
    for (index, character) in text.chars().enumerate() {
        for lower in character.to_lowercase() {
            if is_combining_mark(lower) {
                continue;
            }
            match FOLDS.binary_search_by(|(from, _)| from.cmp(&lower)) {
                Ok(row) => folded.extend(FOLDS[row].1.chars().map(|plain| (index, plain))),
                Err(_) => folded.push((index, lower)),
            }
        }
    }
    folded
}

/// `text` folded into a string, for sorting and comparing.
pub fn folded_text(text: &str) -> String {
    fold(text)
        .into_iter()
        .map(|(_, character)| character)
        .collect()
}

/// Where `needle` (already folded) falls in `text`, folded: the byte range of
/// the source characters it covers and its rank, 0 at the start, 1 at a
/// word's start (after any character that is not a letter or digit, an
/// apostrophe included), 2 anywhere. A match never starts inside one
/// character's fold; it may end inside one at the end of the needle, and then
/// covers that whole character and any combining marks after it.
pub fn locate(text: &str, needle: &[char]) -> Option<(usize, usize, u8)> {
    if needle.is_empty() {
        return None;
    }
    let characters: Vec<(usize, char)> = text.char_indices().collect();
    let folded = fold(text);
    let mut best: Option<(usize, usize, u8)> = None;
    for start in 0..folded.len() {
        let end = start + needle.len();
        if end > folded.len() {
            break;
        }
        let first = folded[start].0;
        let starts_whole = start == 0 || folded[start - 1].0 != first;
        if !starts_whole
            || !folded[start..end]
                .iter()
                .map(|(_, character)| *character)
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
            best = Some((first, folded[end - 1].0, rank));
        }
    }
    let (first, mut last, rank) = best?;
    while characters
        .get(last + 1)
        .is_some_and(|(_, character)| is_combining_mark(*character))
    {
        last += 1;
    }
    let byte_end = characters
        .get(last + 1)
        .map_or(text.len(), |(index, _)| *index);
    Some((characters[first].0, byte_end, rank))
}

/// `query` folded, for `locate`.
pub fn folded_needle(query: &str) -> Vec<char> {
    fold(query.trim())
        .into_iter()
        .map(|(_, character)| character)
        .collect()
}

/// Combining marks, dropped so a decomposed name folds like a precomposed one.
pub fn is_combining_mark(character: char) -> bool {
    matches!(
        character,
        '\u{300}'..='\u{36f}'
            | '\u{1ab0}'..='\u{1aff}'
            | '\u{1dc0}'..='\u{1dff}'
            | '\u{20d0}'..='\u{20ff}'
            | '\u{fe20}'..='\u{fe2f}'
    )
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::fold_table::FOLDS;
    use super::{fold, folded_text};

    #[test]
    fn accents_ligatures_and_case_fold_to_plain_letters() {
        assert_eq!(folded_text("Param\u{e8}tres"), "parametres");
        assert_eq!(folded_text("\u{c9}CRAN"), "ecran");
        assert_eq!(folded_text("C\u{152}UR"), "coeur");
        assert_eq!(folded_text("Stra\u{df}e"), "strasse");
        assert_eq!(folded_text("l\u{2019}\u{e9}cran"), "l'ecran");
        assert_eq!(folded_text("e\u{301}cran"), "ecran");
        assert_eq!(folded_text("\u{fb01}chier \u{fb02}eur"), "fichier fleur");
        assert_eq!(folded_text("l\u{2bc}\u{e9}cran"), "l'ecran");
    }

    #[test]
    fn every_folded_character_keeps_its_source_index() {
        let folded = fold("\u{152}il");
        assert_eq!(folded, vec![(0, 'o'), (0, 'e'), (1, 'i'), (2, 'l')]);
    }

    #[test]
    fn a_match_ranks_by_where_it_falls_and_covers_whole_characters() {
        let found = |text: &str, query: &str| super::locate(text, &super::folded_needle(query));
        assert_eq!(found("Terminal", "ter"), Some((0, 3, 0)));
        assert_eq!(found("Windows Terminal", "ter"), Some((8, 11, 1)));
        assert_eq!(found("Shutter", "ter"), Some((4, 7, 2)));
        assert_eq!(found("Files", "x"), None);
        assert_eq!(found("Param\u{e8}tres", "parametres"), Some((0, 11, 0)));
        assert_eq!(found("l'\u{e9}cran", "ecran"), Some((2, 8, 1)));
        // "o" ends inside the ligature and covers it; "e" cannot start there.
        assert_eq!(found("\u{153}il", "o"), Some((0, 2, 0)));
        assert_eq!(found("\u{153}il", "eil"), None);
        // A match runs over the combining marks after its last letter.
        assert_eq!(found("Cafe\u{301} noir", "cafe"), Some((0, 6, 0)));
        assert_eq!(found("\u{130}stanbul", "istanbul"), Some((0, 9, 0)));
    }

    #[test]
    fn the_table_is_sorted_unique_and_folds_to_ascii() {
        assert!(FOLDS.windows(2).all(|pair| pair[0].0 < pair[1].0));
        assert!(
            FOLDS
                .iter()
                .all(|(_, plain)| plain.is_ascii() && !plain.is_empty())
        );
        assert!(
            FOLDS
                .iter()
                .all(|(from, _)| from.to_lowercase().eq([*from]))
        );
    }
}
