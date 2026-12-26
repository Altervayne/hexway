//! An item's content made into what goes on the clipboard, on the store's
//! worker: the other way of `copy_reader`. Everything is made at once, an
//! image's bitmaps included, since the clipboard gets every format up front.

// -- Std Imports --
use std::time::Duration;

// -- Crate Imports --
use crate::config::{BlobError, StoredFormat};
use crate::hexboard::{drop_files, html_format};
use crate::platform::{CapturedFormat, ClipboardFormat, decode_capture_whole, drop_missing_paths, image_blocks};

/// How long an item's files are looked for before it is offered.
const FILES_LIMIT: Duration = Duration::from_millis(200);

/// An item's formats, ready for the clipboard.
#[derive(Debug)]
pub(super) struct Unsealed {
    pub(super) formats: Vec<CapturedFormat>,
    /// How many of its files are gone, and left out.
    pub(super) skipped: usize,
    /// How many of them are there; 0 for anything but files.
    pub(super) files: usize,
}

/// Why an item gives nothing to put on the clipboard.
#[derive(Debug)]
pub(super) enum NotReady {
    /// It is no longer in the history.
    NotListed,
    /// Its time passed while the worker was busy.
    Late,
    Sealed(BlobError),
    /// It holds no text to give as plain text.
    NoText,
    /// Every file it names is gone.
    FilesGone,
    /// A format of it could not be made again.
    Unfit,
}

