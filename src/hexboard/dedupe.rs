//! When two copies are one item: a SHA-256 over a tag and the content as
//! normalised for its format. Text, links and colours share one tag, so a key
//! does not change when the rules that tell them apart do. The keys are
//! stored, so what is hashed never changes between builds.

// -- Crate Imports --
use super::item::Item;
use crate::sha256::sha256;

const TAG_TEXT: u8 = 1;
const TAG_RICH: u8 = 2;
const TAG_IMAGE: u8 = 3;
const TAG_FILES: u8 = 4;

/// The markup of a rich text item: its HTML fragment, or its RTF when it
/// offered no HTML.
/// Its `Debug` form gives sizes in place of anything copied.
#[derive(Clone, Copy)]
pub enum Markup<'a> {
    Html(&'a [u8]),
    Rtf(&'a [u8]),
}

impl std::fmt::Debug for Markup<'_> {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Markup::Html(bytes) => write!(formatter, "Html({} bytes)", bytes.len()),
            Markup::Rtf(bytes) => write!(formatter, "Rtf({} bytes)", bytes.len()),
        }
    }
}

/// `text` with every line end a line feed, and without trailing white space or
/// NULs.
fn normalised(text: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(text.len());
    let mut bytes = text.iter().copied().peekable();
    while let Some(byte) = bytes.next() {
        if byte != b'\r' {
            out.push(byte);
        } else if bytes.peek() != Some(&b'\n') {
            out.push(b'\n');
        }
    }
    while out.last().is_some_and(|byte| byte.is_ascii_whitespace() || *byte == 0 || *byte == 0x0B) {
        out.pop();
    }
    out
}

/// The key of plain text, a link or a colour.
pub fn text_key(text: &str) -> [u8; 32] {
    let mut bytes = vec![TAG_TEXT];
    bytes.extend(normalised(text.trim_end().as_bytes()));
    sha256(&bytes)
}

/// The key of rich text: its markup and its plain alternative.
pub fn rich_key(markup: Markup<'_>, plain: &str) -> [u8; 32] {
    let (form, markup) = match markup {
        Markup::Html(bytes) => (b'h', normalised(bytes)),
        Markup::Rtf(bytes) => (b'r', normalised(bytes)),
    };
    let mut bytes = vec![TAG_RICH, form];
    // The length keeps markup and text from running into each other.
    bytes.extend((markup.len() as u64).to_le_bytes());
    bytes.extend(markup);
    bytes.extend(normalised(plain.trim_end().as_bytes()));
    sha256(&bytes)
}

/// The key of an image: its size and its decoded BGRA pixels, never the bytes
/// of an encoding. The pixels are hashed apart, so they are not copied.
pub fn image_key(width: u32, height: u32, pixels: &[u8]) -> [u8; 32] {
    let mut bytes = vec![TAG_IMAGE];
    bytes.extend(width.to_le_bytes());
    bytes.extend(height.to_le_bytes());
    bytes.extend(sha256(pixels));
    sha256(&bytes)
}

/// The key of a list of files: the UTF-16 paths in order, ASCII letters in
/// lower case since Windows matches paths ignoring case.
pub fn files_key(paths: &[Vec<u16>]) -> [u8; 32] {
    let mut bytes = vec![TAG_FILES];
    for path in paths {
        for &unit in path {
            let folded = u8::try_from(unit).map_or(unit, |byte| u16::from(byte.to_ascii_lowercase()));
            bytes.extend(folded.to_le_bytes());
        }
        bytes.extend([0, 0]);
    }
    sha256(&bytes)
}

/// Count a copy of an item already held: the first `is_it` accepts moves to
/// the front, used at `now`. Its pin, first copy time and content stay. False
/// when none is accepted.
pub fn move_to_front<Held: AsMut<Item>>(items: &mut [Held], is_it: impl Fn(&Held) -> bool, now: u64) -> bool {
    let Some(at) = items.iter().position(is_it) else {
        return false;
    };
    let item = items[at].as_mut();
    item.used = now;
    item.copies = item.copies.saturating_add(1);
    items[..=at].rotate_right(1);
    true
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{Markup, files_key, image_key, move_to_front, rich_key, text_key};
    use crate::hexboard::item::sample;

    fn wide(paths: &[&str]) -> Vec<Vec<u16>> {
        paths.iter().map(|path| path.encode_utf16().collect()).collect()
    }

    #[test]
    fn text_ignores_line_end_style_and_trailing_space_only() {
        let key = text_key("one\ntwo");
        for same in ["one\r\ntwo", "one\rtwo", "one\ntwo\r\n", "one\r\ntwo  \t\n\n"] {
            assert_eq!(text_key(same), key, "{same:?}");
        }
        for other in ["One\ntwo", "one\n two", " one\ntwo", "one\n\ntwo"] {
            assert_ne!(text_key(other), key, "{other:?}");
        }
    }

    #[test]
    fn rich_text_differs_by_fragment_and_by_plain_text() {
        let key = rich_key(Markup::Html(b"<b>x</b>"), "x");
        assert_eq!(rich_key(Markup::Html(b"<b>x</b>\r\n\0"), "x\r\n"), key);
        assert_ne!(rich_key(Markup::Html(b"<i>x</i>"), "x"), key);
        assert_ne!(rich_key(Markup::Html(b"<b>x</b>"), "y"), key);
        assert_ne!(rich_key(Markup::Rtf(b"<b>x</b>"), "x"), key);
        assert_ne!(rich_key(Markup::Html(b"ab"), "c"), rich_key(Markup::Html(b"a"), "bc"));
        assert_ne!(key, text_key("x"));
    }

    #[test]
    fn an_image_is_its_size_and_pixels() {
        let pixels = [1, 2, 3, 255, 4, 5, 6, 255];
        let key = image_key(2, 1, &pixels);
        assert_eq!(image_key(2, 1, &[1, 2, 3, 255, 4, 5, 6, 255]), key);
        assert_ne!(image_key(1, 2, &pixels), key);
        assert_ne!(image_key(2, 1, &[0; 8]), key);
    }

    #[test]
    fn files_ignore_ascii_case_and_keep_their_order() {
        let key = files_key(&wide(&[r"C:\A\b.txt", r"C:\c"]));
        assert_eq!(files_key(&wide(&[r"c:\a\B.TXT", r"c:\C"])), key);
        assert_ne!(files_key(&wide(&[r"C:\c", r"C:\A\b.txt"])), key);
        assert_ne!(files_key(&wide(&[r"C:\A\b.txtC:\c"])), key);
        assert_ne!(files_key(&wide(&["\u{c9}"])), files_key(&wide(&["\u{e9}"])));
    }

    #[test]
    fn the_stored_key_is_the_tagged_digest() {
        assert_eq!(text_key("abc"), crate::sha256::sha256(b"\x01abc"));
    }

    #[test]
    fn a_repeated_copy_moves_to_the_front_and_keeps_its_pin() {
        let mut items = vec![sample(1, 30), sample(2, 20), sample(3, 10)];
        items[2].pinned = true;
        assert!(move_to_front(&mut items, |item| item.key == [3; 32], 40));
        assert_eq!(items.iter().map(|item| item.id).collect::<Vec<_>>(), [3, 1, 2]);
        assert_eq!((items[0].used, items[0].copied, items[0].copies, items[0].pinned), (40, 10, 2, true));
        items[0].copies = u32::MAX;
        assert!(move_to_front(&mut items, |item| item.key == [3; 32], 50));
        assert_eq!(items[0].copies, u32::MAX);
        assert!(!move_to_front(&mut items, |item| item.key == [9; 32], 60));
    }
}
