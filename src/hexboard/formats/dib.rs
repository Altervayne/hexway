//! A `CF_DIB` or `CF_DIBV5` block decoded to straight BGRA, top row first: a
//! bitmap header of 40 to 124 bytes, its masks or colour table, then the rows.
//! Uncompressed and bit-field bitmaps of 1 to 32 bits are read. A bitmap
//! without alpha, or whose alpha is zero everywhere, is opaque.

// -- Crate Imports --
use super::{FormatError, double_word, word};

/// The most pixels decoded.
const MOST_PIXELS: u64 = 64 * 1024 * 1024;

const INFO_HEADER: usize = 40;
/// From this header size the colour masks are inside the header.
const MASKS_HEADER: usize = 52;
/// From this header size the alpha mask is inside the header too.
const ALPHA_HEADER: usize = 56;
const HEADER_SIZES: [usize; 5] = [INFO_HEADER, MASKS_HEADER, ALPHA_HEADER, 108, 124];
const BI_RGB: u32 = 0;
const BI_BITFIELDS: u32 = 3;

/// A decoded image.
/// Its `Debug` form gives sizes in place of anything copied.
#[derive(Clone, PartialEq, Eq)]
pub struct Image {
    pub width: u32,
    pub height: u32,
    /// Four bytes a pixel: blue, green, red, alpha.
    pub pixels: Vec<u8>,
}

impl std::fmt::Debug for Image {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "Image({}x{}, {} bytes)", self.width, self.height, self.pixels.len())
    }
}

/// What the header and what follows it say of the rows.
struct Layout<'a> {
    width: usize,
    height: usize,
    top_down: bool,
    bits: usize,
    /// Red, green, blue and alpha, for 16 and 32 bits.
    masks: [u32; 4],
    /// Four bytes an entry, blue first, for 8 bits and fewer.
    table: &'a [u8],
    stride: usize,
    /// `height` rows of `stride` bytes.
    rows: &'a [u8],
}

/// The image of the block `bytes`.
pub fn decode(bytes: &[u8]) -> Result<Image, FormatError> {
    let layout = read_layout(bytes)?;
    let length = layout.width * layout.height * 4;
    let mut pixels = Vec::new();
    pixels.try_reserve_exact(length).map_err(|_| FormatError::TooLarge)?;
    for line in 0..layout.height {
        let from = if layout.top_down { line } else { layout.height - 1 - line };
        let row = &layout.rows[from * layout.stride..][..layout.stride];
        for x in 0..layout.width {
            pixels.extend(pixel(&layout, row, x)?);
        }
    }
    if pixels.chunks_exact(4).all(|pixel| pixel[3] == 0) {
        pixels.chunks_exact_mut(4).for_each(|pixel| pixel[3] = 255);
    }
    Ok(Image { width: layout.width as u32, height: layout.height as u32, pixels })
}

/// Read and check everything before the pixels. The sizes returned fit the
/// block, and `width * height * 4` fits a `usize`.
fn read_layout(bytes: &[u8]) -> Result<Layout<'_>, FormatError> {
    let header = double_word(bytes, 0)? as usize;
    if !HEADER_SIZES.contains(&header) {
        return Err(FormatError::Unsupported);
    }
    if bytes.len() < header {
        return Err(FormatError::Truncated);
    }
    let width = double_word(bytes, 4)? as i32;
    let height = double_word(bytes, 8)? as i32;
    if width <= 0 || height == 0 || word(bytes, 12)? != 1 {
        return Err(FormatError::Malformed);
    }
    let (width, top_down, height) = (width as u32, height < 0, height.unsigned_abs());
    if u64::from(width) * u64::from(height) > MOST_PIXELS {
        return Err(FormatError::TooLarge);
    }
    let bits = word(bytes, 14)?;
    let compression = double_word(bytes, 16)?;
    let fields = compression == BI_BITFIELDS && matches!(bits, 16 | 32);
    if !matches!(bits, 1 | 4 | 8 | 16 | 24 | 32) || !(compression == BI_RGB || fields) {
        return Err(FormatError::Unsupported);
    }

    let mut start = header;
    let mut masks = match bits {
        16 => [0x7C00, 0x03E0, 0x001F, 0],
        _ => [0x00FF_0000, 0x0000_FF00, 0x0000_00FF, 0],
    };
    if fields {
        for (channel, mask) in masks.iter_mut().take(3).enumerate() {
            *mask = double_word(bytes, INFO_HEADER + channel * 4)?;
        }
        if header == INFO_HEADER {
            start += 12;
        } else if header > ALPHA_HEADER && bytes.get(header..header + 12) == bytes.get(INFO_HEADER..INFO_HEADER + 12) {
            // Some writers repeat the masks after a header that holds them.
            start += 12;
        }
    }
    if header >= ALPHA_HEADER && bits == 32 {
        masks[3] = double_word(bytes, 52)?;
    }

    let used = double_word(bytes, 32)? as usize;
    let most = if bits <= 8 { 1usize << bits } else { 256 };
    if used > most {
        return Err(FormatError::Malformed);
    }
    let entries = if used == 0 && bits <= 8 { most } else { used };
    let pixels_at = start.checked_add(entries * 4).ok_or(FormatError::Truncated)?;
    let table = bytes.get(start..pixels_at).ok_or(FormatError::Truncated)?;

    let (width, height, bits) = (width as usize, height as usize, usize::from(bits));
    // Rows are padded to four bytes.
    let stride = width.checked_mul(bits).ok_or(FormatError::TooLarge)?.div_ceil(32) * 4;
    let size = stride.checked_mul(height).ok_or(FormatError::TooLarge)?;
    let end = pixels_at.checked_add(size).ok_or(FormatError::Truncated)?;
    let rows = bytes.get(pixels_at..end).ok_or(FormatError::Truncated)?;
    Ok(Layout { width, height, top_down, bits, masks, table, stride, rows })
}

