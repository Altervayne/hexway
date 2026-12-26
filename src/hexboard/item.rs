//! One item of the history: its kind, its dedupe key, when it was copied and
//! last used, the app it came from and the little of it kept for the list.
//! Times are UTC milliseconds since 1970.

/// The characters of text kept for the list and for search.
pub const HEAD_CHARS: usize = 512;
/// The file names kept for the list and for search.
pub const FILE_NAMES_KEPT: usize = 8;
const LONGEST_SOURCE_NAME: usize = 260;

/// What an item is. `Link` and `Colour` are read out of plain text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Text,
    Rich,
    Image,
    Files,
    Link,
    Colour,
}

/// Its `Debug` form gives sizes in place of anything copied.
#[derive(Clone, PartialEq, Eq)]
pub struct Item {
    pub id: u64,
    pub kind: Kind,
    pub key: [u8; 32],
    /// When it was first copied.
    pub copied: u64,
    /// When it was last copied or pasted.
    pub used: u64,
    /// How many times it was copied.
    pub copies: u32,
    /// The program file name it came from, when known.
    pub source: Option<String>,
    pub pinned: bool,
    /// Its stored size; rich text counts its whole HTML document.
    pub bytes: u64,
    /// The start of its text, as `head_of` writes it; empty without text.
    pub head: String,
    /// The first file names of a files item.
    pub names: Vec<String>,
    /// The pixel width and height of an image.
    pub dimensions: Option<(u32, u32)>,
}

// A list may hold its items inside entries of its own.
impl AsRef<Item> for Item {
    fn as_ref(&self) -> &Item {
        self
    }
}

impl AsMut<Item> for Item {
    fn as_mut(&mut self) -> &mut Item {
        self
    }
}

impl std::fmt::Debug for Item {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Item")
            .field("id", &self.id)
            .field("kind", &self.kind)
            .field("bytes", &self.bytes)
            .field("head_bytes", &self.head.len())
            .field("names", &self.names.len())
            .finish_non_exhaustive()
    }
}

/// The first `HEAD_CHARS` characters of `text` on one line: each run of white
/// space and control characters is one space, and none leads or trails.
pub fn head_of(text: &str) -> String {
    let mut head = String::new();
    let mut length = 0;
    let mut gap = false;
    for character in text.chars() {
        if character.is_whitespace() || character.is_control() {
            gap = length > 0;
            continue;
        }
        if length + usize::from(gap) >= HEAD_CHARS {
            break;
        }
        if std::mem::take(&mut gap) {
            head.push(' ');
            length += 1;
        }
        head.push(character);
        length += 1;
    }
    head
}

/// The program file name in `path`, a file name or a whole path; `None` when
/// there is no usable one.
pub fn source_name(path: &str) -> Option<String> {
    let name = path.rsplit(['\\', '/']).next()?.trim();
    let usable = !name.is_empty()
        && name.chars().count() <= LONGEST_SOURCE_NAME
        && !name.chars().any(char::is_control);
    usable.then(|| name.to_owned())
}

/// The name an app is shown by: its program file name without the ending.
pub fn app_name(source: &str) -> &str {
    let ending = source.len().checked_sub(4).filter(|at| source.is_char_boundary(*at) && source[*at..].eq_ignore_ascii_case(".exe"));
    ending.filter(|at| *at > 0).map_or(source, |at| &source[..at])
}

/// The names of the first files of `paths`, each path in UTF-16.
pub fn names_of(paths: &[Vec<u16>]) -> Vec<String> {
    let name = |path: &Vec<u16>| {
        let text = String::from_utf16_lossy(path);
        let trimmed = text.trim_end_matches(['\\', '/']);
        head_of(trimmed.rsplit(['\\', '/']).next().unwrap_or_default())
    };
    paths.iter().take(FILE_NAMES_KEPT).map(name).collect()
}

