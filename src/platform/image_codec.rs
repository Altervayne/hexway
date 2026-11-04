//! Pictures through WIC, on the imagery worker. Importing a picture the
//! person picked checks its file size (an empty one is refused as such) and
//! then its pixel size before a single pixel is decoded (a small file can
//! declare a huge image), by the rules in `picture_rules`, takes one frame
//! (an icon's largest, an animation's first), shrinks it to fit a longest
//! side without ever enlarging it, and encodes it as PNG in memory for the
//! write-once store. Showing one is `image_decode`'s, through the same
//! decoder and frame choice.

// -- Std Imports --
use std::path::Path;

// -- Windows Imports --
use windows::Win32::Foundation::{GENERIC_READ, WINCODEC_ERR_COMPONENTNOTFOUND};
use windows::Win32::Graphics::Imaging::{
    CLSID_WICImagingFactory, GUID_ContainerFormatIco, GUID_ContainerFormatPng,
    GUID_WICPixelFormat32bppBGRA, IWICBitmapDecoder, IWICBitmapFrameDecode, IWICBitmapSource,
    IWICImagingFactory, WICBitmapDitherTypeNone, WICBitmapEncoderNoCache,
    WICBitmapInterpolationModeFant, WICBitmapPaletteTypeCustom, WICDecodeMetadataCacheOnDemand,
};
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, CoCreateInstance, STREAM_SEEK_END, STREAM_SEEK_SET,
};
use windows::Win32::UI::Shell::SHCreateMemStream;
use windows::core::{HSTRING, Interface};

// -- Crate Imports --
use super::picture_rules::{MAXIMUM_IMPORT_BYTES, PictureRefusal, check_import_caps, import_size};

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
pub(in crate::platform) unsafe fn encode_png(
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

// ###########
// # Helpers #
// ###########

pub(super) fn imaging_factory() -> Result<IWICImagingFactory, PictureRefusal> {
    // SAFETY: creates WIC's in-process factory in this thread's apartment.
    unsafe { CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER) }
        .map_err(unreadable)
}

pub(super) fn open_decoder(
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
pub(super) fn chosen_frame(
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

pub(super) fn unreadable(_: windows::core::Error) -> PictureRefusal {
    PictureRefusal::Unreadable
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use crate::platform::{PictureFit, PictureRefusal, decode_art, decode_picture};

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
        let cover = PictureFit::Cover {
            focus: (0.5, 0.5),
            zoom: 1.0,
        };
        let shown = decode_picture(&stored, (88, 88), cover).unwrap();
        assert_eq!((shown.width(), shown.height()), (88, 88));
        assert_eq!(&shown.bytes()[..4], &[40, 120, 200, 255]);
        let contained = decode_picture(&stored, (32, 32), PictureFit::Contain);
        let contained = contained.unwrap();
        assert_eq!((contained.width(), contained.height()), (32, 16));
        // Only Hexway's own PNGs are shown: anything else is refused.
        assert_eq!(
            decode_picture(&source, (32, 32), PictureFit::Contain),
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

    #[test]
    fn a_players_art_is_decoded_from_memory_and_cropped_to_its_box() {
        let _apartment = crate::platform::ComApartment::enter_single_threaded();
        let art = bitmap_file(60, 30, [10, 20, 30]);
        let shown = decode_art(&art, (16, 16)).expect("a plain bitmap decodes");
        assert_eq!((shown.width(), shown.height()), (16, 16));
        assert_eq!(&shown.bytes()[..4], &[10, 20, 30, 255]);
        assert_eq!(decode_art(&[], (16, 16)), Err(PictureRefusal::TooLarge));
        assert_eq!(decode_art(b"just some text", (16, 16)), Err(PictureRefusal::Unreadable));
        let huge = vec![0u8; 8 * 1024 * 1024 + 1];
        assert_eq!(decode_art(&huge, (16, 16)), Err(PictureRefusal::TooLarge));
        // An icon Windows could decode is still not art: only a PNG, a JPEG,
        // a BMP or a GIF is read.
        let folder = std::env::temp_dir().join(format!("hexway-art-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let source = folder.join("art.bmp");
        std::fs::write(&source, bitmap_file(32, 32, [10, 20, 30])).unwrap();
        let png = super::import_picture(&source, 512).expect("a plain bitmap imports");
        let _ = std::fs::remove_dir_all(&folder);
        assert!(decode_art(&png, (16, 16)).is_ok());
        let mut icon = vec![0, 0, 1, 0, 1, 0, 32, 32, 0, 0, 1, 0, 32, 0];
        icon.extend_from_slice(&(png.len() as u32).to_le_bytes());
        icon.extend_from_slice(&22u32.to_le_bytes());
        icon.extend_from_slice(&png);
        assert_eq!(decode_art(&icon, (16, 16)), Err(PictureRefusal::Unreadable));
    }
}
