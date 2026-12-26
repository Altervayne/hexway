//! Reading a copy the rules allow, off the clipboard this thread has open.
//! Each format read is one its program may have to render now, whether or not
//! anyone ever pastes it, so only what the history can use is asked for, in
//! this order: files alone, else text, the markup beside a text that fits,
//! and an image that is the copy itself rather than a picture of its text.
//!
//! A program that is not responding holds the read, and with it the clipboard
//! of the whole PC, until Windows gives up on it, some 30 seconds for each
//! format. The watch therefore asks nothing of a program Windows calls hung,
//! and nothing more once a second has gone. One that stops responding just as
//! it is asked can still hold the clipboard for one such wait.

// -- Std Imports --
use std::fmt::{self, Debug, Formatter};
use std::time::Duration;

// -- Crate Imports --
use super::owner::Origin;
use super::rules::ReadSet;
use super::source::{ClipboardFormat, ClipboardSource, Taken};

/// The most bytes of one whole copy in memory, a raw image among them.
pub(super) const MOST_CAPTURE_BYTES: usize = 256 * 1024 * 1024;
/// How long the clipboard is open at most before the last format is asked for.
const READ_LIMIT: Duration = Duration::from_secs(1);

/// One format of a copy, as its program wrote it; text and markup end before
/// their NUL. Its `Debug` form gives its size in place of anything copied.
pub struct CapturedFormat {
    pub format: ClipboardFormat,
    pub bytes: Vec<u8>,
}

impl Debug for CapturedFormat {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        write!(formatter, "{:?} ({} bytes)", self.format, self.bytes.len())
    }
}

/// One copy, read.
#[derive(Debug, Default)]
pub struct Capture {
    /// The file name of the program that owned the clipboard, when known.
    pub source: Option<String>,
    pub formats: Vec<CapturedFormat>,
    /// The formats left out for their size.
    pub too_large: Vec<ClipboardFormat>,
    /// The bytes of the largest of those, as a history would keep it.
    pub largest_left: usize,
    /// The clipboard's sequence number with this copy on it.
    pub sequence: u32,
    /// The number of a history's item it names. With no format, the rest of it
    /// was to be left out.
    pub written_back: Option<u64>,
    /// Where it comes from, noted as it leaves the queue.
    pub(super) origin: Origin,
}

impl Capture {
    pub(super) fn of_item(item: u64) -> Capture {
        Capture { written_back: Some(item), ..Capture::default() }
    }

    pub(super) fn size(&self) -> usize {
        self.formats.iter().map(|format| format.bytes.len()).sum()
    }

    /// What `set` allows of this capture, `None` when nothing of it is left.
    pub(super) fn within(mut self, set: ReadSet) -> Option<Capture> {
        self.formats.retain(|read| set.allows(read.format));
        self.too_large.retain(|format| set.allows(*format));
        (!self.is_empty()).then_some(self)
    }

    fn is_empty(&self) -> bool {
        self.formats.is_empty() && self.too_large.is_empty() && self.written_back.is_none()
    }
}

/// How reading a copy ended.
pub(super) enum Reading {
    Read(Capture),
    /// The rules leave it out by now.
    LeftOut,
    /// The copy holds nothing the history reads.
    Nothing,
    /// Its program answers too late, or not at all.
    Lost,
}

/// How asking for one format went.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Step {
    Read,
    TooLarge,
    /// Not offered, not readable, not kept, or no longer asked for.
    Missing,
}

struct Reader<'a> {
    clipboard: &'a dyn ClipboardSource,
    verdict: &'a dyn Fn() -> Option<ReadSet>,
    stopping: &'a dyn Fn() -> bool,
    opened: Duration,
    capture: Capture,
    left_out: bool,
    late: bool,
}

