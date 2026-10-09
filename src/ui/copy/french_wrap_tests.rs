//! French wraps cleanly: every space before `: ; ! ?` and between a number and
//! its unit is a no-break space once the catalog loads, and wrapped with the
//! real fonts at every width from 40 to 400, no line starts with a mark and no
//! unit is split from its number.

// -- Crate Imports --
use crate::locale::Catalog;
use crate::render::{RenderDevice, TextStyle};
use crate::ui::controls::wrap;

/// The marks French sets apart with a no-break space.
const MARKS: [char; 4] = [':', ';', '!', '?'];
/// The units a number keeps beside it.
const UNITS: [&str; 11] = ["s", "ms", "K", "M", "G", "Ko", "Mo", "Go", "%", "px", "DIP"];

/// The word at the start of `text`.
fn first_word(text: &str) -> &str {
    let end = text
        .find(|character: char| !(character.is_alphanumeric() || character == '%'))
        .unwrap_or(text.len());
    &text[..end]
}

/// The placeholders that hold a number.
const NUMBERS: [&str; 3] = ["{count}", "{value}", "{number}"];

/// Whether `text` ends with a number: a digit, or a number's placeholder.
fn ends_with_number(text: &str) -> bool {
    text.ends_with(|character: char| character.is_ascii_digit())
        || NUMBERS.iter().any(|number| text.ends_with(number))
}

/// Whether `text` starts with a unit, as a word of its own: "s", never the
/// "s" of "s'est".
fn starts_with_unit(text: &str) -> bool {
    let word = first_word(text);
    let boundary = !text[word.len()..].starts_with(['\'', '\u{2019}']);
    boundary && UNITS.contains(&word)
}

#[test]
fn french_keeps_marks_and_units_with_what_they_follow() {
    let french = Catalog::bundled("fr").expect("bundled");
    for (key, text) in french.every_text() {
        let characters: Vec<char> = text.chars().collect();
        for (index, pair) in characters.windows(2).enumerate() {
            assert!(
                !(pair[0] == ' ' && MARKS.contains(&pair[1])),
                "fr {key} {text:?}: a plain space before {:?}",
                pair[1]
            );
            let before: String = characters[..index].iter().collect();
            let after: String = characters[index + 1..].iter().collect();
            assert!(
                !(pair[0] == ' ' && ends_with_number(&before) && starts_with_unit(&after)),
                "fr {key} {text:?}: a plain space between a number and its unit"
            );
        }
    }
}

#[test]
fn french_wraps_never_start_a_line_with_a_mark_or_a_unit() {
    let device = RenderDevice::new().expect("a render device");
    let context = device.text_core().measure_context();
    let caption = |text: &str| context.measure_text(text, TextStyle::Caption).width;
    let french = Catalog::bundled("fr").expect("bundled");
    for (key, text) in french.every_text() {
        if !text.contains(' ') && !text.contains('\u{a0}') {
            continue;
        }
        for width in (40..=400).step_by(4) {
            let lines = wrap(&caption, &text, width as f32);
            for pair in lines.windows(2) {
                let next = pair[1].trim_start_matches('\u{a0}');
                assert!(
                    !next.starts_with(MARKS),
                    "fr {key} at {width}: a line starts with a mark: {lines:?}"
                );
                assert!(
                    !(ends_with_number(pair[0].trim_end()) && starts_with_unit(next)),
                    "fr {key} at {width}: a unit left its number: {lines:?}"
                );
            }
        }
    }
}
