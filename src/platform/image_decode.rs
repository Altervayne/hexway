//! Pictures decoded for showing, on the imagery worker: Hexway's own stored
//! PNG straight to the exact pixel size of the box it fills, covering the
//! box around a focal point at a zoom, or contained in it; and a player's
//! art from the bytes in memory, centred and cropped to its box, never
//! written anywhere: only a PNG, JPEG, BMP or GIF by its first bytes, so no
//! other codec Windows has ever reads a player's bytes. The same caps apply
//! to both. A capture PNG (a screenshot as it is now on disk) is far larger
//! than a stored picture, so its caller names its own cap on the file.

// -- Std Imports --
use std::path::Path;

// -- Windows Imports --
use windows::Win32::Graphics::Imaging::{
    GUID_ContainerFormatPng, GUID_WICPixelFormat32bppPBGRA, IWICBitmapFrameDecode, IWICBitmapSource,
    IWICImagingFactory, WICBitmapDitherTypeNone, WICBitmapInterpolationModeFant, WICBitmapPaletteTypeCustom,
    WICDecodeMetadataCacheOnDemand, WICRect,
};
use windows::Win32::UI::Shell::SHCreateMemStream;
use windows::core::Interface;

// -- Crate Imports --
use super::image_codec::{chosen_frame, imaging_factory, open_decoder, unreadable};
use super::image_pixels::ImagePixels;
use super::picture_rules::{MAXIMUM_SIDE, PictureFit, PictureRefusal, contain_size, cover_crop};

/// The largest picture Hexway decodes for display.
const MAXIMUM_STORED_BYTES: u64 = 8 * 1024 * 1024;
/// The largest side a capture PNG may declare: a capture of every screen
/// side by side passes a stored picture's side.
const MAXIMUM_CAPTURE_SIDE: u32 = 32_768;
/// The most pixels a capture PNG may declare: a long side alone does not
/// bound what a decode holds.
const MAXIMUM_CAPTURE_PIXELS: u64 = 128 * 1000 * 1000;

/// What a PNG file may be before it is decoded.
#[derive(Clone, Copy, Debug)]
struct DecodeCaps {
    bytes: u64,
    side: u32,
    pixels: u64,
}

const STORED_CAPS: DecodeCaps = DecodeCaps { bytes: MAXIMUM_STORED_BYTES, side: MAXIMUM_SIDE, pixels: u64::MAX };

/// The most pixels a still read for the clipboard may declare: it is held
/// whole, four bytes to a pixel, beside its PNG.
pub const MAXIMUM_COPY_PIXELS: u64 = 64 * 1000 * 1000;
/// What a PNG read for the clipboard may be: the bytes are bounded by the
/// caller that read them.
const COPY_CAPS: DecodeCaps = DecodeCaps { bytes: u64::MAX, side: MAXIMUM_CAPTURE_SIDE, pixels: MAXIMUM_COPY_PIXELS };

// ##########
// # Decode #
// ##########

/// Hexway's stored PNG at `path`, decoded for a `box_width` by `box_height`
/// pixel box as `fit` says: premultiplied BGRA at exactly the size it draws.
pub fn decode_picture(path: &Path, box_size: (u32, u32), fit: PictureFit) -> Result<ImagePixels, PictureRefusal> {
    decode_png_file(path, box_size, fit, STORED_CAPS)
}

/// A capture PNG at `path` (a screenshot as saved, or one the history kept),
/// decoded whole inside a `box_width` by `box_height` pixel box: a file
/// past `maximum_bytes`, or declaring more than `MAXIMUM_CAPTURE_PIXELS`,
/// is refused before a pixel of it is decoded.
pub fn decode_capture_png(path: &Path, box_size: (u32, u32), maximum_bytes: u64) -> Result<ImagePixels, PictureRefusal> {
    let caps = DecodeCaps { bytes: maximum_bytes, side: MAXIMUM_CAPTURE_SIDE, pixels: MAXIMUM_CAPTURE_PIXELS };
    decode_png_file(path, box_size, PictureFit::Contain, caps)
}

/// A capture PNG, already read into `png`, decoded at its own size for
/// putting it on the clipboard: refused when it is not a PNG, or declares
/// more than `MAXIMUM_COPY_PIXELS`. The caller bounds the bytes it read.
pub fn decode_capture_whole(png: &[u8]) -> Result<ImagePixels, PictureRefusal> {
    let factory = imaging_factory()?;
    // SAFETY: a memory stream over a copy of `png`, read by this thread's
    // decoder and released with it.
    let decoder = unsafe {
        let stream = SHCreateMemStream(Some(png)).ok_or(PictureRefusal::Unreadable)?;
        factory.CreateDecoderFromStream(&stream, std::ptr::null(), WICDecodeMetadataCacheOnDemand)
    }
    .map_err(unreadable)?;
    // SAFETY: reads the container format of this thread's decoder.
    let container = unsafe { decoder.GetContainerFormat() }.map_err(unreadable)?;
    if container != GUID_ContainerFormatPng {
        return Err(PictureRefusal::Unreadable);
    }
    let (frame, width, height) = chosen_frame(&decoder)?;
    check_frame_size((width, height), COPY_CAPS)?;
    pixels_for_box(&factory, &frame, (width, height), (width, height), PictureFit::Contain)
}

