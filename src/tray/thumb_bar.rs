//! The thumbnail toolbar's calls as shell32 hands them over in a section:
//! the buttons (`ThumbBarAddButtons`, `ThumbBarUpdateButtons`) as a count
//! then packed 540-byte records, and the image list
//! (`ThumbBarSetImageList`) as a length then the `ImageList_Write` stream:
//! the list's header, a 32 bits per pixel bitmap of its images side by
//! side, then a mask the alpha makes needless. Every count, offset and size
//! is checked against what arrived and against Windows' own limits before
//! a byte is read; anything else refuses the whole call.

// -- Std Imports --
use std::sync::Arc;

// -- Crate Imports --
use super::admission::Refusal;
use super::section::terminated;
use super::text::one_line;
use super::wire::word_at;
use crate::ui::copy::ShownText;

/// The most buttons a toolbar holds, as Windows allows.
pub(crate) const MOST_THUMB_BUTTONS: usize = 7;
/// One button's record, and where its fields sit in it.
const BUTTON_RECORD: usize = 540;
const TIP_AT: usize = 16;
const TIP_UNITS: usize = 260;
const FLAGS_AT: usize = 536;
/// The parts of a record its mask says are given.
pub(crate) const GIVES_IMAGE: u32 = 0x1;
pub(crate) const GIVES_ICON: u32 = 0x2;
pub(crate) const GIVES_TIP: u32 = 0x4;
pub(crate) const GIVES_FLAGS: u32 = 0x8;
/// The image list's header: its magic, the one version read, and its size.
const LIST_MAGIC: [u8; 2] = *b"IL";
const LIST_VERSION: u16 = 0x0101;
const LIST_HEADER: usize = 28;
/// A bitmap's file header and the least info header.
const FILE_HEADER: usize = 14;
const INFO_HEADER: usize = 40;
/// The largest image and strip taken, in pixels, and the most images kept.
const LARGEST_IMAGE: u32 = 256;
const LARGEST_STRIP: u32 = 4096;
const MOST_IMAGES: usize = 64;

/// One button as a call gives it; the mask says which parts count.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ButtonCall {
    pub(crate) mask: u32,
    pub(crate) id: u32,
    pub(crate) image: u32,
    /// The app's icon handle value, as sent.
    pub(crate) icon: u32,
    pub(crate) tip: Option<ShownText>,
    pub(crate) flags: u32,
}

/// An image list's images, each `width` by `height` premultiplied BGRA.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ImageStrip {
    pub(crate) width: u32,
    pub(crate) height: u32,
    pub(crate) images: Vec<Arc<[u8]>>,
}

/// The buttons in a section's `data`.
pub(crate) fn decode_buttons(data: &[u8]) -> Result<Vec<ButtonCall>, Refusal> {
    let count = word_at(data, 0).ok_or(Refusal::Section)? as usize;
    if count == 0 || count > MOST_THUMB_BUTTONS || data.len() < 4 + count * BUTTON_RECORD {
        return Err(Refusal::Section);
    }
    (0..count).map(|index| button(&data[4 + index * BUTTON_RECORD..4 + (index + 1) * BUTTON_RECORD])).collect()
}

fn button(record: &[u8]) -> Result<ButtonCall, Refusal> {
    let word = |offset: usize| word_at(record, offset).ok_or(Refusal::Section);
    let mask = word(0)?;
    let tip = if mask & GIVES_TIP != 0 {
        let units = terminated(&record[TIP_AT..TIP_AT + TIP_UNITS * 2], TIP_UNITS - 1).ok_or(Refusal::Section)?;
        Some(one_line(&units))
    } else {
        None
    };
    Ok(ButtonCall { mask, id: word(4)?, image: word(8)?, icon: word(12)?, tip, flags: word(FLAGS_AT)? })
}

/// The little-endian half word at `offset`.
fn half_at(bytes: &[u8], offset: usize) -> Option<u16> {
    let slice = bytes.get(offset..offset.checked_add(2)?)?;
    Some(u16::from_le_bytes([slice[0], slice[1]]))
}

