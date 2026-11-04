//! A captured image through WIC: encoded as a PNG in memory, and scaled down
//! for a thumbnail. The image goes into a WIC bitmap straight from its
//! premultiplied pixels, and the encoder is the one that stores a picked
//! picture (`image_codec`), so the file holds the image chunks and nothing
//! else: no text, no time stamp, no camera data. Both run on the snap output
//! worker, in its apartment.

// -- Windows Imports --
use windows::Win32::Graphics::Imaging::{
    GUID_WICPixelFormat32bppPBGRA, IWICBitmap, IWICImagingFactory, WICBitmapInterpolationModeFant,
};
use windows::core::Interface;

// -- Crate Imports --
use super::super::image_codec::{encode_png, imaging_factory, unreadable};
use super::super::image_pixels::ImagePixels;
use super::super::picture_rules::PictureRefusal;

/// The image as a PNG.
pub fn encode_image(pixels: &ImagePixels) -> Result<Vec<u8>, PictureRefusal> {
    let factory = imaging_factory()?;
    let bitmap = bitmap_of(&factory, pixels)?;
    // SAFETY: the factory and the bitmap were made on this thread, which is in
    // a COM apartment.
    unsafe { encode_png(&factory, &bitmap.cast().map_err(unreadable)?, pixels.width(), pixels.height()) }
}

/// The image scaled to `width` by `height` with the Fant filter.
pub fn scale_image(pixels: &ImagePixels, width: u32, height: u32) -> Result<ImagePixels, PictureRefusal> {
    let factory = imaging_factory()?;
    let bitmap = bitmap_of(&factory, pixels)?;
    let stride = width.checked_mul(4).ok_or(PictureRefusal::TooLarge)?;
    let mut bytes = vec![0u8; stride as usize * height as usize];
    // SAFETY: a scaler reading the bitmap on this thread, and a copy into a
    // buffer of exactly stride times height bytes.
    unsafe {
        let scaler = factory.CreateBitmapScaler().map_err(unreadable)?;
        scaler.Initialize(&bitmap, width, height, WICBitmapInterpolationModeFant).map_err(unreadable)?;
        scaler.CopyPixels(std::ptr::null(), stride, &mut bytes).map_err(unreadable)?;
    }
    ImagePixels::new(width, height, bytes).ok_or(PictureRefusal::Unreadable)
}

fn bitmap_of(factory: &IWICImagingFactory, pixels: &ImagePixels) -> Result<IWICBitmap, PictureRefusal> {
    let stride = pixels.width().checked_mul(4).ok_or(PictureRefusal::TooLarge)?;
    // SAFETY: WIC copies the buffer, which holds stride times height bytes.
    unsafe {
        factory
            .CreateBitmapFromMemory(pixels.width(), pixels.height(), &GUID_WICPixelFormat32bppPBGRA, stride, pixels.bytes())
            .map_err(unreadable)
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{encode_image, scale_image};
    use crate::platform::{ComApartment, ImagePixels};

    /// The chunks of a PNG, in order, each as its type and data.
    fn chunks(png: &[u8]) -> Vec<(String, Vec<u8>)> {
        assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n");
        let mut found = Vec::new();
        let mut at = 8;
        while at < png.len() {
            let length = u32::from_be_bytes(png[at..at + 4].try_into().unwrap()) as usize;
            let kind = String::from_utf8_lossy(&png[at + 4..at + 8]).into_owned();
            found.push((kind, png[at + 8..at + 8 + length].to_vec()));
            at += 12 + length;
        }
        assert_eq!(at, png.len(), "the chunks fill the file");
        found
    }

    fn opaque(width: u32, height: u32, bgra: [u8; 4]) -> ImagePixels {
        ImagePixels::new(width, height, bgra.repeat(width as usize * height as usize)).expect("whole pixels")
    }

    #[test]
    fn a_png_holds_image_chunks_and_nothing_that_describes_where_it_came_from() {
        let _apartment = ComApartment::enter_single_threaded();
        let png = encode_image(&opaque(7, 3, [200, 100, 50, 255])).expect("a plain image encodes");
        let found = chunks(&png);
        let kinds: Vec<&str> = found.iter().map(|(kind, _)| kind.as_str()).collect();
        for forbidden in ["tEXt", "iTXt", "zTXt", "tIME", "eXIf"] {
            assert!(!kinds.contains(&forbidden), "{forbidden} in {kinds:?}");
        }
        assert_eq!(kinds.first(), Some(&"IHDR"));
        assert_eq!(kinds.last(), Some(&"IEND"));
        assert!(kinds.contains(&"IDAT"));
        for kind in &kinds {
            assert!(["IHDR", "IDAT", "IEND", "sRGB", "gAMA", "cHRM", "pHYs"].contains(kind), "{kind} in {kinds:?}");
        }
        let header = &found[0].1;
        assert_eq!(u32::from_be_bytes(header[..4].try_into().unwrap()), 7);
        assert_eq!(u32::from_be_bytes(header[4..8].try_into().unwrap()), 3);
    }

    #[test]
    fn a_thumbnail_keeps_the_colour_at_the_new_size() {
        let _apartment = ComApartment::enter_single_threaded();
        let small = scale_image(&opaque(16, 8, [10, 20, 30, 255]), 4, 2).expect("a scale down");
        assert_eq!((small.width(), small.height()), (4, 2));
        for pixel in small.bytes().chunks_exact(4) {
            assert_eq!(pixel, [10, 20, 30, 255]);
        }
    }
}
