//! One captured copy read into what an item holds: its kind, its dedupe key
//! and its content. A copy that repeats an item needs no more than its key, so
//! the slow parts (a PNG, a thumbnail, what the copied files are) are made
//! only once the copy is known to be new. An image keeps its picture alone,
//! not the address a browser offers beside it.

// -- Std Imports --
use std::ops::Range;
use std::os::windows::fs::MetadataExt;
use std::time::{Duration, Instant};

// -- Crate Imports --
use crate::config::module_history::fit_within;
use crate::config::{StoredFile, StoredFormat};
use crate::hexboard::{
    Item, Kind, Markup, Offered, classify, dib, drop_files, files_key, head_of, html_format, image_key, names_of, rich_key,
    source_name, text_key,
};
use crate::platform::{
    CapturedFormat, ClipboardFormat, ImagePixels, decode_capture_whole, encode_image, is_network_path, scale_image,
};
use crate::render::theme::parse_colour;

/// The longest side of an image's thumbnail, in pixels.
const THUMBNAIL_BOX: (u32, u32) = (128, 128);
/// How long the copied files are looked at in all; those left are kept as
/// files of no known size.
const FACTS_LIMIT: Duration = Duration::from_secs(1);
const FILE_ATTRIBUTE_DIRECTORY: u32 = 0x10;

/// A copy as read, before it is known to be new.
pub(super) struct ReadCopy {
    pub(super) kind: Kind,
    pub(super) key: [u8; 32],
    head: String,
    content: Content,
}

enum Content {
    Texts(Vec<StoredFormat>),
    Image(CopiedImage),
    Files(Vec<Vec<u16>>),
}

struct CopiedImage {
    pixels: ImagePixels,
    /// The image as a PNG, when there is one already.
    png: Option<Vec<u8>>,
}

/// What the store is given for a new item.
pub(super) struct NewItem {
    pub(super) item: Item,
    pub(super) thumbnail: Option<Vec<u8>>,
    pub(super) formats: Vec<StoredFormat>,
}

/// The copy of `formats`; `None` when nothing of it can be kept. Markup that
/// would take it past `most_bytes` is left out: its text says the same.
pub(super) fn read_copy(formats: Vec<CapturedFormat>, most_bytes: u64) -> Option<ReadCopy> {
    let (mut text, mut html, mut rtf, mut files, mut image) = (None, None, None, None, None);
    for CapturedFormat { format, bytes } in formats {
        match format {
            ClipboardFormat::Text => text = Some(text_of(&bytes)),
            ClipboardFormat::Html => html = html_of(&bytes),
            ClipboardFormat::Rtf => rtf = Some(bytes).filter(|bytes| !bytes.is_empty()),
            ClipboardFormat::Files => files = drop_files::parse(&bytes).ok().filter(|paths| !paths.is_empty()),
            ClipboardFormat::Png | ClipboardFormat::DibV5 | ClipboardFormat::Dib => image = Some((format, bytes)),
        }
    }
    let room = most_bytes.saturating_sub(text.as_ref().map_or(0, String::len) as u64);
    html = html.filter(|(document, _)| document.len() as u64 <= room);
    let room = room - html.as_ref().map_or(0, |(document, _)| document.len() as u64);
    rtf = rtf.filter(|bytes| bytes.len() as u64 <= room);
    let fragment = html.as_ref().and_then(|(document, range)| document.get(range.clone()));
    let offered = Offered {
        files: files.is_some(),
        html: fragment,
        rtf: rtf.is_some(),
        text: text.as_deref(),
        image: image.is_some(),
    };
    let kind = classify(&offered, is_colour)?;
    let plain = text.as_deref().unwrap_or_default();
    let (key, head) = match (kind, fragment, &rtf) {
        (Kind::Files, ..) => {
            let paths = files?;
            return Some(ReadCopy { kind, key: files_key(&paths), head: String::new(), content: Content::Files(paths) });
        }
        (Kind::Image, ..) => {
            let image = read_image(image?)?;
            let key = image_key(image.pixels.width(), image.pixels.height(), image.pixels.bytes());
            return Some(ReadCopy { kind, key, head: String::new(), content: Content::Image(image) });
        }
        (Kind::Rich, Some(fragment), _) => (rich_key(Markup::Html(fragment.as_bytes()), plain), head_of(plain)),
        (Kind::Rich, None, Some(rtf)) => (rich_key(Markup::Rtf(rtf), plain), head_of(plain)),
        _ => (text_key(plain), head_of(plain)),
    };
    let mut kept: Vec<StoredFormat> = text.map(StoredFormat::Text).into_iter().collect();
    kept.extend(html.map(|(document, fragment)| StoredFormat::Html { document, fragment }));
    kept.extend(rtf.map(StoredFormat::Rtf));
    Some(ReadCopy { kind, key, head, content: Content::Texts(kept) })
}

