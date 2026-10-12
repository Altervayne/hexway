//! Pictures decoded for showing, on the imagery worker: Hexway's own stored
//! PNG straight to the exact pixel size of the box it fills, covering the
//! box around a focal point at a zoom, or contained in it; and a player's
//! art from the bytes in memory, centred and cropped to its box, never
//! written anywhere: only a PNG, JPEG, BMP or GIF by its first bytes, so no
//! other codec Windows has ever reads a player's bytes. The same caps apply
//! to both.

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

// ##########
// # Decode #
// ##########

/// Hexway's stored PNG at `path`, decoded for a `box_width` by `box_height`
/// pixel box as `fit` says: premultiplied BGRA at exactly the size it draws.
pub fn decode_picture(
    path: &Path,
    (box_width, box_height): (u32, u32),
    fit: PictureFit,
) -> Result<ImagePixels, PictureRefusal> {
    let file_bytes = std::fs::metadata(path)
        .map_err(|_| PictureRefusal::Unreadable)?
        .len();
    if file_bytes > MAXIMUM_STORED_BYTES {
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
    pixels_for_box(&factory, &frame, (width, height), (box_width, box_height), fit)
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
    if width > MAXIMUM_SIDE || height > MAXIMUM_SIDE {
        return Err(PictureRefusal::TooManyPixels);
    }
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
    use super::is_art_format;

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
