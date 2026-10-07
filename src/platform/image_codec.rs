//! Pictures through WIC, on the imagery worker. Importing a picture the
//! person picked checks its file size (an empty one is refused as such) and
//! then its pixel size before a single pixel is decoded (a small file can
//! declare a huge image), by the rules in `picture_rules`, takes one frame
//! (an icon's largest, an animation's first), shrinks it to fit a longest
//! side without ever enlarging it, and encodes it as PNG in memory for the
//! write-once store. Showing one decodes Hexway's own stored PNG straight to
//! the exact pixel size of the box it fills: covering the box around a focal
//! point at a zoom, or contained in it.

// -- Std Imports --
use std::path::Path;

// -- Windows Imports --
use windows::Win32::Foundation::{GENERIC_READ, WINCODEC_ERR_COMPONENTNOTFOUND};
use windows::Win32::Graphics::Imaging::{
    CLSID_WICImagingFactory, GUID_ContainerFormatIco, GUID_ContainerFormatPng,
    GUID_WICPixelFormat32bppBGRA, GUID_WICPixelFormat32bppPBGRA, IWICBitmapDecoder,
    IWICBitmapFrameDecode, IWICBitmapSource, IWICImagingFactory, WICBitmapDitherTypeNone,
    WICBitmapEncoderNoCache, WICBitmapInterpolationModeFant, WICBitmapPaletteTypeCustom,
    WICDecodeMetadataCacheOnDemand, WICRect,
};
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, CoCreateInstance, STREAM_SEEK_END, STREAM_SEEK_SET,
};
use windows::Win32::UI::Shell::SHCreateMemStream;
use windows::core::{HSTRING, Interface};

// -- Crate Imports --
use super::image_pixels::ImagePixels;
use super::picture_rules::{
    MAXIMUM_IMPORT_BYTES, MAXIMUM_SIDE, PictureFit, PictureRefusal, check_import_caps,
    contain_size, cover_crop, import_size,
};

/// The largest stored picture Hexway decodes for display.
const MAXIMUM_STORED_BYTES: u64 = 8 * 1024 * 1024;

// ##########
// # Import #
// ##########

/// The picture at `path` as a PNG no larger than `longest_side` on either
/// side, or why it was refused. Both caps are checked before any pixel is
/// decoded.
pub fn import_picture(path: &Path, longest_side: u32) -> Result<Vec<u8>, PictureRefusal> {
    let file_bytes = std::fs::metadata(path)
        .map_err(|_| PictureRefusal::Unreadable)?
        .len();
    if file_bytes == 0 {
        return Err(PictureRefusal::Empty);
    }
    if file_bytes > MAXIMUM_IMPORT_BYTES {
        return Err(PictureRefusal::TooLarge);
    }
    let factory = imaging_factory()?;
    let decoder = open_decoder(&factory, path)?;
    let (frame, width, height) = chosen_frame(&decoder)?;
    check_import_caps(file_bytes, width, height)?;
    let (stored_width, stored_height) = import_size(width, height, longest_side);
    // SAFETY: WIC objects of one factory, used on this thread only; the
    // scaler and converter read the frame lazily as the encoder pulls rows.
    unsafe {
        let scaler = factory.CreateBitmapScaler().map_err(unreadable)?;
        scaler
            .Initialize(
                &frame,
                stored_width,
                stored_height,
                WICBitmapInterpolationModeFant,
            )
            .map_err(unreadable)?;
        let converter = factory.CreateFormatConverter().map_err(unreadable)?;
        converter
            .Initialize(
                &scaler,
                &GUID_WICPixelFormat32bppBGRA,
                WICBitmapDitherTypeNone,
                None,
                0.0,
                WICBitmapPaletteTypeCustom,
            )
            .map_err(unreadable)?;
        encode_png(
            &factory,
            &converter.cast().map_err(unreadable)?,
            stored_width,
            stored_height,
        )
    }
}

