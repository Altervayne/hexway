//! What kind of item a copy is, from the formats it offers: files, then rich
//! text, then text, then image. Plain text that is one address or one colour
//! is a link or a colour; a web link copied as one `<a>` element with
//! its address as the text is a link too. The item keeps its derived kind, so a
//! changed rule raises `CLASSIFIER` and `reclassify` reads the kept text again.
//! Which text writes a colour is the caller's to say: the reader of colours
//! sits outside this module, and the tests here stand in for it.

// -- Crate Imports --
use super::item::{HEAD_CHARS, Kind};

/// The version of the rules that derive a kind from text.
pub const CLASSIFIER: u8 = 2;
const LONGEST_LINK: usize = 2048;
/// Longer text is never handed to the colour recognizer.
const LONGEST_COLOUR: usize = 64;

/// The formats one copy offers.
/// Its `Debug` form gives sizes in place of anything copied.
#[derive(Clone, Copy, Default)]
pub struct Offered<'a> {
    pub files: bool,
    /// The HTML fragment.
    pub html: Option<&'a str>,
    pub rtf: bool,
    pub text: Option<&'a str>,
    pub image: bool,
}

impl std::fmt::Debug for Offered<'_> {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Offered")
            .field("files", &self.files)
            .field("html_bytes", &self.html.map(str::len))
            .field("rtf", &self.rtf)
            .field("text_bytes", &self.text.map(str::len))
            .field("image", &self.image)
            .finish()
    }
}

/// The kind of a copy offering `offered`; `None` when there is nothing to
/// keep. `is_colour` says whether a short trimmed text writes a colour.
pub fn classify(offered: &Offered<'_>, is_colour: impl Fn(&str) -> bool) -> Option<Kind> {
    if offered.files {
        return Some(Kind::Files);
    }
    let text = offered.text.filter(|text| !text.trim().is_empty());
    // A browser's "Copy image" offers the image, its address as the text and
    // at most an HTML of that image alone. A spreadsheet cell holding an
    // address has visible HTML and stays rich text.
    let copied_image = offered.image
        && !offered.rtf
        && text.is_some_and(is_image_address)
        && offered.html.is_none_or(is_lone_image);
    // An address bar offers its link with the page's title or the address.
    let copied_link = !offered.rtf
        && text.is_some_and(is_web_address)
        && offered.html.is_some_and(is_lone_link);
    match text {
        _ if copied_image => Some(Kind::Image),
        _ if copied_link => Some(Kind::Link),
        Some(_) if offered.html.is_some() || offered.rtf => Some(Kind::Rich),
        Some(text) => Some(derived(text, is_colour)),
        None => offered.image.then_some(Kind::Image),
    }
}

/// The kind of a kept item under the present rules, from its head. Only a
/// kind derived from text can change, and not from a head that may be cut.
pub fn reclassify(kind: Kind, head: &str, is_colour: impl Fn(&str) -> bool) -> Kind {
    let from_text = matches!(kind, Kind::Text | Kind::Link | Kind::Colour);
    // A cut head ends at the cap, or one short of it before a space.
    if !from_text || head.chars().count() >= HEAD_CHARS - 1 {
        return kind;
    }
    derived(head, is_colour)
}

fn derived(text: &str, is_colour: impl Fn(&str) -> bool) -> Kind {
    let text = text.trim();
    if is_link(text) {
        Kind::Link
    } else if text.len() <= LONGEST_COLOUR && is_colour(text) {
        Kind::Colour
    } else {
        Kind::Text
    }
}

/// The part of the single token `text` after `scheme`, ignoring case.
fn after_scheme<'a>(text: &'a str, scheme: &str) -> Option<&'a str> {
    if text.contains(|character: char| character.is_whitespace() || character.is_control()) {
        return None;
    }
    let start = text.get(..scheme.len())?;
    start.eq_ignore_ascii_case(scheme).then(|| &text[scheme.len()..])
}

/// Whether the trimmed `text` is one web or mail address. One of a file, or of
/// any program's own scheme, is text: opening it could run something.
pub fn is_link(text: &str) -> bool {
    text.chars().take(LONGEST_LINK + 1).count() <= LONGEST_LINK
        && ["http://", "https://", "mailto:"]
            .iter()
            .any(|scheme| after_scheme(text, scheme).is_some_and(|rest| !rest.is_empty()))
}

