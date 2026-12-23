//! The "HTML Format" block: a text header of `Name:value` lines giving byte
//! offsets into the block, then UTF-8 HTML. The whole document is kept, since
//! styles and the enclosing tags of a table sit outside the fragment between
//! `StartFragment` and `EndFragment`; the fragment is where it lies inside.
//! `build` writes the same document behind a new header.

// -- Std Imports --
use std::ops::Range;

// -- Crate Imports --
use super::FormatError;

const START_HTML: &[u8] = b"StartHTML";
const END_HTML: &[u8] = b"EndHTML";
const START_FRAGMENT: &[u8] = b"StartFragment";
const END_FRAGMENT: &[u8] = b"EndFragment";
/// The most an offset of ten digits states.
const LARGEST_OFFSET: u64 = 9_999_999_999;

/// An HTML document and the part of it that was copied.
/// Its `Debug` form gives sizes in place of anything copied.
#[derive(Clone, PartialEq, Eq)]
pub struct Document<'a> {
    pub html: &'a str,
    /// The fragment's bytes in `html`.
    pub fragment: Range<usize>,
}

impl std::fmt::Debug for Document<'_> {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "Document({} bytes, fragment {:?})", self.html.len(), self.fragment)
    }
}

impl<'a> Document<'a> {
    /// The copied part; `None` when the range does not fall in the document.
    pub fn fragment_text(&self) -> Option<&'a str> {
        self.html.get(self.fragment.clone())
    }
}

/// The offsets a header states, and where it ends. The document's own two are
/// `None` when absent or not a number.
struct Header {
    html: Option<usize>,
    html_end: Option<usize>,
    start: usize,
    end: usize,
    length: usize,
}

/// The document of the block `bytes`: what `StartHTML` and `EndHTML` enclose
/// when both hold the fragment, else everything after the header up to a NUL.
/// A block cut after the fragment reads as far as it goes.
pub fn read(bytes: &[u8]) -> Result<Document<'_>, FormatError> {
    let header = read_header(bytes)?;
    let (start, end) = (header.start, header.end);
    if start > end || start < header.length {
        return Err(FormatError::Malformed);
    }
    let fragment = bytes.get(start..end).ok_or(FormatError::Truncated)?;
    std::str::from_utf8(fragment).map_err(|_| FormatError::Malformed)?;

    let stated = match (header.html, header.html_end) {
        (Some(from), Some(to)) if header.length <= from && from <= start && end <= to => {
            bytes.get(from..to).and_then(|part| Some((from, std::str::from_utf8(part).ok()?)))
        }
        _ => None,
    };
    let (from, html) = match stated {
        Some(found) => found,
        None => (header.length, rest_of(&bytes[header.length..], end - header.length)),
    };
    let fragment = start - from..end - from;
    // Offsets inside a character, or bytes before the fragment that are not
    // text.
    html.get(fragment.clone()).ok_or(FormatError::Malformed)?;
    Ok(Document { html, fragment })
}

/// The text of `rest` up to the first NUL at or after `fragment_end`, or to
/// the first byte that is not UTF-8.
fn rest_of(rest: &[u8], fragment_end: usize) -> &str {
    let nul = rest[fragment_end..].iter().position(|&byte| byte == 0);
    let rest = &rest[..nul.map_or(rest.len(), |at| fragment_end + at)];
    match std::str::from_utf8(rest) {
        Ok(text) => text,
        Err(error) => std::str::from_utf8(&rest[..error.valid_up_to()]).unwrap_or_default(),
    }
}

fn read_header(bytes: &[u8]) -> Result<Header, FormatError> {
    if !bytes.starts_with(b"Version:") {
        return Err(FormatError::Malformed);
    }
    let (mut html, mut html_end, mut start, mut end) = (None, None, None, None);
    let mut length = 0;
    // A line without its end is cut, and would state a smaller number.
    for line in bytes.split_inclusive(|&byte| byte == b'\n') {
        // The document may itself open like a header line.
        if start.is_some_and(|start| end.is_some() && (length >= start || html == Some(length))) {
            break;
        }
        let Some(text) = line.strip_suffix(b"\n") else {
            break;
        };
        let text = text.strip_suffix(b"\r").unwrap_or(text);
        let Some(colon) = text.iter().position(|&byte| byte == b':') else {
            break;
        };
        let (name, value) = (&text[..colon], &text[colon + 1..]);
        if name.is_empty() || !name.iter().all(u8::is_ascii_alphabetic) {
            break;
        }
        match name {
            START_HTML => html = html.or_else(|| offset(value).ok()),
            END_HTML => html_end = html_end.or_else(|| offset(value).ok()),
            START_FRAGMENT if start.is_none() => start = Some(offset(value)?),
            END_FRAGMENT if end.is_none() => end = Some(offset(value)?),
            _ => {}
        }
        length += line.len();
    }
    let (Some(start), Some(end)) = (start, end) else {
        return Err(FormatError::Truncated);
    };
    Ok(Header { html, html_end, start, end, length })
}

