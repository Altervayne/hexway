//! Physical lines into logical ones, at the byte level: a line break followed
//! by one space or tab joins the next line, the break and that one character
//! dropped. Exporters fold every 75 octets and split multi-byte characters
//! across a fold, so a line is decoded only once it is whole. A UTF-8
//! byte-order mark is skipped; a UTF-16 file with a mark is transcoded whole
//! first.

// -- Std Imports --
use std::borrow::Cow;

/// The longest logical line kept; a longer one is skipped whole.
pub const LINE_CAP: usize = 256 * 1024;

/// One logical line: where it starts, its bytes, and whether it ran past the
/// cap, in which case its bytes stop at the cap.
pub struct LogicalLine {
    /// From 1, the physical line it starts on.
    pub number: usize,
    pub bytes: Vec<u8>,
    pub too_long: bool,
}

/// The file's bytes as UTF-8, the byte-order mark gone.
pub fn without_mark(bytes: &[u8]) -> Cow<'_, [u8]> {
    let utf16 = |little_endian: bool| {
        let units: Vec<u16> = bytes[2..]
            .chunks_exact(2)
            .map(|pair| {
                if little_endian {
                    u16::from_le_bytes([pair[0], pair[1]])
                } else {
                    u16::from_be_bytes([pair[0], pair[1]])
                }
            })
            .collect();
        Cow::Owned(String::from_utf16_lossy(&units).into_bytes())
    };
    match bytes {
        [0xEF, 0xBB, 0xBF, rest @ ..] => Cow::Borrowed(rest),
        [0xFF, 0xFE, ..] => utf16(true),
        [0xFE, 0xFF, ..] => utf16(false),
        _ => Cow::Borrowed(bytes),
    }
}

/// The logical lines of `bytes`, in order.
pub struct LogicalLines<'a> {
    rest: &'a [u8],
    /// The physical line `rest` starts on.
    number: usize,
}

impl<'a> LogicalLines<'a> {
    pub fn new(bytes: &'a [u8]) -> LogicalLines<'a> {
        LogicalLines {
            rest: bytes,
            number: 1,
        }
    }

    /// The next physical line, its break and a carriage return before it
    /// gone.
    fn physical(&mut self) -> Option<&'a [u8]> {
        if self.rest.is_empty() {
            return None;
        }
        let (line, rest) = match self.rest.iter().position(|byte| *byte == b'\n') {
            Some(at) => (&self.rest[..at], &self.rest[at + 1..]),
            None => (self.rest, &self.rest[self.rest.len()..]),
        };
        self.rest = rest;
        self.number += 1;
        Some(line.strip_suffix(b"\r").unwrap_or(line))
    }

    fn continues(&self) -> bool {
        matches!(self.rest.first(), Some(b' ' | b'\t'))
    }
}

impl Iterator for LogicalLines<'_> {
    type Item = LogicalLine;

    fn next(&mut self) -> Option<LogicalLine> {
        let number = self.number;
        let first = self.physical()?;
        let mut line = LogicalLine {
            number,
            bytes: Vec::new(),
            too_long: false,
        };
        append(&mut line, first);
        while self.continues() {
            let Some(next) = self.physical() else {
                break;
            };
            append(&mut line, &next[1..]);
        }
        Some(line)
    }
}

/// Add `piece` to `line`, up to the cap.
fn append(line: &mut LogicalLine, piece: &[u8]) {
    let room = LINE_CAP.saturating_sub(line.bytes.len());
    if piece.len() > room {
        line.too_long = true;
    }
    line.bytes.extend_from_slice(&piece[..piece.len().min(room)]);
}

/// Whether the file opens as a calendar: after any blank lines, its first
/// line within the first 4 KB is `BEGIN:VCALENDAR`.
pub fn opens_as_calendar(bytes: &[u8]) -> bool {
    const SNIFF: usize = 4096;
    let head = &bytes[..bytes.len().min(SNIFF)];
    let start = head
        .iter()
        .position(|byte| !matches!(byte, b' ' | b'\t' | b'\r' | b'\n'))
        .unwrap_or(head.len());
    let opening = b"BEGIN:VCALENDAR";
    head[start..]
        .get(..opening.len())
        .is_some_and(|word| word.eq_ignore_ascii_case(opening))
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{LINE_CAP, LogicalLines, opens_as_calendar, without_mark};

    fn lines(bytes: &[u8]) -> Vec<(usize, String, bool)> {
        LogicalLines::new(bytes)
            .map(|line| {
                (
                    line.number,
                    String::from_utf8_lossy(&line.bytes).into_owned(),
                    line.too_long,
                )
            })
            .collect()
    }

    #[test]
    fn a_fold_inside_a_multibyte_character_joins_before_decoding() {
        // An e-acute is C3 A9; the exporter folded between its two bytes.
        let bytes = b"SUMMARY:Caf\xC3\r\n \xA9 cr\xC3\xA8me\r\nEND:VEVENT\r\n";
        assert_eq!(
            lines(bytes),
            [
                (1, "SUMMARY:Caf\u{e9} cr\u{e8}me".to_owned(), false),
                (3, "END:VEVENT".to_owned(), false)
            ]
        );
    }

    #[test]
    fn line_feeds_tabs_and_a_missing_last_break_all_read() {
        let bytes = b"DESCRIPTION:one\n\ttwo\n three\nUID:x";
        assert_eq!(
            lines(bytes),
            [
                (1, "DESCRIPTION:onetwothree".to_owned(), false),
                (4, "UID:x".to_owned(), false)
            ]
        );
    }

    #[test]
    fn a_line_past_the_cap_is_cut_and_marked() {
        let mut bytes = b"X:".to_vec();
        bytes.extend(std::iter::repeat_n(b'a', LINE_CAP));
        bytes.extend_from_slice(b"\r\n bbb\r\nUID:y\r\n");
        let read: Vec<_> = LogicalLines::new(&bytes).collect();
        assert_eq!(read.len(), 2);
        assert!(read[0].too_long && read[0].bytes.len() == LINE_CAP);
        assert!(!read[1].too_long);
    }

    #[test]
    fn marks_are_dropped_and_utf16_is_transcoded_whole() {
        let utf8 = b"\xEF\xBB\xBFBEGIN:VCALENDAR";
        assert_eq!(&*without_mark(utf8), b"BEGIN:VCALENDAR");
        let mut utf16: Vec<u8> = vec![0xFF, 0xFE];
        utf16.extend("BEGIN:VCALENDAR\r\nX:\u{e9}".encode_utf16().flat_map(u16::to_le_bytes));
        assert_eq!(&*without_mark(&utf16), "BEGIN:VCALENDAR\r\nX:\u{e9}".as_bytes());
        let mut big_endian: Vec<u8> = vec![0xFE, 0xFF];
        big_endian.extend("BEGIN:VCALENDAR".encode_utf16().flat_map(u16::to_be_bytes));
        assert!(opens_as_calendar(&without_mark(&big_endian)));
    }

    #[test]
    fn only_a_calendar_opening_passes_the_sniff() {
        assert!(opens_as_calendar(b"\r\n\r\n  begin:vcalendar\r\nVERSION:2.0"));
        assert!(!opens_as_calendar(b"BEGIN:VCARD\r\n"));
        assert!(!opens_as_calendar(b""));
        let mut late = vec![b'\n'; 5000];
        late.extend_from_slice(b"BEGIN:VCALENDAR");
        assert!(!opens_as_calendar(&late));
    }
}
