//! The bitmaps a kept image goes back on the clipboard as. Unlike a capture it
//! can be partly transparent: `CF_DIBV5` carries its alpha, with colours not
//! multiplied by it, and `CF_DIB`, whose readers know of no alpha, shows it
//! over white.

// -- Crate Imports --
use super::clipboard_image::dib_v5;
use crate::platform::clipboard_watch::{CapturedFormat, ClipboardFormat};
use crate::platform::image_pixels::ImagePixels;

const INFO_HEADER_BYTES: usize = 40;

/// The `CF_DIBV5` and the `CF_DIB` block of `pixels`.
pub fn image_blocks(pixels: &ImagePixels) -> [CapturedFormat; 2] {
    let opaque = pixels.bytes().chunks_exact(4).all(|pixel| pixel[3] == 255);
    let mut deep = dib_v5(pixels);
    if !opaque {
        let rows = deep.len() - pixels.bytes().len();
        deep[rows..].chunks_exact_mut(4).for_each(separate_alpha);
    }
    [
        CapturedFormat { format: ClipboardFormat::DibV5, bytes: deep },
        CapturedFormat { format: ClipboardFormat::Dib, bytes: flat_dib(pixels) },
    ]
}

/// Undo the multiplication of a pixel's colours by its alpha. A pixel with no
/// alpha has no colour.
fn separate_alpha(pixel: &mut [u8]) {
    let alpha = u32::from(pixel[3]);
    for channel in &mut pixel[..3] {
        let colour = (u32::from(*channel) * 255 + alpha / 2).checked_div(alpha);
        *channel = colour.map_or(0, |colour| colour.min(255) as u8);
    }
}

/// The image over white as a 32-bit `CF_DIB`: the 40-byte header, then the
/// rows bottom first, their fourth bytes zero as the format asks.
fn flat_dib(pixels: &ImagePixels) -> Vec<u8> {
    let mut block = Vec::with_capacity(INFO_HEADER_BYTES + pixels.bytes().len());
    // Planes 1 and 32 bits to a pixel share a word. No compression, and the
    // resolution and the palette are left unsaid.
    let header = [INFO_HEADER_BYTES as u32, pixels.width(), pixels.height(), 1 | (32 << 16), 0, pixels.bytes().len() as u32, 0, 0, 0, 0];
    block.extend(header.into_iter().flat_map(u32::to_le_bytes));
    for row in pixels.bytes().chunks_exact(pixels.width() as usize * 4).rev() {
        for pixel in row.chunks_exact(4) {
            let white = 255 - pixel[3];
            block.extend([pixel[0].saturating_add(white), pixel[1].saturating_add(white), pixel[2].saturating_add(white), 0]);
        }
    }
    block
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::image_blocks;
    use crate::hexboard::dib;
    use crate::platform::{ClipboardFormat, ImagePixels};

    #[test]
    fn an_opaque_image_reads_back_the_same_from_both_bitmaps() {
        let bytes = vec![1, 2, 3, 255, 4, 5, 6, 255, 7, 8, 9, 255, 10, 11, 12, 255, 13, 14, 15, 255, 16, 17, 18, 255];
        let pixels = ImagePixels::new(2, 3, bytes.clone()).unwrap();
        let blocks = image_blocks(&pixels);
        assert_eq!(blocks.each_ref().map(|block| block.format), [ClipboardFormat::DibV5, ClipboardFormat::Dib]);
        for block in &blocks {
            let read = dib::decode(&block.bytes).unwrap();
            assert_eq!((read.width, read.height, read.pixels), (2, 3, bytes.clone()));
        }
    }

    #[test]
    fn a_transparent_image_keeps_its_alpha_in_one_and_lies_over_white_in_the_other() {
        // Half transparent blue, then nothing at all.
        let pixels = ImagePixels::new(2, 1, vec![128, 0, 0, 128, 0, 0, 0, 0]).unwrap();
        let [deep, flat] = image_blocks(&pixels);
        assert_eq!(dib::decode(&deep.bytes).unwrap().pixels, [255, 0, 0, 128, 0, 0, 0, 0]);
        assert_eq!(dib::decode(&flat.bytes).unwrap().pixels, [255, 127, 127, 255, 255, 255, 255, 255]);
    }
}