/// The image list in a section's `data`.
pub(crate) fn decode_image_list(data: &[u8]) -> Result<ImageStrip, Refusal> {
    let length = word_at(data, 0).ok_or(Refusal::Section)? as usize;
    let stream = data.get(4..4usize.checked_add(length).ok_or(Refusal::Section)?).ok_or(Refusal::Section)?;
    let half = |offset: usize| half_at(stream, offset).ok_or(Refusal::Section);
    if stream.get(..2) != Some(&LIST_MAGIC[..]) || half(2)? != LIST_VERSION {
        return Err(Refusal::Section);
    }
    let (count, width, height) = (usize::from(half(4)?).min(MOST_IMAGES), u32::from(half(10)?), u32::from(half(12)?));
    if !(1..=LARGEST_IMAGE).contains(&width) || !(1..=LARGEST_IMAGE).contains(&height) {
        return Err(Refusal::Section);
    }
    let bitmap = stream.get(LIST_HEADER..).ok_or(Refusal::Section)?;
    let strip = Strip::read(bitmap)?;
    let columns = (strip.width / width).max(1) as usize;
    let images = (0..count)
        .map(|index| strip.image((index % columns) as u32 * width, (index / columns) as u32 * height, width, height))
        .collect::<Option<Vec<_>>>()
        .ok_or(Refusal::Section)?;
    Ok(ImageStrip { width, height, images })
}

/// A 32 bits per pixel bitmap's pixels, as the stream holds them.
struct Strip<'a> {
    width: u32,
    height: u32,
    bottom_up: bool,
    pixels: &'a [u8],
}

impl<'a> Strip<'a> {
    fn read(bitmap: &'a [u8]) -> Result<Strip<'a>, Refusal> {
        let word = |offset: usize| word_at(bitmap, offset).ok_or(Refusal::Section);
        if bitmap.get(..2) != Some(&b"BM"[..]) || (word(FILE_HEADER)? as usize) < INFO_HEADER {
            return Err(Refusal::Section);
        }
        let (width, height) = (word(FILE_HEADER + 4)? as i32, word(FILE_HEADER + 8)? as i32);
        let bits = half_at(bitmap, FILE_HEADER + 14).ok_or(Refusal::Section)?;
        let compression = word(FILE_HEADER + 16)?;
        let (width, rows) = (width.unsigned_abs(), height.unsigned_abs());
        if width == 0 || rows == 0 || width > LARGEST_STRIP || rows > LARGEST_STRIP || bits != 32 || compression != 0 {
            return Err(Refusal::Section);
        }
        let start = word(10)? as usize;
        let size = width as usize * rows as usize * 4;
        let pixels = bitmap.get(start..start.checked_add(size).ok_or(Refusal::Section)?).ok_or(Refusal::Section)?;
        Ok(Strip { width, height: rows, bottom_up: height > 0, pixels })
    }

    /// The `width` by `height` image at `left`, `top`, premultiplied.
    fn image(&self, left: u32, top: u32, width: u32, height: u32) -> Option<Arc<[u8]>> {
        if left + width > self.width || top + height > self.height {
            return None;
        }
        let mut bytes = Vec::with_capacity(width as usize * height as usize * 4);
        for y in top..top + height {
            let row = if self.bottom_up { self.height - 1 - y } else { y };
            let start = (row as usize * self.width as usize + left as usize) * 4;
            bytes.extend_from_slice(self.pixels.get(start..start + width as usize * 4)?);
        }
        premultiply(&mut bytes);
        Some(bytes.into())
    }
}

/// Make BGRA `bytes` premultiplied: an image with no alpha at all is opaque,
/// one already premultiplied (no colour above its alpha) stays as it is.
pub(super) fn premultiply(bytes: &mut [u8]) {
    let pixels = || bytes.chunks_exact(4);
    if pixels().all(|pixel| pixel[3] == 0) {
        bytes.chunks_exact_mut(4).for_each(|pixel| pixel[3] = 255);
        return;
    }
    if pixels().all(|pixel| pixel[..3].iter().all(|channel| *channel <= pixel[3])) {
        return;
    }
    for pixel in bytes.chunks_exact_mut(4) {
        let alpha = u16::from(pixel[3]);
        for channel in &mut pixel[..3] {
            *channel = ((u16::from(*channel) * alpha + 127) / 255) as u8;
        }
    }
}