/// Encode `source` as a PNG in memory.
///
/// # Safety
///
/// `source` and `factory` belong to this thread's apartment.
unsafe fn encode_png(
    factory: &IWICImagingFactory,
    source: &IWICBitmapSource,
    width: u32,
    height: u32,
) -> Result<Vec<u8>, PictureRefusal> {
    // SAFETY: a memory stream and an encoder writing into it, both released
    // on return; every out-pointer is a local that outlives its call.
    unsafe {
        let stream = SHCreateMemStream(None).ok_or(PictureRefusal::Unreadable)?;
        let encoder = factory
            .CreateEncoder(&GUID_ContainerFormatPng, std::ptr::null())
            .map_err(unreadable)?;
        encoder
            .Initialize(&stream, WICBitmapEncoderNoCache)
            .map_err(unreadable)?;
        let mut frame = None;
        let mut options = None;
        encoder
            .CreateNewFrame(&mut frame, &mut options)
            .map_err(unreadable)?;
        let frame = frame.ok_or(PictureRefusal::Unreadable)?;
        frame.Initialize(options.as_ref()).map_err(unreadable)?;
        frame.SetSize(width, height).map_err(unreadable)?;
        let mut format = GUID_WICPixelFormat32bppBGRA;
        frame.SetPixelFormat(&mut format).map_err(unreadable)?;
        frame
            .WriteSource(source, std::ptr::null())
            .map_err(unreadable)?;
        frame.Commit().map_err(unreadable)?;
        encoder.Commit().map_err(unreadable)?;
        let mut length = 0u64;
        stream
            .Seek(0, STREAM_SEEK_END, Some(&mut length))
            .map_err(unreadable)?;
        stream.Seek(0, STREAM_SEEK_SET, None).map_err(unreadable)?;
        let mut bytes = vec![0u8; usize::try_from(length).map_err(|_| PictureRefusal::TooLarge)?];
        let mut read = 0u32;
        stream
            .Read(
                bytes.as_mut_ptr().cast(),
                bytes.len() as u32,
                Some(&mut read),
            )
            .ok()
            .map_err(unreadable)?;
        bytes.truncate(read as usize);
        Ok(bytes)
    }
}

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
                clipper.Initialize(&frame, &rectangle).map_err(unreadable)?;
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

// ###########
// # Helpers #
// ###########

fn imaging_factory() -> Result<IWICImagingFactory, PictureRefusal> {
    // SAFETY: creates WIC's in-process factory in this thread's apartment.
    unsafe { CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER) }
        .map_err(unreadable)
}

fn open_decoder(
    factory: &IWICImagingFactory,
    path: &Path,
) -> Result<IWICBitmapDecoder, PictureRefusal> {
    let name = HSTRING::from(path.as_os_str());
    // SAFETY: opens the file for reading; the decoder owns the handle and
    // closes it when released.
    unsafe {
        factory.CreateDecoderFromFilename(&name, None, GENERIC_READ, WICDecodeMetadataCacheOnDemand)
    }
    .map_err(|error| {
        if error.code() == WINCODEC_ERR_COMPONENTNOTFOUND {
            PictureRefusal::NeedsCodec
        } else {
            PictureRefusal::Unreadable
        }
    })
}

/// The frame a picture is taken from, with its declared size: an icon's
/// largest, any other picture's first. Reading a size decodes no pixel.
fn chosen_frame(
    decoder: &IWICBitmapDecoder,
) -> Result<(IWICBitmapFrameDecode, u32, u32), PictureRefusal> {
    // SAFETY: reads frames and their declared sizes from this thread's
    // decoder; the out-pointers are locals.
    unsafe {
        let count = decoder.GetFrameCount().map_err(unreadable)?;
        let is_icon = decoder.GetContainerFormat().map_err(unreadable)? == GUID_ContainerFormatIco;
        let candidates = if is_icon { count.min(64) } else { count.min(1) };
        let mut best: Option<(IWICBitmapFrameDecode, u32, u32)> = None;
        for index in 0..candidates {
            let frame = decoder.GetFrame(index).map_err(unreadable)?;
            let (mut width, mut height) = (0u32, 0u32);
            frame.GetSize(&mut width, &mut height).map_err(unreadable)?;
            let larger = best.as_ref().is_none_or(|(_, best_width, best_height)| {
                u64::from(width) * u64::from(height)
                    > u64::from(*best_width) * u64::from(*best_height)
            });
            if larger {
                best = Some((frame, width, height));
            }
        }
        best.ok_or(PictureRefusal::Unreadable)
    }
}