/// Whether a frame of `width` by `height` passes `caps`' side and pixel
/// count.
fn check_frame_size((width, height): (u32, u32), caps: DecodeCaps) -> Result<(), PictureRefusal> {
    let too_many = width > caps.side || height > caps.side || u64::from(width) * u64::from(height) > caps.pixels;
    if too_many { Err(PictureRefusal::TooManyPixels) } else { Ok(()) }
}

/// The PNG at `path` decoded for a box as `fit` says, refused past `caps`;
/// without a box, at the size it declares.
fn decode_png_file(path: &Path, box_size: (u32, u32), fit: PictureFit, caps: DecodeCaps) -> Result<ImagePixels, PictureRefusal> {
    let file_bytes = std::fs::metadata(path).map_err(|_| PictureRefusal::Unreadable)?.len();
    if file_bytes > caps.bytes {
        return Err(PictureRefusal::TooLarge);
    }
    let factory = imaging_factory()?;
    let decoder = open_decoder(&factory, path)?;
    // SAFETY: reads the container format of this thread's decoder.
    let container = unsafe { decoder.GetContainerFormat() }.map_err(unreadable)?;
    if container != GUID_ContainerFormatPng {
        return Err(PictureRefusal::Unreadable);
    }
    let (frame, width, height) = chosen_frame(&decoder)?;
    check_frame_size((width, height), caps)?;
    pixels_for_box(&factory, &frame, (width, height), box_size, fit)
}

/// The bytes a player gave for its art (PNG, JPEG, BMP, or a GIF's first
/// frame), decoded from memory to fill a `box_width` by `box_height` pixel
/// box, centred and cropped to it. The same caps as a stored picture apply.
pub fn decode_art(bytes: &[u8], box_size: (u32, u32)) -> Result<ImagePixels, PictureRefusal> {
    if bytes.is_empty() || bytes.len() as u64 > MAXIMUM_STORED_BYTES {
        return Err(PictureRefusal::TooLarge);
    }
    if !is_art_format(bytes) {
        return Err(PictureRefusal::Unreadable);
    }
    let factory = imaging_factory()?;
    // SAFETY: a memory stream over a copy of `bytes`, read by this thread's
    // decoder and released with it.
    let decoder = unsafe {
        let stream = SHCreateMemStream(Some(bytes)).ok_or(PictureRefusal::Unreadable)?;
        factory.CreateDecoderFromStream(&stream, std::ptr::null(), WICDecodeMetadataCacheOnDemand)
    }
    .map_err(unreadable)?;
    let (frame, width, height) = chosen_frame(&decoder)?;
    if width > MAXIMUM_SIDE || height > MAXIMUM_SIDE {
        return Err(PictureRefusal::TooManyPixels);
    }
    let cover = PictureFit::Cover {
        focus: (0.5, 0.5),
        zoom: 1.0,
    };
    pixels_for_box(&factory, &frame, (width, height), box_size, cover)
}

/// Whether `bytes` start as a PNG, a JPEG, a BMP or a GIF.
fn is_art_format(bytes: &[u8]) -> bool {
    const SIGNATURES: [&[u8]; 5] = [b"\x89PNG\r\n\x1a\n", b"\xFF\xD8\xFF", b"BM", b"GIF87a", b"GIF89a"];
    SIGNATURES.iter().any(|signature| bytes.starts_with(signature))
}

