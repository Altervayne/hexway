//! The byte decoder in front of the INI reader. Sniffs the byte-order mark,
//! reads UTF-8 (with or without a BOM) and UTF-16 (little or big endian, with a
//! BOM), and splits the result into lines on `\r\n`, `\n`, or a lone `\r`. Each
//! line decodes on its own, so an invalid byte damages only its own line and the
//! reader decides what that line costs. Damage is recorded exactly, by where it
//! sits in the line: a U+FFFD the file really contains is ordinary text, and a
//! bad byte in a trailing comment never touches the data before it. UTF-32 and
//! text with NUL bytes are refused whole.

// -- Std Imports --
use std::ops::Range;

// ###########
// # Decoder #
// ###########

// The byte-order marks, sniffed in this order: the UTF-32 little-endian mark
// begins with the UTF-16 little-endian one, so UTF-32 is tested first.
const UTF32_LITTLE_ENDIAN_BYTE_ORDER_MARK: &[u8] = &[0xFF, 0xFE, 0x00, 0x00];
const UTF32_BIG_ENDIAN_BYTE_ORDER_MARK: &[u8] = &[0x00, 0x00, 0xFE, 0xFF];
const UTF8_BYTE_ORDER_MARK: &[u8] = &[0xEF, 0xBB, 0xBF];
const UTF16_LITTLE_ENDIAN_BYTE_ORDER_MARK: &[u8] = &[0xFF, 0xFE];
const UTF16_BIG_ENDIAN_BYTE_ORDER_MARK: &[u8] = &[0xFE, 0xFF];

const CARRIAGE_RETURN: u8 = b'\r';
const LINE_FEED: u8 = b'\n';

/// The encoding a file was read in, named in the message for an undecodable line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum TextEncoding {
    Utf8,
    Utf16LittleEndian,
    Utf16BigEndian,
}

/// One line of the file. Each sequence that failed to decode becomes a U+FFFD
/// whose byte range in `text` is recorded, so the ASCII structure still
/// classifies and the reader can tell whether the damage touches the part of
/// the line that carries data.
#[derive(Clone, Debug, Default)]
pub(super) struct DecodedLine {
    pub(super) text: String,
    damaged_ranges: Vec<Range<usize>>,
}

impl DecodedLine {
    /// A line Hexway writes itself: valid by construction.
    pub(super) fn from_text(text: String) -> DecodedLine {
        DecodedLine {
            text,
            damaged_ranges: Vec::new(),
        }
    }

    /// Append a U+FFFD standing in for a sequence that failed to decode.
    fn push_damage(&mut self) {
        let start = self.text.len();
        self.text.push(char::REPLACEMENT_CHARACTER);
        self.damaged_ranges.push(start..self.text.len());
    }

    /// Whether every byte of the line decoded.
    pub(super) fn is_valid(&self) -> bool {
        self.damaged_ranges.is_empty()
    }

    /// Whether any damage falls inside `part`, a slice of `text`. A `part` that
    /// is not a slice of `text` counts as damaged whenever the line is.
    pub(super) fn is_damaged_within(&self, part: &str) -> bool {
        let start = part.as_ptr().addr().checked_sub(self.text.as_ptr().addr());
        let end = start.and_then(|start| start.checked_add(part.len()));
        match (start, end) {
            (Some(start), Some(end)) if end <= self.text.len() => self
                .damaged_ranges
                .iter()
                .any(|damaged| damaged.start < end && start < damaged.end),
            _ => !self.is_valid(),
        }
    }
}

/// The decoded file: line N is `lines[N - 1]`.
#[derive(Debug)]
pub(super) struct DecodedText {
    pub(super) encoding: TextEncoding,
    pub(super) lines: Vec<DecodedLine>,
}

/// A file the decoder refuses whole. The only fallible step in the loader, and
/// deliberately NOT composed into `crate::Error`: a `load(path)?` cannot
/// compile, so a bad config can never abort startup and the loader must turn
/// this into defaults by hand.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum UndecodableFile {
    Utf32,
    // UTF-16 without a byte-order mark, or not a text file. Decoding it as UTF-8
    // would report every line with doubled line numbers.
    ContainsNul,
}

