//! The few lines of the notes the update card shows: the first sentence of
//! each of the first bullets of its first section.

// -- Crate Imports --
use super::note_lines::{NoteLine, note_lines};

const MOST_BULLETS: usize = 3;
const MOST_CHARACTERS: usize = 90;
const CUT_MARK: &str = "...";

/// Up to three bullets, each at most 90 characters; a longer one is cut after
/// a word and marked. Headings and bullets under a bullet are left out.
pub fn card_extract(notes: &str) -> Vec<String> {
    note_lines(notes)
        .skip_while(|line| matches!(line, NoteLine::Heading(_)))
        .take_while(|line| matches!(line, NoteLine::Bullet { .. }))
        .filter_map(|line| if let NoteLine::Bullet { depth: 0, text } = line { Some(first_sentence(text)) } else { None })
        .filter(|sentence| !sentence.is_empty())
        .take(MOST_BULLETS)
        .map(cut_at_a_word)
        .collect()
}

fn first_sentence(bullet: &str) -> &str {
    let sentence = bullet.split_once(". ").map_or(bullet, |(first, _)| first);
    // A colon announces the bullets under it.
    sentence.strip_suffix('.').unwrap_or(sentence).trim_end_matches([' ', ':'])
}

fn cut_at_a_word(text: &str) -> String {
    if text.chars().count() <= MOST_CHARACTERS {
        return text.to_owned();
    }
    let room = MOST_CHARACTERS - CUT_MARK.len();
    let end = text.char_indices().nth(room).map_or(text.len(), |(index, _)| index);
    // A space right after the room ends a whole word.
    let kept = if text[end..].starts_with(' ') {
        &text[..end]
    } else {
        text[..end].rsplit_once(' ').map_or(&text[..end], |(words, _)| words)
    };
    format!("{}{CUT_MARK}", kept.trim_end_matches([' ', ',', ';', ':']))
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::card_extract;

    #[test]
    fn the_first_sentences_of_the_first_three_bullets() {
        let notes = "- One thing. And more of it.\n- Another.\n\n- A third, with 1.4.0 in it\n- A fourth.";
        assert_eq!(card_extract(notes), ["One thing", "Another", "A third, with 1.4.0 in it"]);
        assert_eq!(card_extract("New\n- One.\n  - Under it.\n- Two.\n\nFixed\n- Three."), ["One", "Two"], "the first section's own");
        assert_eq!(card_extract("Only a heading\n"), Vec::<String>::new());
    }

    #[test]
    fn a_long_bullet_is_cut_after_a_word() {
        let extract = card_extract(&format!("- {}", "word, ".repeat(30)));
        assert_eq!(extract, [format!("{}word...", "word, ".repeat(13))]);
        assert!(extract[0].chars().count() <= 90);
        let unbroken = card_extract(&format!("- {}", "\u{E9}".repeat(100)));
        assert_eq!(unbroken, [format!("{}...", "\u{E9}".repeat(87))]);
        let exact = "a".repeat(90);
        assert_eq!(card_extract(&format!("- {exact}")), [exact]);
    }
}