/// A decimal byte offset.
fn offset(digits: &[u8]) -> Result<usize, FormatError> {
    if digits.is_empty() {
        return Err(FormatError::Malformed);
    }
    digits.iter().try_fold(0usize, |value, &digit| {
        if !digit.is_ascii_digit() {
            return Err(FormatError::Malformed);
        }
        value
            .checked_mul(10)
            .and_then(|value| value.checked_add(usize::from(digit - b'0')))
            .ok_or(FormatError::Malformed)
    })
}

/// The block offering `document`; `None` when its fragment does not fall in it
/// or it is too long for the header.
pub fn build(document: &Document<'_>) -> Option<Vec<u8>> {
    document.fragment_text()?;
    let header = |offsets: [u64; 4]| {
        let [html, html_end, start, end] = offsets;
        format!(
            "Version:0.9\r\nStartHTML:{html:010}\r\nEndHTML:{html_end:010}\r\n\
             StartFragment:{start:010}\r\nEndFragment:{end:010}\r\n"
        )
    };
    // Every offset is ten digits, so the header's length does not depend on them.
    let html = header([0; 4]).len() as u64;
    let html_end = html.checked_add(document.html.len() as u64)?;
    if html_end > LARGEST_OFFSET {
        return None;
    }
    // The fragment falls inside the document, so neither sum passes its end.
    let start = html + document.fragment.start as u64;
    let end = html + document.fragment.end as u64;
    Some([&header([html, html_end, start, end]), document.html].concat().into_bytes())
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{Document, FormatError, Range, build, read};
    use crate::hexboard::dedupe::{Markup, rich_key};

    /// A table as a spreadsheet offers it: its tag and styles outside the
    /// fragment, with accented text on both sides of it.
    const BEFORE: &str = "<html>\r\n<head>\r\n<style>td{font-family:\"M\u{e9}ta\"}</style>\r\n</head>\r\n\
                          <body>\r\n<table>\r\n<!--StartFragment-->";
    const CELLS: &str = "\r\n <tr><td>caf\u{e9} \u{20ac}</td></tr>\r\n";
    const AFTER: &str = "<!--EndFragment-->\r\n</table><p>apr\u{e8}s</p>\r\n</body>\r\n</html>";

    fn sheet() -> String {
        format!("{BEFORE}{CELLS}{AFTER}")
    }

    fn document(html: &str) -> Document<'_> {
        let start = html.find(CELLS).unwrap();
        Document { html, fragment: start..start + CELLS.len() }
    }

    /// A block with `header` lines before the two fragment offsets, which are
    /// those of `part` in `html`.
    fn block(header: &str, html: &str, part: &str) -> Vec<u8> {
        let lines = |start: usize| {
            format!("Version:1.0\r\n{header}StartFragment:{start:010}\r\nEndFragment:{:010}\r\n", start + part.len())
        };
        let start = lines(0).len() + html.find(part).unwrap();
        format!("{}{html}", lines(start)).into_bytes()
    }

    #[test]
    fn a_table_keeps_its_tags_and_styles_through_a_read_and_a_build() {
        let html = sheet();
        let bytes = build(&document(&html)).unwrap();
        let read_back = read(&bytes).unwrap();
        assert_eq!(read_back, document(&html));
        assert_eq!(read_back.fragment_text(), Some(CELLS));
        assert_eq!(build(&read_back).unwrap(), bytes);
        let written = String::from_utf8(bytes).unwrap();
        let stated = |name: &str| {
            let at = written.find(name).unwrap() + name.len() + 1;
            written[at..at + 10].parse::<usize>().unwrap()
        };
        assert_eq!(&written[stated("StartHTML")..stated("EndHTML")], html);
        assert_eq!(&written[stated("StartFragment")..stated("EndFragment")], CELLS);
    }

    #[test]
    fn the_same_cells_in_another_document_have_one_key() {
        let html = sheet();
        let other = html.replace("M\u{e9}ta", "Other");
        let key = |html: &str| {
            let bytes = build(&document(html)).unwrap();
            rich_key(Markup::Html(read(&bytes).unwrap().fragment_text().unwrap().as_bytes()), "x")
        };
        assert_eq!(key(&html), key(&other));
    }

    #[test]
    fn the_document_offsets_are_used_only_when_they_hold_the_fragment() {
        let html = sheet();
        let whole = |header: &str, tail: &str| {
            let bytes = block(header, &format!("{html}{tail}"), CELLS);
            assert_eq!(read(&bytes), Ok(document(&html)), "{header:?}");
        };
        for header in [
            "",
            "StartHTML:-1\r\nEndHTML:-1\r\n",
            "StartHTML:0\r\nEndHTML:999999\r\n",
            "StartHTML:999999\r\nEndHTML:5\r\n",
            "SourceURL:http://a.example/x\r\n",
        ] {
            whole(header, "");
            whole(header, "\0\0junk");
        }
        let source = block("SourceURL:http://a.example\r\n", &html, CELLS);
        assert!(!String::from_utf8(build(&read(&source).unwrap()).unwrap()).unwrap().contains("SourceURL"));
    }

    #[test]
    fn a_document_offset_pair_may_leave_out_what_surrounds_it() {
        let html = "<i>x</i>";
        let lines = |at: usize| {
            format!(
                "Version:0.9\nStartHTML:{:05}\nEndHTML:{:05}\nStartFragment:{:05}\nEndFragment:{:05}\n",
                at + 2,
                at + 2 + html.len(),
                at + 5,
                at + 6
            )
        };
        let bytes = format!("{}\r\n{html}tail", lines(lines(0).len()));
        let read_back = read(bytes.as_bytes()).unwrap();
        assert_eq!((read_back.html, read_back.fragment_text()), (html, Some("x")));
    }

    #[test]
    fn a_document_opening_like_a_header_line_is_not_taken_for_one() {
        let document = Document { html: "Note:\nx", fragment: 6..7 };
        assert_eq!(read(&build(&document).unwrap()), Ok(document));
    }

    #[test]
    fn a_block_cut_at_any_byte_reads_only_past_the_fragment() {
        let html = sheet();
        let bytes = build(&document(&html)).unwrap();
        let header = bytes.len() - html.len();
        let needed = header + document(&html).fragment.end;
        for length in 0..bytes.len() {
            let cut = read(&bytes[..length]);
            assert_eq!(cut.is_ok(), length >= needed, "{length} of {}: {cut:?}", bytes.len());
            if let Ok(cut) = cut {
                assert_eq!(cut.fragment_text(), Some(CELLS));
                assert!(html.starts_with(cut.html) && cut.html.len() + 1 >= length - header, "{length}");
            }
        }
    }

    #[test]
    fn a_damaged_byte_never_panics() {
        let bytes = build(&Document { html: "<p>\u{e9}</p>", fragment: 3..5 }).unwrap();
        for at in 0..bytes.len() {
            for value in [0, b'\n', b':', b'9', b'<', 0x80, 0xFF] {
                let mut damaged = bytes.clone();
                damaged[at] = value;
                let _ = read(&damaged);
            }
        }
    }

    #[test]
    fn offsets_outside_the_block_or_the_text_are_refused() {
        let lines = |start: &str, end: &str| format!("Version:1.0\r\nStartFragment:{start}\r\nEndFragment:{end}\r\n<p>");
        let huge = "9".repeat(40);
        for (start, end, error) in [
            ("60", "999999", FormatError::Truncated),
            ("9", "8", FormatError::Malformed),
            ("0", "8", FormatError::Malformed),
            ("-1", "8", FormatError::Malformed),
            ("", "8", FormatError::Malformed),
            ("0", huge.as_str(), FormatError::Malformed),
        ] {
            assert_eq!(read(lines(start, end).as_bytes()), Err(error), "{start} {end}");
        }
        let split = build(&Document { html: "\u{e9}", fragment: 0..2 }).unwrap();
        let text = String::from_utf8(split).unwrap();
        let at = text.len() - 2;
        let inside = text.replace(&format!("StartFragment:{at:010}"), &format!("StartFragment:{:010}", at + 1));
        assert_eq!(read(inside.as_bytes()), Err(FormatError::Malformed));
        assert_eq!(read(b"StartFragment:0\r\n"), Err(FormatError::Malformed));
        for fragment in [1..2, 0..3, Range { start: 2, end: 0 }] {
            assert_eq!(build(&Document { html: "\u{e9}", fragment }), None);
        }
    }
}
