//! What the panel shows of an item, read on the store's worker and made on
//! another (`look_worker`): the start of a text with its count of lines, an
//! image scaled to the preview's well, the files with the ones that are gone,
//! and the rows' thumbnails. Nothing here counts as a use of the item.

// -- Std Imports --
use std::time::Duration;

// -- Crate Imports --
use super::history_keeper::HistoryKeeper;
use crate::config::module_history::fit_within;
use crate::config::{StoredFile, StoredFormat};
use crate::hexboard::names_of;
use crate::platform::{ImagePixels, decode_art, decode_capture_whole, drop_missing_paths, scale_image};
use crate::ui::{BoardFile, BoardPreview};

/// The most of a text the preview is given: past what it has room for.
const TEXT_LINES: usize = 15;
const TEXT_LETTERS: usize = 2_400;
/// The most files the preview names.
const FILES_NAMED: usize = 64;
/// How long an item's files are looked for.
const FILES_LIMIT: Duration = Duration::from_millis(200);

/// What the panel asks to see.
pub(super) enum LookAsk {
    /// The content of `id`, a picture at most `well` device pixels.
    Preview { id: u64, well: (u32, u32) },
    /// The thumbnails of `ids`, each filling `sides` device pixels.
    Thumbs { epoch: u64, ids: Vec<u64>, sides: (u32, u32) },
}

/// What the store read for an ask, its pictures not made yet.
pub(super) enum LookRead {
    /// Nothing in `formats` when the item could not be read.
    Preview { id: u64, formats: Vec<StoredFormat>, well: (u32, u32) },
    Thumbs { epoch: u64, thumbs: Vec<(u64, Option<Vec<u8>>)>, sides: (u32, u32) },
}

/// What the panel asked to see of an item.
pub(super) enum Look {
    Preview {
        id: u64,
        preview: BoardPreview,
        /// The picture `preview` speaks of.
        image: Option<ImagePixels>,
    },
    /// The thumbnails asked for in `epoch`, `None` for an item without one.
    Thumbs { epoch: u64, thumbs: Vec<(u64, Option<ImagePixels>)> },
}

impl HistoryKeeper {
    /// Read what the panel asks, and make nothing of it yet.
    pub(super) fn look(&mut self, ask: LookAsk) -> LookRead {
        match ask {
            LookAsk::Preview { id, well } => self.read_preview(id, well),
            LookAsk::Thumbs { epoch, ids, sides } => self.read_thumbs(epoch, ids, sides),
        }
    }

    fn read_preview(&mut self, id: u64, well: (u32, u32)) -> LookRead {
        LookRead::Preview { id, formats: self.store.read_body(id).unwrap_or_default(), well }
    }

    fn read_thumbs(&mut self, epoch: u64, ids: Vec<u64>, sides: (u32, u32)) -> LookRead {
        let thumbs = ids.into_iter().map(|id| (id, self.store.read_thumbnail(id).ok().flatten()));
        LookRead::Thumbs { epoch, thumbs: thumbs.collect(), sides }
    }
}

impl LookRead {
    /// Make what shows of it.
    pub(super) fn made(self) -> Look {
        match self {
            LookRead::Preview { id, formats, well } => {
                let (preview, image) = preview_of(formats, well);
                Look::Preview { id, preview, image }
            }
            LookRead::Thumbs { epoch, thumbs, sides } => {
                let made = thumbs.into_iter().map(|(id, bytes)| (id, bytes.and_then(|bytes| decode_art(&bytes, sides).ok())));
                Look::Thumbs { epoch, thumbs: made.collect() }
            }
        }
    }
}

fn preview_of(formats: Vec<StoredFormat>, well: (u32, u32)) -> (BoardPreview, Option<ImagePixels>) {
    // An item holds one of these three beside its markup.
    for format in formats {
        match format {
            StoredFormat::Text(text) => return (start_of(&text), None),
            StoredFormat::Png(png) => {
                let image = scaled(&png, well);
                return (if image.is_some() { BoardPreview::Image } else { BoardPreview::Nothing }, image);
            }
            StoredFormat::Files(files) => return (files_of(files), None),
            StoredFormat::Html { .. } | StoredFormat::Rtf(_) => {}
        }
    }
    (BoardPreview::Nothing, None)
}

