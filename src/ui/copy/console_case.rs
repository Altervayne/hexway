//! The console style's capitals: text a console surface shows in capitals
//! goes through here, so every site cases the same way and keeps its accents.
//! The clock's names are the exception: they are catalog lines, written in
//! capitals where a language wants them.

/// `text` in the console's capitals.
pub fn console_upper(text: &str) -> String {
    text.to_uppercase()
}

/// The capital a single letter shows as: a monogram, a section letter.
pub fn upper_letter(letter: char) -> char {
    letter.to_uppercase().next().unwrap_or(letter)
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{console_upper, upper_letter};
    use crate::locale::Catalog;

    #[test]
    fn capitals_keep_their_accents() {
        assert_eq!(console_upper("param\u{e8}tres"), "PARAM\u{c8}TRES");
        assert_eq!(upper_letter('\u{e9}'), '\u{c9}');
    }

    #[test]
    fn every_lower_case_letter_of_every_catalog_has_a_capital() {
        for tag in crate::locale::offered_languages() {
            let catalog = Catalog::bundled(tag).expect("bundled");
            for character in catalog.every_character() {
                if character.is_lowercase() && character != '\u{df}' {
                    let upper = console_upper(&character.to_string());
                    assert_ne!(upper, character.to_string(), "{tag}: {character}");
                }
            }
        }
    }
}
