//! The alias as it is kept: one normalization, shared by the reader and the
//! name field, so what is typed and what is read back never differ. It keeps
//! the first line, folds every other space to one, drops control characters,
//! the byte-order mark and the bidi embeddings, overrides and isolates (the
//! marks real names need stay, as do joiners and variation selectors), trims,
//! and cuts at 64 characters. Characters are Unicode scalar values. Every
//! result is empty or a value the writer takes, and normalizing it again
//! changes nothing.

/// The most characters an alias holds.
pub const ALIAS_CAP: usize = 64;

/// The zero-width joiner, which a cut may leave dangling at the end.
const JOINER: char = '\u{200D}';

/// The alias `text` makes, or an empty string when nothing in it can show.
pub fn normalize_alias(text: &str) -> String {
    let first_line = text
        .split(['\r', '\n', '\u{85}', '\u{2028}', '\u{2029}'])
        .next()
        .unwrap_or_default();
    let mut kept = String::with_capacity(first_line.len());
    for character in first_line.chars() {
        let character = if character.is_whitespace() { ' ' } else { character };
        if is_dropped(character) || (character == ' ' && kept.ends_with(' ')) {
            continue;
        }
        kept.push(character);
    }
    let cut: String = kept.trim().chars().take(ALIAS_CAP).collect();
    let mut alias = cut.trim_end().to_owned();
    while alias.ends_with(JOINER) {
        alias.pop();
        alias = alias.trim_end().to_owned();
    }
    alias
}

/// Whether `character` never reaches an alias.
fn is_dropped(character: char) -> bool {
    character.is_control()
        || character == '\u{FEFF}'
        || ('\u{202A}'..='\u{202E}').contains(&character)
        || ('\u{2066}'..='\u{2069}').contains(&character)
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{ALIAS_CAP, normalize_alias};

    /// What the settings writer accepts: not blank, not padded, no control.
    fn writer_takes(value: &str) -> bool {
        !value.is_empty() && value.trim() == value && !value.chars().any(char::is_control)
    }

    #[test]
    fn the_first_line_is_kept_its_spaces_folded_and_its_controls_dropped() {
        assert_eq!(normalize_alias("  Night   shift \r\nsecond line"), "Night shift");
        assert_eq!(normalize_alias("a\u{2028}b"), "a");
        assert_eq!(normalize_alias("a\u{A0}\u{A0}b\tc\u{3000}d"), "a b c d");
        assert_eq!(normalize_alias("\u{202E}Evil\u{7} name"), "Evil name");
        assert_eq!(normalize_alias("\u{FEFF}x\u{2066}y\u{2069}"), "xy");
        assert_eq!(normalize_alias("a \u{7} b"), "a b");
        assert_eq!(normalize_alias("   "), "");
        assert_eq!(normalize_alias("\u{202D}\u{7}"), "");
    }

    #[test]
    fn the_marks_and_joiners_real_names_need_stay() {
        let kept = "\u{200F}\u{5E9}\u{5DC}\u{5D5}\u{5DD} \u{61C}x\u{200C}y\u{FE0F}";
        assert_eq!(normalize_alias(kept), kept);
        assert_eq!(normalize_alias("a\u{200D}b"), "a\u{200D}b");
        assert_eq!(normalize_alias("ab\u{200D}"), "ab");
        assert_eq!(normalize_alias("ab \u{200D}"), "ab");
    }

    #[test]
    fn the_cut_is_at_sixty_four_characters_and_never_leaves_a_space_or_a_joiner() {
        let long = "e\u{301}".repeat(40);
        assert_eq!(normalize_alias(&long).chars().count(), ALIAS_CAP);
        let spaced = format!("{} b", "a".repeat(ALIAS_CAP - 1));
        assert_eq!(normalize_alias(&spaced), "a".repeat(ALIAS_CAP - 1));
        let joined = format!("{}\u{200D}x", "a".repeat(ALIAS_CAP - 1));
        assert_eq!(normalize_alias(&joined), "a".repeat(ALIAS_CAP - 1));
    }

    #[test]
    fn normalizing_twice_changes_nothing_and_the_writer_takes_every_result() {
        let samples = [
            "  Night   shift \r\nsecond",
            "\u{202E}Evil\u{7} name",
            "ab \u{200D}",
            "\u{1F469}\u{200D}\u{1F680} pilot",
            "x\u{A0}\u{2003}\u{3000}y",
            "a \u{7} b",
            "\u{FEFF}",
            "e\u{301}e\u{301} ",
        ];
        let long = format!("{}  tail", "word ".repeat(20));
        for sample in samples.iter().copied().chain([long.as_str()]) {
            let once = normalize_alias(sample);
            assert_eq!(normalize_alias(&once), once, "{sample:?}");
            assert!(once.is_empty() || writer_takes(&once), "{once:?}");
            assert!(once.chars().count() <= ALIAS_CAP);
        }
    }
}