/// Pixel `x` of `row` as BGRA.
fn pixel(layout: &Layout<'_>, row: &[u8], x: usize) -> Result<[u8; 4], FormatError> {
    let value = match layout.bits {
        24 => {
            let at = x * 3;
            return Ok([row[at], row[at + 1], row[at + 2], 255]);
        }
        32 => double_word(row, x * 4)?,
        16 => u32::from(word(row, x * 2)?),
        bits => {
            let at = x * bits;
            let index = usize::from(row[at / 8] >> (8 - bits - at % 8)) & ((1 << bits) - 1);
            let entry = layout.table.get(index * 4..index * 4 + 3).ok_or(FormatError::Malformed)?;
            return Ok([entry[0], entry[1], entry[2], 255]);
        }
    };
    let [red, green, blue, alpha] = layout.masks;
    let opacity = if alpha == 0 { 255 } else { channel(value, alpha) };
    Ok([channel(value, blue), channel(value, green), channel(value, red), opacity])
}

/// The bits of `value` under `mask`, scaled to a byte.
fn channel(value: u32, mask: u32) -> u8 {
    if mask == 0 {
        return 0;
    }
    let shift = mask.trailing_zeros();
    let most = u64::from(mask >> shift);
    (u64::from((value & mask) >> shift) * 255 / most) as u8
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{FormatError, decode};

    /// A block of a `size` byte header, then `rest`.
    fn block(size: u32, width: i32, height: i32, bits: u16, compression: u32, rest: &[u8]) -> Vec<u8> {
        let mut bytes = vec![0; size as usize];
        bytes[..4].copy_from_slice(&size.to_le_bytes());
        bytes[4..8].copy_from_slice(&width.to_le_bytes());
        bytes[8..12].copy_from_slice(&height.to_le_bytes());
        bytes[12..14].copy_from_slice(&1u16.to_le_bytes());
        bytes[14..16].copy_from_slice(&bits.to_le_bytes());
        bytes[16..20].copy_from_slice(&compression.to_le_bytes());
        bytes.extend_from_slice(rest);
        bytes
    }

    fn words(values: &[u32]) -> Vec<u8> {
        values.iter().flat_map(|value| value.to_le_bytes()).collect()
    }

    /// A V5 block of one row of two pixels with alpha.
    fn v5(rest: &[u8]) -> Vec<u8> {
        let mut bytes = block(124, 2, 1, 32, 3, rest);
        bytes[40..56].copy_from_slice(&words(&[0x00FF_0000, 0x0000_FF00, 0x0000_00FF, 0xFF00_0000]));
        bytes
    }

    /// One block of each layout read.
    fn samples() -> Vec<Vec<u8>> {
        let mut paletted = block(40, 3, 2, 4, 0, &[]);
        paletted[32] = 2;
        paletted.extend([1, 2, 3, 0, 4, 5, 6, 0, 0x01, 0x10, 0, 0, 0x10, 0x00, 0, 0]);
        vec![
            block(40, 1, 2, 24, 0, &[1, 2, 3, 0, 4, 5, 6, 0]),
            block(40, 2, 1, 32, 0, &[1, 2, 3, 0, 4, 5, 6, 0]),
            block(40, 1, 1, 16, 3, &[words(&[0xF800, 0x07E0, 0x001F]), vec![0x1F, 0xF8, 0, 0]].concat()),
            v5(&[1, 2, 3, 4, 5, 6, 7, 8]),
            paletted,
        ]
    }

    #[test]
    fn rows_come_out_top_first_as_bgra() {
        let images: Vec<Vec<u8>> = samples().iter().map(|bytes| decode(bytes).expect("decoded").pixels).collect();
        assert_eq!(images[0], [4, 5, 6, 255, 1, 2, 3, 255]);
        assert_eq!(images[2], [255, 0, 255, 255]);
        assert_eq!(images[4][..12], [4, 5, 6, 255, 1, 2, 3, 255, 1, 2, 3, 255]);
        assert_eq!(images[4][12..], [1, 2, 3, 255, 4, 5, 6, 255, 4, 5, 6, 255]);
        let top_down = decode(&block(40, 1, -2, 24, 0, &[1, 2, 3, 0, 4, 5, 6, 0])).unwrap();
        assert_eq!((top_down.height, top_down.pixels), (2, vec![1, 2, 3, 255, 4, 5, 6, 255]));
    }

    #[test]
    fn alpha_is_kept_when_present_and_opaque_when_absent() {
        assert_eq!(decode(&samples()[1]).unwrap().pixels, [1, 2, 3, 255, 4, 5, 6, 255]);
        assert_eq!(decode(&samples()[3]).unwrap().pixels, [1, 2, 3, 4, 5, 6, 7, 8]);
        assert_eq!(decode(&v5(&[1, 2, 3, 0, 5, 6, 7, 0])).unwrap().pixels, [1, 2, 3, 255, 5, 6, 7, 255]);
    }

    #[test]
    fn masks_repeated_after_a_v5_header_are_skipped() {
        let repeated = [words(&[0x00FF_0000, 0x0000_FF00, 0x0000_00FF]), vec![1, 2, 3, 4, 5, 6, 7, 8]].concat();
        assert_eq!(decode(&v5(&repeated)).unwrap().pixels, [1, 2, 3, 4, 5, 6, 7, 8]);
    }

    #[test]
    fn a_block_cut_at_any_byte_is_refused() {
        for bytes in samples() {
            assert!(decode(&bytes).is_ok());
            for length in 0..bytes.len() {
                assert!(decode(&bytes[..length]).is_err(), "{length} of {}", bytes.len());
            }
        }
    }

    #[test]
    fn a_damaged_header_byte_never_panics() {
        for bytes in samples() {
            for at in 0..bytes.len() {
                for value in [0, 1, 0x7F, 0x80, 0xFF] {
                    let mut damaged = bytes.clone();
                    damaged[at] = value;
                    let _ = decode(&damaged);
                }
            }
        }
    }

    #[test]
    fn stated_sizes_are_refused_before_anything_is_allocated() {
        let refused = |width, height, bits| decode(&block(40, width, height, bits, 0, &[0; 8])).unwrap_err();
        assert_eq!(refused(i32::MAX, i32::MAX, 32), FormatError::TooLarge);
        assert_eq!(refused(i32::MAX, i32::MIN, 32), FormatError::TooLarge);
        assert_eq!(refused(8192, 8192, 32), FormatError::Truncated);
        assert_eq!(refused(8193, 8192, 1), FormatError::TooLarge);
        assert_eq!(refused(-1, 1, 32), FormatError::Malformed);
        assert_eq!(refused(1, 0, 32), FormatError::Malformed);
        assert_eq!(refused(1, 1, 2), FormatError::Unsupported);
        let core = [words(&[12]), vec![0; 64]].concat();
        assert_eq!(decode(&core).unwrap_err(), FormatError::Unsupported);
        assert_eq!(decode(&block(40, 1, 1, 8, 1, &[0; 1100])).unwrap_err(), FormatError::Unsupported);
        let mut colours = block(40, 1, 1, 8, 0, &[0; 8]);
        colours[32..36].copy_from_slice(&u32::MAX.to_le_bytes());
        assert_eq!(decode(&colours).unwrap_err(), FormatError::Malformed);
        colours[32..36].copy_from_slice(&1u32.to_le_bytes());
        colours[44] = 5;
        assert_eq!(decode(&colours).unwrap_err(), FormatError::Malformed, "an index past the table");
    }
}