impl Reader<'_> {
    /// Read `format` when it is offered, kept, and at most `most` bytes long.
    fn take(&mut self, format: ClipboardFormat, most: usize) -> Step {
        if self.left_out || self.late || !self.clipboard.offers(format) || (self.stopping)() {
            return Step::Missing;
        }
        // Asked before each format: the one before may have taken long.
        let Some(set) = (self.verdict)() else {
            self.left_out = true;
            return Step::Missing;
        };
        if !set.allows(format) {
            return Step::Missing;
        }
        let open_for = self.clipboard.clock().saturating_sub(self.opened);
        if open_for >= READ_LIMIT || self.clipboard.owner_hung() {
            self.late = true;
            return Step::Missing;
        }
        let left = MOST_CAPTURE_BYTES.saturating_sub(self.capture.size());
        match self.clipboard.read(format, most.min(left)) {
            Taken::Bytes(bytes) => {
                self.capture.formats.push(CapturedFormat { format, bytes });
                Step::Read
            }
            Taken::TooLarge(bytes) => {
                // Two bytes to a unit here, and one to most characters once kept.
                let kept = if format == ClipboardFormat::Text { bytes / 2 } else { bytes };
                self.capture.largest_left = self.capture.largest_left.max(kept);
                self.capture.too_large.push(format);
                Step::TooLarge
            }
            Taken::Unreadable => Step::Missing,
        }
    }

    /// Ask for the formats that make the copy, no format over `most_bytes`
    /// except a raw image, which is smaller once encoded.
    fn take_copy(&mut self, most_bytes: usize) {
        if self.take(ClipboardFormat::Files, most_bytes) != Step::Missing {
            return;
        }
        // Two bytes to a unit here, and one to most characters once kept.
        let text = self.take(ClipboardFormat::Text, most_bytes.saturating_mul(2));
        if text == Step::TooLarge {
            return;
        }
        let (blank, address) = match (text, self.capture.formats.last()) {
            (Step::Read, Some(read)) => (is_blank(&read.bytes), is_one_address(&read.bytes)),
            _ => (true, false),
        };
        if !blank {
            self.take(ClipboardFormat::Html, most_bytes);
            self.take(ClipboardFormat::Rtf, most_bytes);
        }
        // A browser's "Copy image" offers the image's address as its text. A
        // spreadsheet offers a picture of its cells, with RTF beside it.
        if !blank && (!address || self.clipboard.offers(ClipboardFormat::Rtf)) {
            return;
        }
        for (format, most) in [
            (ClipboardFormat::Png, most_bytes),
            (ClipboardFormat::DibV5, MOST_CAPTURE_BYTES),
            (ClipboardFormat::Dib, MOST_CAPTURE_BYTES),
        ] {
            if self.take(format, most) != Step::Missing {
                return;
            }
        }
    }
}

/// Read the clipboard open since `opened`. `verdict` is asked before each
/// format what the rules allow by then, and `stopping` whether to go on.
pub(super) fn read_copy(
    clipboard: &dyn ClipboardSource,
    most_bytes: usize,
    opened: Duration,
    verdict: &dyn Fn() -> Option<ReadSet>,
    stopping: &dyn Fn() -> bool,
) -> Reading {
    let mut reader =
        Reader { clipboard, verdict, stopping, opened, capture: Capture::default(), left_out: false, late: false };
    reader.take_copy(most_bytes);
    if reader.left_out {
        Reading::LeftOut
    } else if !reader.capture.is_empty() {
        Reading::Read(reader.capture)
    } else if reader.late {
        Reading::Lost
    } else {
        Reading::Nothing
    }
}

fn units(bytes: &[u8]) -> impl Iterator<Item = u16> {
    bytes.chunks_exact(2).map(|pair| u16::from_le_bytes([pair[0], pair[1]]))
}

fn is_space(unit: u16) -> bool {
    char::from_u32(u32::from(unit)).is_some_and(char::is_whitespace)
}

fn is_blank(text: &[u8]) -> bool {
    units(text).all(is_space)
}