/// Decode a whole file into lines, stripping exactly one byte-order mark.
pub(super) fn decode(bytes: &[u8]) -> Result<DecodedText, UndecodableFile> {
    if bytes.starts_with(UTF32_LITTLE_ENDIAN_BYTE_ORDER_MARK)
        || bytes.starts_with(UTF32_BIG_ENDIAN_BYTE_ORDER_MARK)
    {
        return Err(UndecodableFile::Utf32);
    }
    let (encoding, lines) = if let Some(rest) = bytes.strip_prefix(UTF8_BYTE_ORDER_MARK) {
        (TextEncoding::Utf8, decode_utf8(rest)?)
    } else if let Some(rest) = bytes.strip_prefix(UTF16_LITTLE_ENDIAN_BYTE_ORDER_MARK) {
        (
            TextEncoding::Utf16LittleEndian,
            decode_utf16(rest, u16::from_le_bytes),
        )
    } else if let Some(rest) = bytes.strip_prefix(UTF16_BIG_ENDIAN_BYTE_ORDER_MARK) {
        (
            TextEncoding::Utf16BigEndian,
            decode_utf16(rest, u16::from_be_bytes),
        )
    } else {
        (TextEncoding::Utf8, decode_utf8(bytes)?)
    };
    Ok(DecodedText { encoding, lines })
}

/// Split UTF-8 bytes into lines and decode each one. Safe to split first: `\r`
/// and `\n` never occur inside a multibyte sequence.
fn decode_utf8(bytes: &[u8]) -> Result<Vec<DecodedLine>, UndecodableFile> {
    if bytes.contains(&0) {
        return Err(UndecodableFile::ContainsNul);
    }
    let lines = split_lines(bytes, CARRIAGE_RETURN, LINE_FEED)
        .into_iter()
        .map(decode_utf8_line)
        .collect();
    Ok(lines)
}

/// Decode one line of UTF-8, replacing each invalid sequence exactly as
/// `String::from_utf8_lossy` does.
fn decode_utf8_line(bytes: &[u8]) -> DecodedLine {
    let mut line = DecodedLine::default();
    for chunk in bytes.utf8_chunks() {
        line.text.push_str(chunk.valid());
        if !chunk.invalid().is_empty() {
            line.push_damage();
        }
    }
    line
}

/// Pair the bytes into code units, split them into lines, and decode each line.
/// Safe to split first: the units for `\r` and `\n` are never surrogate halves.
/// A NUL unit or an unpaired surrogate invalidates only its own line, and a
/// stray final byte (an odd length) invalidates the line it would have ended.
fn decode_utf16(bytes: &[u8], unit_from_bytes: fn([u8; 2]) -> u16) -> Vec<DecodedLine> {
    let pairs = bytes.chunks_exact(2);
    let stray_byte = !pairs.remainder().is_empty();
    let units: Vec<u16> = pairs
        .map(|pair| unit_from_bytes([pair[0], pair[1]]))
        .collect();

    let mut lines: Vec<DecodedLine> =
        split_lines(&units, u16::from(CARRIAGE_RETURN), u16::from(LINE_FEED))
            .into_iter()
            .map(decode_utf16_line)
            .collect();

    if stray_byte {
        // After a final terminator the stray byte starts a line of its own;
        // otherwise it belongs to the last line.
        let ends_with_terminator = units.last().is_none_or(|unit| {
            *unit == u16::from(CARRIAGE_RETURN) || *unit == u16::from(LINE_FEED)
        });
        match lines.last_mut() {
            Some(last_line) if !ends_with_terminator => last_line.push_damage(),
            _ => {
                let mut stray_line = DecodedLine::default();
                stray_line.push_damage();
                lines.push(stray_line);
            }
        }
    }
    lines
}

/// Decode one line of UTF-16 units, replacing each bad unit rather than failing
/// the line outright.
fn decode_utf16_line(units: &[u16]) -> DecodedLine {
    let mut line = DecodedLine::default();
    for decoded in char::decode_utf16(units.iter().copied()) {
        match decoded {
            Ok(character) if character != '\0' => line.text.push(character),
            _ => line.push_damage(),
        }
    }
    line
}

/// Split code units into lines. `\r\n`, a lone `\n`, and a lone `\r` each end a
/// line; a final terminator adds no empty line, and empty input is no lines.
/// This is the only splitter: `str::lines` keeps a lone `\r` inside its line.
pub(super) fn split_lines<Unit: Copy + PartialEq>(
    units: &[Unit],
    carriage_return: Unit,
    line_feed: Unit,
) -> Vec<&[Unit]> {
    let mut lines = Vec::new();
    let mut line_start = 0;
    let mut index = 0;
    while index < units.len() {
        let unit = units[index];
        if unit == carriage_return || unit == line_feed {
            lines.push(&units[line_start..index]);
            let is_carriage_return_line_feed =
                unit == carriage_return && units.get(index + 1) == Some(&line_feed);
            index += if is_carriage_return_line_feed { 2 } else { 1 };
            line_start = index;
        } else {
            index += 1;
        }
    }
    if line_start < units.len() {
        lines.push(&units[line_start..]);
    }
    lines
}

