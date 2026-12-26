//! A file's name in a slot: on one line or two, and too long for two, cut in
//! its middle so its ending always shows.

const CUT: char = '\u{2026}';

/// The longest part of `characters` that fits `room`, from its start.
fn fits(characters: &[char], room: f32, measure: &dyn Fn(&str) -> f32, text: impl Fn(&[char], usize) -> String) -> usize {
    let (mut low, mut high) = (0, characters.len());
    while low < high {
        let middle = (low + high).div_ceil(2);
        if measure(&text(characters, middle)) <= room {
            low = middle;
        } else {
            high = middle - 1;
        }
    }
    low
}

/// `name` on lines no wider than `room` by `measure`.
pub(super) fn name_lines(name: &str, room: f32, measure: &dyn Fn(&str) -> f32) -> (String, Option<String>) {
    if measure(name) <= room {
        return (name.to_owned(), None);
    }
    let characters: Vec<char> = name.chars().collect();
    let text = |part: &[char]| part.iter().collect::<String>().trim().to_owned();
    let first = fits(&characters, room, measure, |all, kept| text(&all[..kept])).max(1);
    // After a word where one ends, else where the line is full.
    let word = characters[..first].iter().rposition(|character| matches!(character, ' ' | '-' | '_')).map(|at| at + 1);
    for at in word.into_iter().chain([first]) {
        let rest = text(&characters[at..]);
        if measure(&rest) <= room {
            return (text(&characters[..at]), Some(rest));
        }
    }
    let last = fits(&characters, room, measure, |all, kept| format!("{CUT}{}", text(&all[all.len() - kept..])));
    (text(&characters[..first]), Some(format!("{CUT}{}", text(&characters[characters.len() - last..]))))
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::name_lines;

    fn ten(text: &str) -> f32 {
        text.chars().count() as f32 * 10.0
    }

    fn lines(name: &str) -> (String, String) {
        let (first, second) = name_lines(name, 100.0, &ten);
        assert!(ten(&first) <= 100.0 && second.as_deref().is_none_or(|second| ten(second) <= 100.0), "{name}: {first} / {second:?}");
        (first, second.unwrap_or_default())
    }

    #[test]
    fn a_name_takes_a_second_line_after_a_word_when_it_can() {
        assert_eq!(lines("a.txt"), ("a.txt".to_owned(), String::new()));
        assert_eq!(lines("Q4 budget 26.xlsx"), ("Q4 budget".to_owned(), "26.xlsx".to_owned()));
        assert_eq!(lines("abcdefghijklm.png"), ("abcdefghij".to_owned(), "klm.png".to_owned()));
    }

    #[test]
    fn a_name_of_any_length_shows_its_ending() {
        for name in ["invoice for the month of December 2026.pdf.exe", &format!("{}.exe", "x".repeat(250)), "one word and then some more words.exe"] {
            let (_, last) = lines(name);
            assert!(last.ends_with(".exe"), "{name}: {last}");
        }
        assert_eq!(lines(&format!("photo.png{}.scr", " ".repeat(60))).1, ".scr", "however far it was pushed");
    }
}
