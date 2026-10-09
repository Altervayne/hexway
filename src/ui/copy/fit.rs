//! Fitting a sentence that holds a name into a width: the name is trimmed,
//! never the sentence around it, so a question keeps its "?" and a line its
//! count however long the name runs.

/// The trim mark a shortened name ends with.
const TRIM_MARK: char = '\u{2026}';

/// `sentence(value)` with `value` cut short, with a trim mark, until the whole
/// fits in `width` by `measure`. When even an empty value does not fit, the
/// sentence keeps a lone trim mark and the caller's own trimming applies.
pub fn fit_value(
    value: &str,
    width: f32,
    sentence: impl Fn(&str) -> String,
    measure: impl Fn(&str) -> f32,
) -> String {
    let whole = sentence(value);
    if measure(&whole) <= width {
        return whole;
    }
    let characters: Vec<char> = value.chars().collect();
    let shortened = |kept: usize| {
        let mut cut: String = characters[..kept].iter().collect();
        cut.truncate(cut.trim_end().len());
        cut.push(TRIM_MARK);
        sentence(&cut)
    };
    // The longest prefix that fits, found by halving: widths grow with length.
    let (mut fits, mut too_long) = (0, characters.len());
    while too_long - fits > 1 {
        let middle = (fits + too_long) / 2;
        if measure(&shortened(middle)) <= width {
            fits = middle;
        } else {
            too_long = middle;
        }
    }
    shortened(fits)
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::fit_value;

    fn measure(text: &str) -> f32 {
        text.chars().count() as f32
    }

    #[test]
    fn the_name_trims_and_the_question_mark_stays() {
        let sentence = |name: &str| format!("Run {name}?");
        assert_eq!(fit_value("Work", 20.0, sentence, measure), "Run Work?");
        let fitted = fit_value("A very long routine name", 12.0, sentence, measure);
        assert_eq!(fitted, "Run A very\u{2026}?");
        assert!(measure(&fitted) <= 12.0);
        assert_eq!(
            fit_value("Anything", 3.0, sentence, measure),
            "Run \u{2026}?"
        );
    }

    #[test]
    fn a_count_after_the_name_survives_the_trim() {
        let line = |label: &str| format!("waiting for {label} (12 s)");
        let fitted = fit_value("File Explorer", 24.0, line, measure);
        assert!(fitted.ends_with("(12 s)"), "{fitted}");
    }
}