/// A bare item for the tests of this module's neighbours.
#[cfg(test)]
pub(super) fn sample(id: u64, used: u64) -> Item {
    Item {
        id,
        kind: Kind::Text,
        key: [id as u8; 32],
        copied: used,
        used,
        copies: 1,
        source: None,
        pinned: false,
        bytes: 1,
        head: String::new(),
        names: Vec::new(),
        dimensions: None,
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{HEAD_CHARS, Item, app_name, head_of, names_of, sample, source_name};
    use crate::hexboard::classify::Offered;
    use crate::hexboard::dedupe::Markup;
    use crate::hexboard::formats::dib::Image;
    use crate::hexboard::formats::html_format::Document;
    use crate::hexboard::search::Haystack;

    #[test]
    fn a_debug_line_gives_sizes_and_nothing_copied() {
        let private = "zebra".to_owned();
        let item = Item { source: Some(private.clone()), head: private.clone(), names: vec![private], ..sample(42, 1) };
        let shown = format!("{item:?}");
        assert!(!shown.contains("zebra"), "{shown}");
        assert!(shown.contains("id: 42") && shown.contains("kind: Text") && shown.contains("head_bytes: 5"), "{shown}");
    }

    #[test]
    fn nothing_that_holds_a_copy_shows_it_in_a_debug_line() {
        const PRIVATE: &str = "zebra";
        let bytes = PRIVATE.as_bytes();
        let item = Item { head: PRIVATE.to_owned(), names: vec![PRIVATE.to_owned()], ..sample(42, 1) };
        let shown = [
            format!("{:?}", Document { html: PRIVATE, fragment: 0..5 }),
            format!("{:?}", Offered { html: Some(PRIVATE), text: Some(PRIVATE), ..Offered::default() }),
            format!("{:?} {:?}", Markup::Html(bytes), Markup::Rtf(bytes)),
            format!("{:?}", Image { width: 1, height: 1, pixels: bytes.to_vec() }),
            format!("{:?}", Haystack::of(&item)),
        ];
        for (line, size) in shown.iter().zip(["5 bytes", "Some(5)", "5 bytes", "5 bytes", "11 bytes"]) {
            // Bytes would show as numbers, the first one 122.
            assert!(!line.contains(PRIVATE) && !line.contains("122"), "{line}");
            assert!(line.contains(size), "{line}");
        }
    }

    #[test]
    fn a_head_is_one_line_of_at_most_512_characters() {
        assert_eq!(head_of("  one\r\n\ttwo \u{0}\u{7} three  "), "one two three");
        assert_eq!(head_of(" \n "), "");
        assert_eq!(head_of(&"\u{e9}".repeat(600)).chars().count(), HEAD_CHARS);
        let spaced = head_of(&"a ".repeat(600));
        assert_eq!((spaced.chars().count(), spaced.ends_with('a')), (HEAD_CHARS - 1, true));
    }

    #[test]
    fn a_source_is_a_file_name_or_nothing() {
        assert_eq!(source_name(r"C:\Program Files\App\app.exe").as_deref(), Some("app.exe"));
        assert_eq!(source_name("chrome.exe").as_deref(), Some("chrome.exe"));
        for path in ["", r"C:\tools\", "a\u{1}.exe", &"a".repeat(261)] {
            assert_eq!(source_name(path), None, "{path:?}");
        }
    }

    #[test]
    fn an_app_is_named_without_its_ending() {
        for (source, name) in [("Quill.EXE", "Quill"), ("notepad.exe", "notepad"), ("exe", "exe"), (".exe", ".exe"), ("caf\u{e9}s", "caf\u{e9}s")] {
            assert_eq!(app_name(source), name);
        }
    }

    #[test]
    fn file_names_are_the_first_eight_last_components() {
        let wide = |path: &str| path.encode_utf16().collect::<Vec<u16>>();
        let mut paths = vec![wide(r"C:\a\b.txt"), wide(r"C:\a\folder\"), wide(r"D:\")];
        paths.extend((0..9).map(|number| wide(&format!("f{number}"))));
        let names = names_of(&paths);
        assert_eq!(names.len(), 8);
        assert_eq!(names[..3], ["b.txt", "folder", "D:"]);
    }
}