/// `frame`, `width` by `height`, decoded for a box as `fit` says:
/// premultiplied BGRA at exactly the size it draws.
fn pixels_for_box(
    factory: &IWICImagingFactory,
    frame: &IWICBitmapFrameDecode,
    (width, height): (u32, u32),
    (box_width, box_height): (u32, u32),
    fit: PictureFit,
) -> Result<ImagePixels, PictureRefusal> {
    let box_size = (box_width.max(1), box_height.max(1));
    // SAFETY: WIC objects of one factory on this thread; the pixel buffer is
    // sized for the stride and height it is copied with.
    unsafe {
        let (source, out_width, out_height): (IWICBitmapSource, u32, u32) = match fit {
            PictureFit::Cover { focus, zoom } => {
                let (left, top, shown_width, shown_height) =
                    cover_crop((width, height), box_size, focus, zoom);
                let clipper = factory.CreateBitmapClipper().map_err(unreadable)?;
                let rectangle = WICRect {
                    X: left as i32,
                    Y: top as i32,
                    Width: shown_width as i32,
                    Height: shown_height as i32,
                };
                clipper.Initialize(frame, &rectangle).map_err(unreadable)?;
                (clipper.cast().map_err(unreadable)?, box_size.0, box_size.1)
            }
            PictureFit::Contain => {
                let (fitted_width, fitted_height) = contain_size((width, height), box_size);
                (
                    frame.cast().map_err(unreadable)?,
                    fitted_width,
                    fitted_height,
                )
            }
        };
        let scaler = factory.CreateBitmapScaler().map_err(unreadable)?;
        scaler
            .Initialize(
                &source,
                out_width,
                out_height,
                WICBitmapInterpolationModeFant,
            )
            .map_err(unreadable)?;
        let converter = factory.CreateFormatConverter().map_err(unreadable)?;
        converter
            .Initialize(
                &scaler,
                &GUID_WICPixelFormat32bppPBGRA,
                WICBitmapDitherTypeNone,
                None,
                0.0,
                WICBitmapPaletteTypeCustom,
            )
            .map_err(unreadable)?;
        let stride = out_width * 4;
        let mut bytes = vec![0u8; stride as usize * out_height as usize];
        converter
            .CopyPixels(std::ptr::null(), stride, &mut bytes)
            .map_err(unreadable)?;
        ImagePixels::new(out_width, out_height, bytes).ok_or(PictureRefusal::Unreadable)
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{
        COPY_CAPS, DecodeCaps, MAXIMUM_CAPTURE_PIXELS, MAXIMUM_CAPTURE_SIDE, STORED_CAPS, check_frame_size,
        decode_capture_png, decode_capture_whole, is_art_format,
    };
    use crate::config::scratch::ScratchDirectory;
    use crate::platform::{ComApartment, ImagePixels, PictureRefusal, encode_image};

    #[test]
    fn a_capture_is_refused_past_its_side_or_its_pixel_count_and_a_stored_picture_by_its_side_alone() {
        let capture = DecodeCaps { bytes: 0, side: MAXIMUM_CAPTURE_SIDE, pixels: MAXIMUM_CAPTURE_PIXELS };
        assert_eq!(check_frame_size((15_360, 8_640), capture), Err(PictureRefusal::TooManyPixels), "132.7 megapixels");
        assert_eq!(check_frame_size((16_000, 8_000), capture), Ok(()), "128 megapixels exactly");
        assert_eq!(check_frame_size((16_000, 8_001), capture), Err(PictureRefusal::TooManyPixels));
        assert_eq!(check_frame_size((32_769, 1), capture), Err(PictureRefusal::TooManyPixels), "past the side");
        assert_eq!(check_frame_size((32_768, 3_000), capture), Ok(()));
        assert_eq!(check_frame_size((8_192, 8_192), STORED_CAPS), Ok(()), "a stored picture: its side alone");
        assert_eq!(check_frame_size((8_193, 1), STORED_CAPS), Err(PictureRefusal::TooManyPixels));
    }

    #[test]
    fn a_capture_png_is_decoded_whole_inside_its_box_and_refused_past_its_cap() {
        let _apartment = ComApartment::enter_multithreaded();
        let scratch = ScratchDirectory::new("image_decode_capture");
        let image = ImagePixels::new(40, 20, [30, 60, 90, 255].repeat(800)).expect("pixels");
        let png = encode_image(&image).expect("encoded");
        let path = scratch.write("Screenshot.png", &png);
        let decoded = decode_capture_png(&path, (10, 10), 64 * 1024 * 1024).expect("decoded");
        assert_eq!((decoded.width(), decoded.height()), (10, 5), "contained, its shape kept");
        assert_eq!(decode_capture_png(&path, (10, 10), png.len() as u64 - 1), Err(PictureRefusal::TooLarge));
        assert_eq!(decode_capture_png(&scratch.path.join("gone.png"), (10, 10), 1024), Err(PictureRefusal::Unreadable));
    }

    #[test]
    fn a_still_for_the_clipboard_is_refused_past_64_megapixels_and_decoded_at_its_own_size() {
        assert_eq!(check_frame_size((8_000, 8_000), COPY_CAPS), Ok(()), "64 megapixels exactly");
        assert_eq!(check_frame_size((8_000, 8_001), COPY_CAPS), Err(PictureRefusal::TooManyPixels));
        assert_eq!(check_frame_size((32_769, 1), COPY_CAPS), Err(PictureRefusal::TooManyPixels), "past the side");
        let _apartment = ComApartment::enter_multithreaded();
        let image = ImagePixels::new(40, 20, [30, 60, 90, 255].repeat(800)).expect("pixels");
        let png = encode_image(&image).expect("encoded");
        let whole = decode_capture_whole(&png).expect("decoded");
        assert_eq!((whole.width(), whole.height()), (40, 20), "never scaled");
        assert_eq!(decode_capture_whole(b"not a picture at all"), Err(PictureRefusal::Unreadable));
        assert_eq!(decode_capture_whole(&[]), Err(PictureRefusal::Unreadable));
    }

    #[test]
    fn art_is_read_only_as_a_png_a_jpeg_a_bmp_or_a_gif() {
        assert!(is_art_format(b"\x89PNG\r\n\x1a\nrest"));
        assert!(is_art_format(b"\xFF\xD8\xFF\xE0rest"));
        assert!(is_art_format(b"BMrest"));
        assert!(is_art_format(b"GIF89arest") && is_art_format(b"GIF87arest"));
        assert!(!is_art_format(b"II*\x00tiff"));
        assert!(!is_art_format(b"RIFF....WEBP"));
        assert!(!is_art_format(b"\x00\x00\x01\x00icon"));
        assert!(!is_art_format(b"B"));
    }
}