impl ReadCopy {
    /// The item of this copy, taken from the program `source` at `now`; `None`
    /// when its image does not encode. Its id is the store's to give.
    pub(super) fn into_item(self, source: Option<&str>, now: u64) -> Option<NewItem> {
        let (mut names, mut dimensions, mut thumbnail) = (Vec::new(), None, None);
        let formats = match self.content {
            Content::Texts(formats) => formats,
            Content::Files(paths) => {
                names = names_of(&paths);
                vec![StoredFormat::Files(facts_of(paths, Instant::now() + FACTS_LIMIT))]
            }
            Content::Image(CopiedImage { pixels, png }) => {
                dimensions = Some((pixels.width(), pixels.height()));
                let png = png.or_else(|| encode_image(&pixels).ok())?;
                thumbnail = thumbnail_of(&pixels);
                vec![StoredFormat::Png(png)]
            }
        };
        let item = Item {
            id: 0,
            kind: self.kind,
            key: self.key,
            copied: now,
            used: now,
            copies: 1,
            source: source.and_then(source_name),
            pinned: false,
            bytes: formats.iter().map(size_of).sum(),
            head: self.head,
            names,
            dimensions,
        };
        Some(NewItem { item, thumbnail, formats })
    }
}

/// Whether `text` writes a colour Hexway reads.
pub(super) fn is_colour(text: &str) -> bool {
    parse_colour(text).is_some()
}

fn text_of(bytes: &[u8]) -> String {
    let units: Vec<u16> = bytes.chunks_exact(2).map(|unit| u16::from_le_bytes([unit[0], unit[1]])).collect();
    String::from_utf16_lossy(&units)
}

/// The document of an HTML block and the copied part of it; `None` when it
/// does not read or copied nothing.
fn html_of(bytes: &[u8]) -> Option<(String, Range<usize>)> {
    let document = html_format::read(bytes).ok()?;
    let copied = document.fragment_text().is_some_and(|fragment| !fragment.trim().is_empty());
    copied.then(|| (document.html.to_owned(), document.fragment))
}

/// The picture of an image format. What is kept is a PNG, so the pixels are
/// those the PNG gives back: with some transparency they differ a little from
/// the ones a bitmap held.
fn read_image((format, bytes): (ClipboardFormat, Vec<u8>)) -> Option<CopiedImage> {
    if format == ClipboardFormat::Png {
        let pixels = decode_capture_whole(&bytes).ok()?;
        return Some(CopiedImage { pixels, png: Some(bytes) });
    }
    let image = dib::decode(&bytes).ok()?;
    // A raw image is large, and only its pixels are needed from here on.
    drop(bytes);
    let pixels = ImagePixels::from_bgra(image.width, image.height, image.pixels)?;
    if pixels.bytes().chunks_exact(4).all(|pixel| pixel[3] == 255) {
        return Some(CopiedImage { pixels, png: None });
    }
    let png = encode_image(&pixels).ok()?;
    Some(CopiedImage { pixels: decode_capture_whole(&png).ok()?, png: Some(png) })
}

fn thumbnail_of(pixels: &ImagePixels) -> Option<Vec<u8>> {
    let size = (pixels.width(), pixels.height());
    let (width, height) = fit_within(size, THUMBNAIL_BOX);
    if size == (width, height) {
        return encode_image(pixels).ok();
    }
    encode_image(&scale_image(pixels, width, height).ok()?).ok()
}

/// What each of `paths` is now, looked at until `deadline`. A path on another
/// PC is never touched: one that does not answer would hold the worker.
fn facts_of(paths: Vec<Vec<u16>>, deadline: Instant) -> Vec<StoredFile> {
    let look = |path: Vec<u16>| {
        let name = String::from_utf16_lossy(&path);
        let found =
            (Instant::now() < deadline && !is_network_path(&name)).then(|| std::fs::symlink_metadata(&name).ok()).flatten();
        let directory = found.as_ref().is_some_and(|found| found.file_attributes() & FILE_ATTRIBUTE_DIRECTORY != 0);
        let bytes = found.filter(|_| !directory).map_or(0, |found| found.len());
        StoredFile { path, directory, bytes }
    };
    paths.into_iter().map(look).collect()
}

/// What a format takes in the store.
fn size_of(format: &StoredFormat) -> u64 {
    let bytes = match format {
        StoredFormat::Text(text) => text.len(),
        StoredFormat::Html { document, .. } => document.len(),
        StoredFormat::Rtf(bytes) | StoredFormat::Png(bytes) => bytes.len(),
        StoredFormat::Files(files) => files.iter().map(|file| file.path.len() * 2).sum(),
    };
    bytes as u64
}

pub(super) fn is_image(format: ClipboardFormat) -> bool {
    matches!(format, ClipboardFormat::Png | ClipboardFormat::DibV5 | ClipboardFormat::Dib)
}

pub(super) fn is_markup(format: ClipboardFormat) -> bool {
    matches!(format, ClipboardFormat::Html | ClipboardFormat::Rtf)
}

/// A format's number and bytes, for telling a repeated capture.
pub(super) fn tagged(format: &CapturedFormat) -> (u8, &[u8]) {
    let number = match format.format {
        ClipboardFormat::Text => 1,
        ClipboardFormat::Html => 2,
        ClipboardFormat::Rtf => 3,
        ClipboardFormat::Png => 4,
        ClipboardFormat::DibV5 => 5,
        ClipboardFormat::Dib => 6,
        ClipboardFormat::Files => 7,
    };
    (number, &format.bytes)
}