/// Whether the text is one word with a colon in it, as every address is.
fn is_one_address(text: &[u8]) -> bool {
    let mut units = units(text).skip_while(|unit| is_space(*unit));
    let mut colon = false;
    for unit in units.by_ref().take_while(|unit| !is_space(*unit)) {
        colon |= unit == u16::from(b':');
    }
    colon && units.all(is_space)
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{Capture, CapturedFormat, MOST_CAPTURE_BYTES, READ_LIMIT, Reading, read_copy};
    use crate::platform::clipboard_watch::fake_clipboard::{Call, FakeClipboard};
    use crate::platform::clipboard_watch::queue::Captures;
    use crate::platform::clipboard_watch::rules::ReadSet;
    use crate::platform::clipboard_watch::source::ClipboardFormat::{self, Dib, DibV5, Files, Html, Png, Rtf, Text};
    use std::cell::Cell;
    use std::time::Duration;

    const EVERYTHING: ReadSet = ReadSet { rich: true, images: true, files: true };
    const MOST: usize = 1000;

    /// The formats asked for, and the capture.
    fn read(clipboard: &FakeClipboard, set: ReadSet) -> (Vec<ClipboardFormat>, Capture) {
        let capture = match read_copy(clipboard, MOST, Duration::ZERO, &|| Some(set), &|| false) {
            Reading::Read(capture) => capture,
            Reading::Nothing => Capture::default(),
            Reading::LeftOut | Reading::Lost => panic!("read in time and allowed"),
        };
        let asked = clipboard.calls().into_iter().filter_map(|call| match call {
            Call::Read(format, _) => Some(format),
            _ => None,
        });
        (asked.collect(), capture)
    }

    fn offering(text: &str, formats: &[ClipboardFormat]) -> FakeClipboard {
        formats.iter().fold(FakeClipboard::with_text(text), |clipboard, format| clipboard.offering(*format, b"data"))
    }

    #[test]
    fn only_what_the_history_uses_is_asked_for_and_only_when_offered() {
        let spreadsheet = offering("1\t2", &[Html, Rtf, Png, DibV5, Dib]);
        assert_eq!(read(&spreadsheet, EVERYTHING).0, [Text, Html, Rtf], "never a picture of the cells");
        let address = offering("https://a.example/cell", &[Html, Rtf, DibV5]);
        assert_eq!(read(&address, EVERYTHING).0, [Text, Html, Rtf], "one cell holding an address");
        let browser = offering("https://a.example/b.png", &[Html, DibV5, Dib]);
        assert_eq!(read(&browser, EVERYTHING).0, [Text, Html, DibV5]);
        let screenshot = FakeClipboard::default().offering(Png, b"png").offering(DibV5, b"dib");
        assert_eq!(read(&screenshot, EVERYTHING).0, [Png]);
        let old_image = FakeClipboard::default().offering(Dib, b"dib");
        assert_eq!(read(&old_image, EVERYTHING).0, [Dib]);
        let files = offering("a", &[Files, Html, Png]);
        assert_eq!(read(&files, EVERYTHING).0, [Files]);
        assert_eq!(read(&offering("word", &[]), EVERYTHING).0, [Text]);
        assert_eq!(read(&offering(" \r\n", &[Html, Dib]), EVERYTHING).0, [Text, Dib], "blank text is none");
        let nothing = read(&FakeClipboard::default(), EVERYTHING);
        assert!(nothing.0.is_empty() && nothing.1.is_empty());
    }

    #[test]
    fn a_kind_left_out_is_never_asked_for() {
        let everything = || offering("https://a.example/b.png", &[Files, Html, Png, DibV5]);
        assert_eq!(read(&everything(), ReadSet::TEXT_ONLY).0, [Text]);
        assert_eq!(read(&everything(), ReadSet { rich: true, ..ReadSet::TEXT_ONLY }).0, [Text, Html]);
        assert_eq!(read(&everything(), ReadSet { images: true, ..ReadSet::TEXT_ONLY }).0, [Text, Png]);
        assert_eq!(read(&everything(), ReadSet { files: true, ..ReadSet::TEXT_ONLY }).0, [Files]);
    }

    #[test]
    fn a_format_too_large_is_named_and_a_text_too_large_ends_the_reading() {
        let long = "a".repeat(MOST + 1);
        let (asked, capture) = read(&offering(&long, &[Html, Rtf, Png]), EVERYTHING);
        assert_eq!((asked, capture.too_large.clone(), capture.size()), (vec![Text], vec![Text], 0));
        assert_eq!(capture.largest_left, MOST + 1, "as many bytes as it has letters");
        assert!(!capture.is_empty());
        let heavy = FakeClipboard::with_text("a b").offering(Html, &[1; MOST + 1]).offering(Rtf, b"rtf");
        let (_, capture) = read(&heavy, EVERYTHING);
        assert_eq!(capture.too_large, [Html]);
        assert_eq!(capture.formats.iter().map(|format| format.format).collect::<Vec<_>>(), [Text, Rtf]);
    }

    #[test]
    fn every_read_is_bounded_and_a_raw_image_by_the_whole_copy() {
        let clipboard = offering("https://a.example/b.png", &[Html, DibV5]);
        read(&clipboard, EVERYTHING);
        let text_bytes = "https://a.example/b.png".len() * 2;
        let limits: Vec<Call> = clipboard.calls();
        assert_eq!(
            limits,
            [
                Call::Read(Text, MOST * 2),
                Call::Read(Html, MOST),
                Call::Read(DibV5, MOST_CAPTURE_BYTES - text_bytes - b"data".len()),
            ]
        );
    }

    #[test]
    fn an_unreadable_format_gives_way_to_the_next() {
        let clipboard = FakeClipboard::default().offering(Dib, b"dib").unreadable(Files).unreadable(Png);
        let (asked, capture) = read(&clipboard, EVERYTHING);
        assert_eq!(asked, [Files, Png, Dib]);
        assert_eq!((capture.formats.len(), capture.too_large.len()), (1, 0));
    }

    #[test]
    fn a_stop_ends_the_reading_before_the_next_format() {
        let clipboard = offering("a b", &[Html, Rtf]);
        let stopping = || !clipboard.calls().is_empty();
        read_copy(&clipboard, MOST, Duration::ZERO, &|| Some(EVERYTHING), &stopping);
        assert_eq!(clipboard.calls().len(), 1);
    }

    /// The formats read of a rich copy when `during` runs inside each read,
    /// and how the reading ended.
    fn read_while(during: fn(&FakeClipboard), verdict: &dyn Fn() -> Option<ReadSet>) -> (usize, Reading) {
        let mut clipboard = offering("a b", &[Html, Rtf]);
        clipboard.on_read = Some(Box::new(during));
        let reading = read_copy(&clipboard, MOST, Duration::ZERO, verdict, &|| false);
        (clipboard.calls().len(), reading)
    }

    #[test]
    fn nothing_more_is_asked_of_a_program_that_hangs_or_after_a_second() {
        let keep = || Some(EVERYTHING);
        for during in [
            |clipboard: &FakeClipboard| clipboard.hung.set(true),
            |clipboard: &FakeClipboard| clipboard.clock.set(READ_LIMIT),
        ] {
            let (reads, reading) = read_while(during, &keep);
            assert!(reads == 1 && matches!(reading, Reading::Read(_)), "what was read is kept");
        }
        assert_eq!(read_while(|_| {}, &keep).0, 3);
        for hung in [true, false] {
            let clipboard = offering("a b", &[]);
            clipboard.hung.set(hung);
            clipboard.clock.set(READ_LIMIT);
            assert!(matches!(read_copy(&clipboard, MOST, Duration::ZERO, &keep, &|| false), Reading::Lost));
            assert_eq!(clipboard.calls(), []);
        }
    }

    #[test]
    fn the_rules_are_asked_again_before_each_format() {
        let asked = Cell::new(0);
        let once = |then: Option<ReadSet>| {
            asked.set(0);
            let asked = &asked;
            move || if asked.replace(asked.get() + 1) == 0 { Some(EVERYTHING) } else { then }
        };
        let (reads, reading) = read_while(|_| {}, &once(None));
        assert!(reads == 1 && matches!(reading, Reading::LeftOut));
        let (reads, reading) = read_while(|_| {}, &once(Some(ReadSet::TEXT_ONLY)));
        assert!(reads == 1 && matches!(reading, Reading::Read(_)));
    }

    #[test]
    fn a_debug_line_gives_sizes_and_nothing_copied() {
        let formats = vec![CapturedFormat { format: Html, bytes: b"zebra".to_vec() }];
        let capture = Capture { source: Some("app.exe".to_owned()), formats, too_large: vec![Png], ..Capture::default() };
        let shown = format!("{:?}", Captures { captures: vec![capture], dropped: 1, withheld: None });
        // Bytes would show as numbers, the first one 122.
        assert!(!shown.contains("zebra") && !shown.contains("122"), "{shown}");
        assert!(shown.contains("Html (5 bytes)"), "{shown}");
    }
}