/// Split text into lines the way `split_lines` splits bytes. Each line ends at
/// an ASCII terminator, so every piece is whole UTF-8.
pub(crate) fn split_text_lines(text: &str) -> Vec<&str> {
    let mut lines = Vec::new();
    let mut start = 0;
    for line in split_lines(text.as_bytes(), CARRIAGE_RETURN, LINE_FEED) {
        // Skip the terminator the previous line ended on, one or two bytes.
        while !text.as_bytes()[start..].starts_with(line) {
            start += 1;
        }
        lines.push(&text[start..start + line.len()]);
        start += line.len();
    }
    lines
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{TextEncoding, UndecodableFile, decode, split_lines};

    // UTF-16 fixtures are built in code, never checked in as binary files.
    fn utf16_little_endian(text: &str) -> Vec<u8> {
        text.encode_utf16().flat_map(u16::to_le_bytes).collect()
    }

    fn utf16_big_endian(text: &str) -> Vec<u8> {
        text.encode_utf16().flat_map(u16::to_be_bytes).collect()
    }

    fn with_prefix(prefix: &[u8], body: &[u8]) -> Vec<u8> {
        [prefix, body].concat()
    }

    fn line_texts(bytes: &[u8]) -> Vec<String> {
        decode(bytes)
            .expect("the bytes decode")
            .lines
            .into_iter()
            .map(|line| line.text)
            .collect()
    }

    fn line_validity(bytes: &[u8]) -> Vec<bool> {
        decode(bytes)
            .expect("the bytes decode")
            .lines
            .iter()
            .map(|line| line.is_valid())
            .collect()
    }

    fn split_text(text: &str) -> Vec<&str> {
        split_lines(text.as_bytes(), b'\r', b'\n')
            .into_iter()
            .map(|line| std::str::from_utf8(line).expect("ASCII input"))
            .collect()
    }

    #[test]
    fn utf8_without_byte_order_mark_decodes() {
        let decoded = decode(b"[bar]\nx = 1\n").unwrap();
        assert_eq!(decoded.encoding, TextEncoding::Utf8);
        assert_eq!(decoded.lines.len(), 2);
        assert!(decoded.lines.iter().all(|line| line.is_valid()));
    }

    #[test]
    fn utf8_byte_order_mark_is_stripped() {
        let bytes = with_prefix(&[0xEF, 0xBB, 0xBF], b"[bar]");
        assert_eq!(line_texts(&bytes), vec!["[bar]"]);
    }

    #[test]
    fn utf16_little_endian_decodes() {
        let text = "[bar]\r\nthickness_logical_pixels = 72\r\n";
        let bytes = with_prefix(&[0xFF, 0xFE], &utf16_little_endian(text));
        let decoded = decode(&bytes).unwrap();
        assert_eq!(decoded.encoding, TextEncoding::Utf16LittleEndian);
        assert_eq!(
            line_texts(&bytes),
            vec!["[bar]", "thickness_logical_pixels = 72"]
        );
        assert_eq!(line_validity(&bytes), vec![true, true]);
    }

    #[test]
    fn utf16_big_endian_decodes() {
        let text = "[bar]\r\nthickness_logical_pixels = 72\r\n";
        let bytes = with_prefix(&[0xFE, 0xFF], &utf16_big_endian(text));
        let decoded = decode(&bytes).unwrap();
        assert_eq!(decoded.encoding, TextEncoding::Utf16BigEndian);
        assert_eq!(
            line_texts(&bytes),
            vec!["[bar]", "thickness_logical_pixels = 72"]
        );
        assert_eq!(line_validity(&bytes), vec![true, true]);
    }

    #[test]
    fn utf16_keeps_non_ascii_and_supplementary_text() {
        let text = "label = Biblioth\u{E8}que \u{1F600}";
        let bytes = with_prefix(&[0xFF, 0xFE], &utf16_little_endian(text));
        assert_eq!(line_texts(&bytes), vec![text]);
        assert_eq!(line_validity(&bytes), vec![true]);
    }

    #[test]
    fn unpaired_surrogate_invalidates_only_its_line() {
        let units: Vec<u16> = "[bar]\n"
            .encode_utf16()
            .chain([0xD800, 0x0078, 0x000A])
            .chain("[monitoring]\n".encode_utf16())
            .collect();
        let body: Vec<u8> = units.into_iter().flat_map(u16::to_le_bytes).collect();
        let bytes = with_prefix(&[0xFF, 0xFE], &body);
        assert_eq!(line_validity(&bytes), vec![true, false, true]);
    }

    #[test]
    fn utf16_nul_unit_invalidates_its_line() {
        let bytes = with_prefix(&[0xFF, 0xFE], &utf16_little_endian("a = \0\n[bar]\n"));
        assert_eq!(line_validity(&bytes), vec![false, true]);
    }

    #[test]
    fn odd_trailing_byte_invalidates_last_line() {
        let bytes = [&[0xFF, 0xFE][..], &utf16_little_endian("a = 1"), &[0x41]].concat();
        assert_eq!(line_validity(&bytes), vec![false]);
    }

    #[test]
    fn odd_byte_after_final_terminator_is_its_own_line() {
        let bytes = [&[0xFF, 0xFE][..], &utf16_little_endian("a = 1\n"), &[0x41]].concat();
        assert_eq!(line_validity(&bytes), vec![true, false]);
    }

    #[test]
    fn utf32_is_refused() {
        let little_endian = [0xFF, 0xFE, 0x00, 0x00, 0x5B, 0x00, 0x00, 0x00];
        let big_endian = [0x00, 0x00, 0xFE, 0xFF, 0x00, 0x00, 0x00, 0x5B];
        assert_eq!(decode(&little_endian).unwrap_err(), UndecodableFile::Utf32);
        assert_eq!(decode(&big_endian).unwrap_err(), UndecodableFile::Utf32);
    }

    #[test]
    fn nul_byte_in_utf8_is_refused() {
        let bytes = utf16_little_endian("[bar]");
        assert_eq!(decode(&bytes).unwrap_err(), UndecodableFile::ContainsNul);
    }

    #[test]
    fn invalid_utf8_invalidates_only_its_line() {
        let bytes = b"[launcher.A]\nlabel = Biblioth\xE8que\ntarget = a.exe\n";
        assert_eq!(line_validity(bytes), vec![true, false, true]);
        assert!(line_texts(bytes)[1].contains('\u{FFFD}'));
    }

    #[test]
    fn damage_is_located_within_its_line() {
        let decoded = decode(b"[bar] ; caf\xE9").unwrap();
        let line = &decoded.lines[0];
        assert!(!line.is_valid());
        assert!(!line.is_damaged_within(&line.text[1..4]));
        assert!(line.is_damaged_within(&line.text[6..]));
        assert!(line.is_damaged_within("not a slice of the line"));
    }

    #[test]
    fn lossy_text_matches_the_standard_replacement() {
        let bytes: &[u8] = b"a\xE9b\xF0\x9F\x98c\xFF\xFE";
        let decoded = decode(bytes).unwrap();
        assert_eq!(decoded.lines[0].text, String::from_utf8_lossy(bytes));
    }

    #[test]
    fn byte_order_mark_alone_is_empty() {
        for byte_order_mark in [&[0xEF, 0xBB, 0xBF][..], &[0xFF, 0xFE], &[0xFE, 0xFF]] {
            assert!(decode(byte_order_mark).unwrap().lines.is_empty());
        }
    }

    #[test]
    fn line_endings_split_identically() {
        for text in ["a\nb", "a\r\nb", "a\rb"] {
            assert_eq!(split_text(text), vec!["a", "b"]);
        }
    }

    #[test]
    fn mixed_line_endings_split() {
        assert_eq!(split_text("a\r\nb\rc\nd"), vec!["a", "b", "c", "d"]);
    }

    #[test]
    fn final_terminator_adds_no_line() {
        assert_eq!(split_text("a\n"), vec!["a"]);
        assert_eq!(split_text("a\r"), vec!["a"]);
        assert_eq!(split_text("a\r\n"), vec!["a"]);
        assert!(split_text("").is_empty());
    }

    #[test]
    fn line_feed_then_carriage_return_is_two_terminators() {
        assert_eq!(split_text("a\n\rb"), vec!["a", "", "b"]);
    }
}
