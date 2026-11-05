//! What Text mode makes of the lines recognition read: the text that goes on
//! the clipboard, one line per line read, joined by CRLF as Windows programs
//! paste it, how many lines that is, and the start of the first one for the
//! chip. Blank lines are not lines. The size the crop is read at is here too:
//! a crop past the engine's largest side is scaled down to fit, and a small
//! one is read at twice its size, where small glyphs read better.

/// A crop whose shorter side is under this, in pixels, is read at twice its
/// size, when twice its size still fits.
const SMALL_SIDE: u32 = 200;
/// How many characters of the first line the chip shows.
const PREVIEW_CHARACTERS: usize = 40;

/// The text read out of a crop.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RecognizedText {
    /// The lines, joined by CRLF.
    pub text: String,
    /// How many lines there are, at least one.
    pub lines: usize,
    /// The start of the first line, with "..." where more follows.
    pub preview: String,
}

/// The text of `lines`, or `None` when no line holds anything but spaces.
pub fn recognized(lines: &[String]) -> Option<RecognizedText> {
    let kept: Vec<&str> = lines.iter().map(|line| line.trim()).filter(|line| !line.is_empty()).collect();
    let first = kept.first()?;
    let mut preview: String = first.chars().take(PREVIEW_CHARACTERS).collect();
    if preview.len() < first.len() || kept.len() > 1 {
        preview.push_str("...");
    }
    Some(RecognizedText { text: kept.join("\r\n"), lines: kept.len(), preview })
}

/// The size a crop of `width` by `height` is read at, for an engine whose
/// largest side is `largest`: scaled down to fit past it, doubled when
/// small, and as it is otherwise. Never under one pixel a side.
pub fn recognition_size(width: u32, height: u32, largest: u32) -> (u32, u32) {
    let (width, height, largest) = (u64::from(width), u64::from(height), u64::from(largest.max(1)));
    let longer = width.max(height);
    let (width, height) = if longer > largest {
        (width * largest / longer, height * largest / longer)
    } else if width.min(height) < u64::from(SMALL_SIDE) && longer * 2 <= largest {
        (width * 2, height * 2)
    } else {
        (width, height)
    };
    // Every value here is at most `largest`, itself a `u32`.
    (width.max(1) as u32, height.max(1) as u32)
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{RecognizedText, recognition_size, recognized};

    fn lines(words: &[&str]) -> Vec<String> {
        words.iter().map(|word| (*word).to_owned()).collect()
    }

    #[test]
    fn lines_are_joined_by_crlf_and_counted_without_the_blank_ones() {
        let read = recognized(&lines(&["Every surface, line", "  ", "and signal"])).expect("two lines");
        assert_eq!(read.text, "Every surface, line\r\nand signal");
        assert_eq!(read.lines, 2);
        assert_eq!(read.preview, "Every surface, line...", "more follows");
        let one = recognized(&lines(&[" Total: 42 "])).expect("one line");
        assert_eq!(one, RecognizedText { text: "Total: 42".to_owned(), lines: 1, preview: "Total: 42".to_owned() });
    }

    #[test]
    fn nothing_but_spaces_is_nothing_found() {
        assert_eq!(recognized(&[]), None);
        assert_eq!(recognized(&lines(&["", "   ", "\t"])), None);
    }

    #[test]
    fn a_long_first_line_is_cut_on_a_character_for_the_preview() {
        let long = "\u{e9}".repeat(60);
        let read = recognized(std::slice::from_ref(&long)).expect("one line");
        assert_eq!(read.preview, format!("{}...", "\u{e9}".repeat(40)));
        assert_eq!(read.text, long, "the clipboard takes the whole line");
    }

    #[test]
    fn a_crop_past_the_largest_side_is_scaled_down_to_fit_and_keeps_its_shape() {
        assert_eq!(recognition_size(20000, 5000, 10000), (10000, 2500));
        assert_eq!(recognition_size(3000, 12000, 10000), (2500, 10000));
        assert_eq!(recognition_size(40000, 1, 10000), (10000, 1), "never under a pixel");
    }

    #[test]
    fn a_small_crop_is_read_at_twice_its_size_unless_that_would_not_fit() {
        assert_eq!(recognition_size(600, 30, 10000), (1200, 60), "one line of text");
        assert_eq!(recognition_size(199, 199, 10000), (398, 398));
        assert_eq!(recognition_size(200, 800, 10000), (200, 800), "not small");
        assert_eq!(recognition_size(6000, 40, 10000), (6000, 40), "twice would pass the largest side");
        assert_eq!(recognition_size(5000, 40, 10000), (10000, 80), "twice just reaches the largest side");
        assert_eq!(recognition_size(1920, 1080, 10000), (1920, 1080));
    }
}
