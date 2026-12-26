//! Text another app gave (a track's title, an artist, a device's name), made
//! safe to show on one line: a line break or a tab becomes one space, other
//! control characters and the marks that reorder text around them are taken
//! out, so a hostile name cannot turn Hexway's own words
//! around, and it is held to 256 characters before it reaches layout. It is
//! only ever drawn as written, never read as a template, and its `Debug`
//! prints a length, never the text, so a stray `{:?}` cannot leak it.

// -- Std Imports --
use std::fmt::{self, Debug, Formatter};

/// The most characters kept of another app's text.
pub const MOST_SHOWN_CHARACTERS: usize = 256;

/// Text from another app, cleaned.
#[derive(Clone, Default, PartialEq, Eq)]
pub struct ShownText(String);

impl ShownText {
    /// `raw` on one line: each run of line breaks, tabs and the spaces
    /// around them one space, other control and reordering characters taken
    /// out, trimmed, and held to the cap.
    pub fn clean(raw: &str) -> ShownText {
        let kept: String = without_marks(raw).trim().chars().take(MOST_SHOWN_CHARACTERS).collect();
        ShownText(kept.trim_end().to_owned())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

impl Debug for ShownText {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        write!(formatter, "ShownText({} characters)", self.0.chars().count())
    }
}

/// `raw` on one line, whole, with nothing in it that turns text around: what
/// a file's name or path is shown as, so its ending is read where it is.
pub fn without_marks(raw: &str) -> String {
    let mut kept = String::new();
    let mut parted = false;
    for character in raw.chars() {
        if parts_lines(character) {
            if !kept.ends_with(' ') {
                kept.push(' ');
            }
            parted = true;
        } else if !(character.is_control() || reorders(character) || parted && character == ' ') {
            kept.push(character);
            parted = false;
        }
    }
    kept
}

/// The characters that break a line or step to a tab stop.
fn parts_lines(character: char) -> bool {
    matches!(character, '\t' | '\n' | '\u{0B}' | '\u{0C}' | '\r' | '\u{85}' | '\u{2028}' | '\u{2029}')
}

/// The marks that set or reorder the direction of the text around them.
fn reorders(character: char) -> bool {
    matches!(
        character,
        '\u{061C}' | '\u{200E}' | '\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}'
    )
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{MOST_SHOWN_CHARACTERS, ShownText};

    #[test]
    fn control_and_reordering_marks_go_and_the_text_is_capped() {
        let cleaned = ShownText::clean(" Low\u{0007} Orbit\u{202E}\u{2066} \n");
        assert_eq!(cleaned.as_str(), "Low Orbit");
        let long = "x".repeat(MOST_SHOWN_CHARACTERS + 40);
        assert_eq!(ShownText::clean(&long).as_str().chars().count(), MOST_SHOWN_CHARACTERS);
        assert!(ShownText::clean("\u{0000}\t").is_empty());
        assert_eq!(ShownText::clean("Caf\u{00E9} {name}").as_str(), "Caf\u{00E9} {name}");
    }

    #[test]
    fn a_line_break_becomes_one_space_never_nothing() {
        assert_eq!(ShownText::clean("Low\nOrbit").as_str(), "Low Orbit");
        assert_eq!(ShownText::clean("Low\r\nOrbit").as_str(), "Low Orbit");
        assert_eq!(ShownText::clean("Low \n\n Orbit").as_str(), "Low Orbit");
        assert_eq!(ShownText::clean("Low\tOrbit\u{2028}Live").as_str(), "Low Orbit Live");
        assert_eq!(ShownText::clean("A  B").as_str(), "A  B", "spaces the app wrote stay");
    }

    #[test]
    fn a_path_keeps_its_length_and_loses_what_would_turn_its_ending_around() {
        let long = format!("C:\\{}\\invoice\u{202E}fdp.exe", "x".repeat(400));
        let plain = super::without_marks(&long);
        assert!(plain.ends_with("invoicefdp.exe") && plain.len() > 400, "{plain}");
    }

    #[test]
    fn debug_prints_a_length_never_the_text() {
        let secret = ShownText::clean("Secret Song Title");
        let printed = format!("{secret:?}");
        assert!(!printed.contains("Secret"));
        assert!(printed.contains("17"));
    }
}
