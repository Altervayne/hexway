//! The letters on a hive's mark: the first letter of its name, or, where two
//! hives on one bar would wear the same letter, the first letters of its
//! first two words (else its first two letters), so the marks on a bar tell
//! the hives apart. Computed when the bar is made, never stored.

/// Each name's monogram, in order, upper case.
pub fn hive_monograms(names: &[&str]) -> Vec<String> {
    let first: Vec<String> = names.iter().map(|name| initials(name, 1)).collect();
    names
        .iter()
        .enumerate()
        .map(|(index, name)| {
            let shared = first
                .iter()
                .enumerate()
                .any(|(other, letter)| other != index && *letter == first[index]);
            if shared {
                initials(name, 2)
            } else {
                first[index].clone()
            }
        })
        .collect()
}

/// Up to `count` letters: the first of each word, then the next letters of
/// the first word when there are too few words.
fn initials(name: &str, count: usize) -> String {
    let words: Vec<&str> = name.split_whitespace().collect();
    let mut letters: Vec<char> = words
        .iter()
        .filter_map(|word| word.chars().find(|character| character.is_alphanumeric()))
        .take(count)
        .collect();
    if letters.len() < count {
        let extra = words
            .first()
            .map(|word| {
                word.chars()
                    .filter(|character| character.is_alphanumeric())
                    .skip(letters.len())
                    .take(count - letters.len())
                    .collect::<Vec<char>>()
            })
            .unwrap_or_default();
        letters.extend(extra);
    }
    if letters.is_empty() {
        return "H".to_owned();
    }
    letters.into_iter().flat_map(char::to_uppercase).collect()
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::hive_monograms;

    #[test]
    fn a_letter_each_until_two_hives_share_one() {
        assert_eq!(hive_monograms(&["Writing", "Review"]), ["W", "R"]);
        assert_eq!(
            hive_monograms(&["Writing", "Web work", "Review"]),
            ["WR", "WW", "R"]
        );
        assert_eq!(hive_monograms(&["", "  ", "42 build"]), ["H", "H", "4"]);
    }
}