fn is_web_address(text: &str) -> bool {
    let text = text.trim();
    is_link(text) && ["http://", "https://"].iter().any(|scheme| after_scheme(text, scheme).is_some())
}

fn is_image_address(text: &str) -> bool {
    let text = text.trim();
    ["http://", "https://", "file:", "data:image/"].iter().any(|scheme| after_scheme(text, scheme).is_some())
}

/// Whether `html` shows an image and no text of its own.
fn is_lone_image(html: &str) -> bool {
    let mut rest = html;
    let mut image = false;
    loop {
        let Some((text, tag)) = next_tag(&mut rest) else {
            return false;
        };
        if !text.trim().is_empty() {
            return false;
        }
        match tag {
            Some(tag) => image |= tag_name(tag).eq_ignore_ascii_case("img"),
            None => return image,
        }
    }
}

/// Whether `html` is one `<a>` element and nothing else but white space and
/// comments.
fn is_lone_link(html: &str) -> bool {
    let mut rest = html;
    let (mut opened, mut closed) = (false, false);
    loop {
        let Some((text, tag)) = next_tag(&mut rest) else {
            return false;
        };
        let inside = opened && !closed;
        if !inside && !text.trim().is_empty() {
            return false;
        }
        let Some(tag) = tag else {
            return closed;
        };
        let name = tag_name(tag);
        if tag.starts_with("!--") {
        } else if name.eq_ignore_ascii_case("a") {
            if opened {
                return false;
            }
            opened = true;
        } else if name.eq_ignore_ascii_case("/a") {
            if !inside {
                return false;
            }
            closed = true;
        } else if !inside {
            return false;
        }
    }
}

/// The text before the next tag or comment of `rest` and what that holds
/// between `<` and `>`, `None` at the end; `rest` moves past it. `None` for
/// one that never closes.
fn next_tag<'a>(rest: &mut &'a str) -> Option<(&'a str, Option<&'a str>)> {
    let Some((text, after)) = rest.split_once('<') else {
        return Some((std::mem::take(rest), None));
    };
    let end = if after.starts_with("!--") { after.find("-->").map(|at| at + 2) } else { tag_end(after) }?;
    *rest = &after[end + 1..];
    Some((text, Some(&after[..end])))
}

fn tag_name(tag: &str) -> &str {
    tag.split(|character: char| character.is_ascii_whitespace()).next().unwrap_or_default().trim_end_matches('/')
}

