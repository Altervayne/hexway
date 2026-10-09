//! A count in a sentence: the whole sentence for one and the whole sentence
//! for any other count, so neither is built from pieces.

// -- Crate Imports --
use super::template::fill;

/// The two sentences a count picks between. Each may hold `{count}`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Plural {
    pub one: &'static str,
    pub other: &'static str,
}

impl Plural {
    /// The sentence for `count`, with `{count}` filled and any other values
    /// from `values`.
    pub fn of(&self, count: usize, values: &[(&str, &str)]) -> String {
        let phrase = if count == 1 { self.one } else { self.other };
        let count = count.to_string();
        let mut all = vec![("count", count.as_str())];
        all.extend_from_slice(values);
        fill(phrase, &all)
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::Plural;

    #[test]
    fn a_count_picks_the_whole_sentence_for_one_or_for_any_other() {
        let skipped = Plural {
            one: "1 change was skipped.",
            other: "{count} changes were skipped.",
        };
        assert_eq!(skipped.of(1, &[]), "1 change was skipped.");
        assert_eq!(skipped.of(0, &[]), "0 changes were skipped.");
        assert_eq!(skipped.of(3, &[]), "3 changes were skipped.");
    }
}