/// What `stored` puts on the clipboard, or its text alone when `plain`. The
/// formats that say the most come first, as programs that take the first one
/// they know expect.
pub(super) fn write_copy(stored: Vec<StoredFormat>, plain: bool) -> Result<Unsealed, NotReady> {
    let (mut formats, mut skipped, mut given) = (Vec::new(), 0, 0);
    for format in stored {
        match format {
            StoredFormat::Text(text) => {
                let bytes = text.encode_utf16().flat_map(u16::to_le_bytes).collect();
                formats.push(CapturedFormat { format: ClipboardFormat::Text, bytes });
            }
            _ if plain => {}
            StoredFormat::Html { document, fragment } => {
                let block = html_format::build(&html_format::Document { html: &document, fragment });
                formats.push(CapturedFormat { format: ClipboardFormat::Html, bytes: block.ok_or(NotReady::Unfit)? });
            }
            StoredFormat::Rtf(bytes) => formats.push(CapturedFormat { format: ClipboardFormat::Rtf, bytes }),
            StoredFormat::Png(bytes) => {
                let blocks = image_blocks(&decode_capture_whole(&bytes).map_err(|_| NotReady::Unfit)?);
                formats.push(CapturedFormat { format: ClipboardFormat::Png, bytes });
                formats.extend(blocks);
            }
            StoredFormat::Files(files) => {
                let named = files.len();
                let there = drop_missing_paths(files.into_iter().map(|file| file.path).collect(), FILES_LIMIT);
                (skipped, given) = (named - there.len(), there.len());
                if there.is_empty() {
                    return Err(NotReady::FilesGone);
                }
                let bytes = drop_files::build(&there).ok_or(NotReady::Unfit)?;
                formats.push(CapturedFormat { format: ClipboardFormat::Files, bytes });
            }
        }
    }
    if formats.is_empty() {
        return Err(if plain { NotReady::NoText } else { NotReady::Unfit });
    }
    formats.sort_by_key(|format| match format.format {
        ClipboardFormat::Files => 0,
        ClipboardFormat::Png => 1,
        ClipboardFormat::DibV5 => 2,
        ClipboardFormat::Dib => 3,
        ClipboardFormat::Rtf => 4,
        ClipboardFormat::Html => 5,
        ClipboardFormat::Text => 6,
    });
    Ok(Unsealed { formats, skipped, files: given })
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{NotReady, Unsealed, write_copy};
    use crate::app::state::hexboard::copy_reader::read_copy;
    use crate::app::state::hexboard::test_captures::{NOW, bitmap, html, of, wide};
    use crate::config::scratch::ScratchDirectory;
    use crate::config::{StoredFile, StoredFormat};
    use crate::hexboard::{drop_files, html_format};
    use crate::platform::{CapturedFormat, ClipboardFormat, ComApartment};

    const MOST: u64 = 1 << 24;

    fn kinds(unsealed: &Unsealed) -> Vec<ClipboardFormat> {
        unsealed.formats.iter().map(|format| format.format).collect()
    }

    fn file(path: &str) -> StoredFile {
        StoredFile { path: path.encode_utf16().collect(), directory: false, bytes: 0 }
    }

    /// What the store holds of a copy of `formats`, and the copy's key.
    fn stored(formats: Vec<CapturedFormat>) -> (Vec<StoredFormat>, [u8; 32]) {
        let copy = read_copy(formats, MOST).expect("kept");
        let key = copy.key;
        (copy.into_item(None, NOW).expect("encodes").formats, key)
    }

    #[test]
    fn a_text_with_markup_reads_back_as_the_same_copy_and_its_html_offsets_hold() {
        let copied = of(&[
            (ClipboardFormat::Text, &wide("caf\u{e9} \u{1F600}")),
            (ClipboardFormat::Html, &html("<b>caf\u{e9} \u{1F600}</b>")),
            (ClipboardFormat::Rtf, b"{\\rtf1 a}"),
        ]);
        let (content, key) = stored(copied.formats);
        let unsealed = write_copy(content, false).unwrap();
        assert_eq!(kinds(&unsealed), [ClipboardFormat::Rtf, ClipboardFormat::Html, ClipboardFormat::Text]);
        let document = html_format::read(&unsealed.formats[1].bytes).unwrap();
        assert_eq!(document.fragment_text(), Some("<b>caf\u{e9} \u{1F600}</b>"));
        assert_eq!(read_copy(unsealed.formats, MOST).unwrap().key, key);
    }

    #[test]
    fn plain_text_is_the_text_alone_and_an_item_without_one_is_refused() {
        let content = || {
            vec![
                StoredFormat::Text("a".to_owned()),
                StoredFormat::Html { document: "<b>a</b>".to_owned(), fragment: 0..8 },
                StoredFormat::Rtf(b"{}".to_vec()),
            ]
        };
        let unsealed = write_copy(content(), true).unwrap();
        assert_eq!((kinds(&unsealed), &unsealed.formats[0].bytes), (vec![ClipboardFormat::Text], &wide("a")));
        assert!(matches!(write_copy(content()[1..].to_vec(), true), Err(NotReady::NoText)));
        assert!(matches!(write_copy(vec![StoredFormat::Files(vec![file("C:\\a")])], true), Err(NotReady::NoText)));
    }

    #[test]
    fn an_image_goes_back_as_a_png_and_both_bitmaps_of_the_same_pixels() {
        let _apartment = ComApartment::enter_multithreaded();
        let copied = of(&[(ClipboardFormat::DibV5, &bitmap(3, 2, [10, 20, 30, 255]))]);
        let (content, key) = stored(copied.formats);
        let unsealed = write_copy(content, false).unwrap();
        assert_eq!(kinds(&unsealed), [ClipboardFormat::Png, ClipboardFormat::DibV5, ClipboardFormat::Dib]);
        for format in unsealed.formats {
            assert_eq!(read_copy(vec![format], MOST).unwrap().key, key);
        }
        assert!(matches!(write_copy(vec![StoredFormat::Png(vec![1, 2])], false), Err(NotReady::Unfit)));
    }

    #[test]
    fn files_that_are_gone_are_left_out_and_counted() {
        let scratch = ScratchDirectory::new("copy_writer_files");
        let at = |name: &str| scratch.path.join(name).to_string_lossy().into_owned();
        std::fs::write(at("a.txt"), "").unwrap();
        let files = vec![file(&at("gone")), file(&at("a.txt"))];
        let unsealed = write_copy(vec![StoredFormat::Files(files)], false).unwrap();
        assert_eq!((kinds(&unsealed), unsealed.skipped), (vec![ClipboardFormat::Files], 1));
        assert_eq!(drop_files::parse(&unsealed.formats[0].bytes).unwrap(), [file(&at("a.txt")).path]);
        let gone = vec![StoredFormat::Files(vec![file(&at("gone"))])];
        assert!(matches!(write_copy(gone, false), Err(NotReady::FilesGone)));
    }
}