/// Where the tag `text` starts in closes: the first `>` outside quotes.
fn tag_end(text: &str) -> Option<usize> {
    let mut quote = None;
    for (at, byte) in text.bytes().enumerate() {
        match quote {
            Some(open) if byte == open => quote = None,
            Some(_) => {}
            None if byte == b'"' || byte == b'\'' => quote = Some(byte),
            None if byte == b'>' => return Some(at),
            None => {}
        }
    }
    None
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{CLASSIFIER, Kind, Offered, classify, reclassify};

    fn colour(text: &str) -> bool {
        text == "#F28C28"
    }

    fn of_text(text: &str) -> Option<Kind> {
        classify(&Offered { text: Some(text), ..Offered::default() }, colour)
    }

    #[test]
    fn one_address_is_a_link() {
        for text in ["http://a.example", " HTTPS://a.example/x?y=1\r\n", "mailto:a@b.c"] {
            assert_eq!(of_text(text), Some(Kind::Link), "{text:?}");
        }
        let longest = format!("https://{}", "a".repeat(2040));
        assert_eq!(of_text(&longest), Some(Kind::Link));
        for text in ["http://", "see http://a.b", "http://a.b\nmore", "ftp://a.b", "file:///C:/x", "ms-settings:about", "www.a.b", &format!("{longest}a")] {
            assert_eq!(of_text(text), Some(Kind::Text), "{text:?}");
        }
    }

    #[test]
    fn the_recognizer_decides_a_short_trimmed_text_is_a_colour() {
        assert_eq!(of_text(" #F28C28 \n"), Some(Kind::Colour));
        assert_eq!(of_text("#F28C2"), Some(Kind::Text));
        let seen = |text: &str| classify(&Offered { text: Some(text), ..Offered::default() }, |_| true);
        assert_eq!(seen(&"f".repeat(65)), Some(Kind::Text));
    }

    #[test]
    fn files_come_before_rich_text_before_text_before_image() {
        let all = Offered { files: true, html: Some("<b>x</b>"), rtf: true, text: Some("x"), image: true };
        assert_eq!(classify(&all, colour), Some(Kind::Files));
        // A spreadsheet: text, HTML, RTF and a picture of the cells.
        let cells = Offered { files: false, ..all };
        assert_eq!(classify(&cells, colour), Some(Kind::Rich));
        let cell_address = Offered { html: Some("<td>http://a.b</td>"), rtf: false, text: Some("http://a.b"), ..cells };
        assert_eq!(classify(&cell_address, colour), Some(Kind::Rich));
        assert_eq!(classify(&Offered { html: None, rtf: true, ..cells }, colour), Some(Kind::Rich));
        assert_eq!(classify(&Offered { html: None, rtf: false, ..cells }, colour), Some(Kind::Text));
    }

    #[test]
    fn a_browser_s_copied_image_stays_an_image() {
        let html = "<!--x--> <img src=\"http://a.b/c.png\" alt='a > b'>\r\n";
        for (html, text) in [
            (Some(html), Some("http://a.b/c.png")),
            (None, Some("data:image/png;base64,AAAA")),
            (Some(html), None),
            (Some(html), Some("  ")),
        ] {
            let offered = Offered { html, text, image: true, ..Offered::default() };
            assert_eq!(classify(&offered, colour), Some(Kind::Image), "{html:?} {text:?}");
        }
        let captioned = Offered { html: Some("<img src=x>caption"), text: Some("http://a.b"), image: true, ..Offered::default() };
        assert_eq!(classify(&captioned, colour), Some(Kind::Rich));
    }

    #[test]
    fn a_lone_link_is_a_link() {
        let kind = |html: &str, rtf: bool, text: &str| {
            classify(&Offered { html: Some(html), rtf, text: Some(text), ..Offered::default() }, colour)
        };
        let address = "https://a.example/page";
        for html in [
            "<a href=\"https://a.example/page\">https://a.example/page</a>",
            " <!--x--> <A HREF='https://a.example/page'>A page <b>title</b></a>\r\n<!--y-->",
        ] {
            assert_eq!(kind(html, false, address), Some(Kind::Link), "{html:?}");
            assert_eq!(kind(html, true, address), Some(Kind::Rich), "{html:?}");
            assert_eq!(kind(html, false, "A page title"), Some(Kind::Rich), "{html:?}");
            assert_eq!(kind(html, false, "mailto:a@b.c"), Some(Kind::Rich), "{html:?}");
        }
        for html in [
            "see <a href=x>this</a>",
            "<a href=x>this</a>.",
            "<p><a href=x>this</a></p>",
            "<a href=x>one</a><a href=y>two</a>",
            "<abbr>x</abbr>",
            "<a href=x>unclosed",
            "<a href=x>this</a><br",
        ] {
            assert_eq!(kind(html, false, address), Some(Kind::Rich), "{html:?}");
        }
    }

    #[test]
    fn a_copy_with_nothing_to_keep_has_no_kind() {
        for offered in [
            Offered::default(),
            Offered { text: Some(" \r\n"), ..Offered::default() },
            Offered { html: Some("<b></b>"), rtf: true, ..Offered::default() },
        ] {
            assert_eq!(classify(&offered, colour), None, "{offered:?}");
        }
    }

    #[test]
    fn a_new_rule_reads_the_kept_text_again() {
        assert_eq!(CLASSIFIER, 2, "a changed rule raises it");
        assert_eq!(reclassify(Kind::Link, "file:///C:/x", colour), Kind::Text);
        assert_eq!(reclassify(Kind::Text, "http://a.b", colour), Kind::Link);
        assert_eq!(reclassify(Kind::Link, "#F28C28", colour), Kind::Colour);
        assert_eq!(reclassify(Kind::Colour, "words", colour), Kind::Text);
        assert_eq!(reclassify(Kind::Rich, "http://a.b", colour), Kind::Rich);
        let cut = format!("http://{}", "a".repeat(505));
        assert_eq!(reclassify(Kind::Text, &cut, colour), Kind::Text);
    }
}