fn start_of(text: &str) -> BoardPreview {
    let first = text.lines().take(TEXT_LINES).collect::<Vec<_>>().join("\n");
    BoardPreview::Text { start: first.chars().take(TEXT_LETTERS).collect(), lines: text.lines().count() }
}

fn scaled(png: &[u8], well: (u32, u32)) -> Option<ImagePixels> {
    let whole = decode_capture_whole(png).ok()?;
    let (width, height) = fit_within((whole.width(), whole.height()), well);
    if (width, height) == (whole.width(), whole.height()) {
        return Some(whole);
    }
    scale_image(&whole, width, height).ok()
}

fn files_of(files: Vec<StoredFile>) -> BoardPreview {
    let count = files.len();
    let paths: Vec<Vec<u16>> = files.into_iter().take(FILES_NAMED).map(|file| file.path).collect();
    // Those there keep their order, so each is met at its own turn.
    let mut there = drop_missing_paths(paths.clone(), FILES_LIMIT).into_iter().peekable();
    let files = paths.into_iter().map(|path| {
        let gone = there.next_if(|kept| *kept == path).is_none();
        BoardFile { name: names_of(&[path]).pop().unwrap_or_default(), gone }
    });
    BoardPreview::Files { files: files.collect(), count }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{TEXT_LETTERS, preview_of};
    use crate::config::scratch::ScratchDirectory;
    use crate::config::{StoredFile, StoredFormat};
    use crate::platform::{ComApartment, ImagePixels, encode_image};
    use crate::ui::{BoardFile, BoardPreview};

    #[test]
    fn a_text_gives_its_start_and_all_of_its_lines_counted() {
        let of = |text: &str| preview_of(vec![StoredFormat::Rtf(vec![1]), StoredFormat::Text(text.to_owned())], (10, 10)).0;
        assert_eq!(of("a\r\n b"), BoardPreview::Text { start: "a\n b".to_owned(), lines: 2 });
        let BoardPreview::Text { start, lines } = of(&"x\n".repeat(40)) else { panic!("a text") };
        assert_eq!((start.lines().count(), lines), (15, 40));
        let BoardPreview::Text { start, lines } = of(&"\u{e9}".repeat(TEXT_LETTERS * 2)) else { panic!("a text") };
        assert_eq!((start.chars().count(), lines), (TEXT_LETTERS, 1));
    }

    #[test]
    fn an_image_is_scaled_to_its_well_and_never_enlarged() {
        let _apartment = ComApartment::enter_multithreaded();
        let png = |width: u32, height: u32| {
            let pixels = ImagePixels::new(width, height, vec![255; (width * height * 4) as usize]).expect("sized");
            vec![StoredFormat::Png(encode_image(&pixels).expect("encodes"))]
        };
        let size = |formats, well| preview_of(formats, well).1.map(|image| (image.width(), image.height()));
        assert_eq!(size(png(40, 10), (20, 20)), Some((20, 5)));
        assert_eq!(size(png(8, 6), (20, 20)), Some((8, 6)));
        assert_eq!(preview_of(vec![StoredFormat::Png(vec![1])], (20, 20)).0, BoardPreview::Nothing);
    }

    #[test]
    fn each_file_says_whether_it_is_gone() {
        let scratch = ScratchDirectory::new("content_reader_files");
        let there = scratch.path.join("there.txt");
        std::fs::write(&there, "").unwrap();
        let file = |path: std::path::PathBuf| StoredFile { path: path.to_string_lossy().encode_utf16().collect(), directory: false, bytes: 0 };
        let files = vec![file(scratch.path.join("gone.txt")), file(there.clone()), file(scratch.path.join("gone.txt"))];
        let named = |name: &str, gone| BoardFile { name: name.to_owned(), gone };
        assert_eq!(
            preview_of(vec![StoredFormat::Files(files)], (1, 1)).0,
            BoardPreview::Files { files: vec![named("gone.txt", true), named("there.txt", false), named("gone.txt", true)], count: 3 }
        );
    }
}