fn unreadable(_: windows::core::Error) -> PictureRefusal {
    PictureRefusal::Unreadable
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::PictureRefusal;

    /// A 24-bit bottom-up BMP of `width` by `height`, every pixel `bgr`.
    fn bitmap_file(width: u32, height: u32, bgr: [u8; 3]) -> Vec<u8> {
        let row = (width * 3).div_ceil(4) * 4;
        let pixels = row * height;
        let mut bytes = Vec::new();
        bytes.extend_from_slice(b"BM");
        bytes.extend_from_slice(&(54 + pixels).to_le_bytes());
        bytes.extend_from_slice(&[0; 4]);
        bytes.extend_from_slice(&54u32.to_le_bytes());
        bytes.extend_from_slice(&40u32.to_le_bytes());
        bytes.extend_from_slice(&(width as i32).to_le_bytes());
        bytes.extend_from_slice(&(height as i32).to_le_bytes());
        bytes.extend_from_slice(&1u16.to_le_bytes());
        bytes.extend_from_slice(&24u16.to_le_bytes());
        bytes.extend_from_slice(&[0; 24]);
        for _ in 0..height {
            for _ in 0..width {
                bytes.extend_from_slice(&bgr);
            }
            bytes.extend(std::iter::repeat_n(0, (row - width * 3) as usize));
        }
        bytes
    }

    #[test]
    fn a_picked_picture_is_stored_as_a_png_and_shown_at_its_box_size() {
        let _apartment = crate::platform::ComApartment::enter_single_threaded();
        let folder = std::env::temp_dir().join(format!("hexway-codec-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let source = folder.join("wide.bmp");
        std::fs::write(&source, bitmap_file(600, 300, [40, 120, 200])).unwrap();
        let png = super::import_picture(&source, 512).expect("a plain bitmap imports");
        assert!(png.starts_with(b"\x89PNG\r\n\x1a\n"));
        let stored = folder.join("stored.png");
        std::fs::write(&stored, &png).unwrap();
        let cover = super::PictureFit::Cover {
            focus: (0.5, 0.5),
            zoom: 1.0,
        };
        let shown = super::decode_picture(&stored, (88, 88), cover).unwrap();
        assert_eq!((shown.width(), shown.height()), (88, 88));
        assert_eq!(&shown.bytes()[..4], &[40, 120, 200, 255]);
        let contained = super::decode_picture(&stored, (32, 32), super::PictureFit::Contain);
        let contained = contained.unwrap();
        assert_eq!((contained.width(), contained.height()), (32, 16));
        // Only Hexway's own PNGs are shown: anything else is refused.
        assert_eq!(
            super::decode_picture(&source, (32, 32), super::PictureFit::Contain),
            Err(PictureRefusal::Unreadable)
        );
        let tall = folder.join("tall.bmp");
        std::fs::write(&tall, bitmap_file(9000, 1, [0, 0, 0])).unwrap();
        assert_eq!(
            super::import_picture(&tall, 512),
            Err(PictureRefusal::TooManyPixels)
        );
        let text = folder.join("not-a-picture.png");
        std::fs::write(&text, b"just some text").unwrap();
        assert!(super::import_picture(&text, 512).is_err());
        let _ = std::fs::remove_dir_all(&folder);
    }
}
