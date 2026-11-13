//! A recording's first frame, read back from its finished file for the
//! history's thumbnail: a Media Foundation source reader with its video
//! processing on decodes the first video stream to RGB32, whose fourth byte
//! carries nothing and is set opaque. A frame of no size, or past 16384
//! pixels a side, is refused before anything is allocated. Rows are taken
//! as the buffer lays them out: a 2D buffer's own pitch, read only once
//! every row is found inside the buffer's own span, else the type's default
//! stride, else packed rows, a negative pitch being bottom-up; a decoder
//! that pads the frame
//! names the part shown (its minimum display aperture), and only that part
//! is kept. The frame is scaled down to the box it is asked for, never up,
//! and its own size and the file's length come back with it. Everything
//! runs on the calling thread, in its COM apartment, under its own start of
//! Media Foundation; a file Media Foundation cannot open (no media pack on
//! Windows N, a partial file) is an error the caller shows as a
//! placeholder.

// -- Std Imports --
use std::path::Path;

// -- Windows Imports --
use windows::Win32::Media::MediaFoundation::{
    IMF2DBuffer2, IMFMediaType, IMFSample, MF2DBuffer_LockFlags_Read, IMFSourceReader, MF_MT_DEFAULT_STRIDE, MF_MT_FRAME_SIZE, MF_MT_MAJOR_TYPE,
    MF_MT_MINIMUM_DISPLAY_APERTURE, MF_MT_SUBTYPE, MF_PD_DURATION, MF_SOURCE_READER_ALL_STREAMS,
    MF_SOURCE_READER_ENABLE_VIDEO_PROCESSING, MF_SOURCE_READER_FIRST_VIDEO_STREAM, MF_SOURCE_READER_MEDIASOURCE,
    MF_SOURCE_READERF_ENDOFSTREAM, MF_SOURCE_READERF_ERROR, MFCreateAttributes, MFCreateMediaType,
    MFCreateSourceReaderFromURL, MFMediaType_Video, MFVideoFormat_RGB32,
};
use windows::Win32::System::Com::StructuredStorage::PropVariantClear;
use windows::Win32::System::Variant::VT_UI8;
use windows::core::{Interface, PCWSTR};

// -- Crate Imports --
use super::media_foundation::MediaFoundation;
use super::{RecordingFailure, RecordingStep, failed_at, refused_at};
use crate::platform::capture::scale_image;
use crate::platform::file_move::wide;
use crate::platform::image_pixels::ImagePixels;

/// The most reads the first frame may take: a read can answer with no
/// sample (a gap, a format change) before the first one comes.
const MOST_READS: usize = 64;
/// The longest side a frame may have: the largest texture Direct3D 11
/// makes, and so the largest frame a recording of ours holds.
const MOST_SIDE: u32 = 16_384;
const STEP: RecordingStep = RecordingStep::FirstFrame;

/// A recording's first frame and what its file says of itself.
#[derive(Debug, PartialEq, Eq)]
pub struct FirstFrame {
    /// The frame, opaque, scaled down to fit the box it was asked for.
    pub pixels: ImagePixels,
    /// The frame's own size.
    pub width: u32,
    pub height: u32,
    /// The file's length, when it names one.
    pub duration_ms: Option<u64>,
}

/// How a decoded frame is laid out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct FrameLayout {
    /// The decoded size, padding included.
    size: (u32, u32),
    /// The type's default stride, when it names one.
    stride: Option<i32>,
    shown: ShownArea,
}

/// The part of a decoded frame that is shown: left, top, width, height.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct ShownArea {
    left: u32,
    top: u32,
    width: u32,
    height: u32,
}

/// The first frame of the recording at `path`, scaled down to fit
/// `box_size`.
pub fn first_frame(path: &Path, box_size: (u32, u32)) -> Result<FirstFrame, RecordingFailure> {
    // Started first, so shut down after every object read_frame made.
    let _media = MediaFoundation::start()?;
    let (frame, duration_ms) = read_frame(path)?;
    let (width, height) = (frame.width(), frame.height());
    let (fitted_width, fitted_height) = fitted((width, height), box_size);
    let pixels = if (fitted_width, fitted_height) == (width, height) {
        frame
    } else {
        scale_image(&frame, fitted_width, fitted_height).map_err(|_| refused_at(STEP))?
    };
    Ok(FirstFrame { pixels, width, height, duration_ms })
}

/// The first frame of the file at `path` at its shown size, and the file's
/// length.
fn read_frame(path: &Path) -> Result<(ImagePixels, Option<u64>), RecordingFailure> {
    let path = wide(path);
    let video = MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32;
    // SAFETY: Media Foundation runs on this thread (`first_frame`); the
    // attributes, the reader and the wanted type are made and used here, and
    // the path is a NUL-terminated wide string that outlives the call.
    let reader = unsafe {
        let mut attributes = None;
        MFCreateAttributes(&mut attributes, 1).map_err(failed_at(STEP))?;
        let attributes = attributes.ok_or(refused_at(STEP))?;
        attributes.SetUINT32(&MF_SOURCE_READER_ENABLE_VIDEO_PROCESSING, 1).map_err(failed_at(STEP))?;
        let reader = MFCreateSourceReaderFromURL(PCWSTR(path.as_ptr()), &attributes).map_err(failed_at(STEP))?;
        reader.SetStreamSelection(MF_SOURCE_READER_ALL_STREAMS.0 as u32, false).map_err(failed_at(STEP))?;
        reader.SetStreamSelection(video, true).map_err(failed_at(STEP))?;
        let wanted = MFCreateMediaType().map_err(failed_at(STEP))?;
        wanted.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video).map_err(failed_at(STEP))?;
        wanted.SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_RGB32).map_err(failed_at(STEP))?;
        reader.SetCurrentMediaType(video, None, &wanted).map_err(failed_at(STEP))?;
        reader
    };
    let duration_ms = duration_ms(&reader);
    let sample = first_sample(&reader, video)?;
    // SAFETY: the reader's type now, after the first sample, so a format
    // change on the way to it is seen.
    let media_type = unsafe { reader.GetCurrentMediaType(video) }.map_err(failed_at(STEP))?;
    let layout = frame_layout(&media_type)?;
    let rows = frame_rows(&sample, layout)?;
    let pixels = ImagePixels::new(layout.shown.width, layout.shown.height, rows).ok_or(refused_at(STEP))?;
    Ok((pixels, duration_ms))
}

/// The first video sample the reader gives.
fn first_sample(reader: &IMFSourceReader, video: u32) -> Result<IMFSample, RecordingFailure> {
    let ended = (MF_SOURCE_READERF_ENDOFSTREAM.0 | MF_SOURCE_READERF_ERROR.0) as u32;
    for _ in 0..MOST_READS {
        let mut flags = 0u32;
        let mut sample: Option<IMFSample> = None;
        // SAFETY: a synchronous read into two locals that outlive the call.
        unsafe { reader.ReadSample(video, 0, None, Some(&raw mut flags), None, Some(&raw mut sample)) }
            .map_err(failed_at(STEP))?;
        if let Some(sample) = sample {
            return Ok(sample);
        }
        if flags & ended != 0 {
            break;
        }
    }
    Err(refused_at(STEP))
}

/// The file's length from its media source, in milliseconds.
fn duration_ms(reader: &IMFSourceReader) -> Option<u64> {
    // SAFETY: the value is read while the variant holds it, and the variant
    // is cleared after.
    unsafe {
        let mut value = reader.GetPresentationAttribute(MF_SOURCE_READER_MEDIASOURCE.0 as u32, &MF_PD_DURATION).ok()?;
        let fields = &value.Anonymous.Anonymous;
        let hundreds_of_nanoseconds = (fields.vt == VT_UI8).then(|| fields.Anonymous.uhVal);
        let _ = PropVariantClear(&mut value);
        hundreds_of_nanoseconds.map(|length| length / 10_000)
    }
}

/// How the frames of `media_type` are laid out.
fn frame_layout(media_type: &IMFMediaType) -> Result<FrameLayout, RecordingFailure> {
    // SAFETY: values read from a type this thread holds; the aperture is
    // copied into a local buffer of its exact size.
    unsafe {
        let packed = media_type.GetUINT64(&MF_MT_FRAME_SIZE).map_err(failed_at(STEP))?;
        let size = ((packed >> 32) as u32, packed as u32);
        if !(1..=MOST_SIDE).contains(&size.0) || !(1..=MOST_SIDE).contains(&size.1) {
            return Err(refused_at(STEP));
        }
        let stride = media_type.GetUINT32(&MF_MT_DEFAULT_STRIDE).ok().map(|stride| stride as i32);
        let mut aperture = [0u8; 16];
        let named = media_type.GetBlob(&MF_MT_MINIMUM_DISPLAY_APERTURE, &mut aperture, None).is_ok();
        Ok(FrameLayout { size, stride, shown: shown_area(size, named.then_some(&aperture)) })
    }
}

/// The rows of `sample`'s frame laid out as `layout` says, the part shown
/// alone, top row first and opaque.
fn frame_rows(sample: &IMFSample, layout: FrameLayout) -> Result<Vec<u8>, RecordingFailure> {
    let FrameLayout { size, stride, shown: area } = layout;
    // At most `MOST_SIDE` a side (`frame_layout`), so this fits.
    let packed_row = (size.0 * 4) as i32;
    // SAFETY: the buffer is locked while its bytes are read and unlocked
    // after. A 2D buffer is locked with `Lock2DSize`, which names the
    // buffer's own start and length, and the rows are read only once
    // `rows_in_buffer` found every one of them inside that span; a
    // contiguous buffer is read within the start and length its lock
    // gives. `opaque_rows` reads no byte past the slice it is handed.
    unsafe {
        let buffer = sample.ConvertToContiguousBuffer().map_err(failed_at(STEP))?;
        if let Ok(two_dimensional) = buffer.cast::<IMF2DBuffer2>() {
            let (mut first_row, mut pitch) = (std::ptr::null_mut::<u8>(), 0i32);
            let (mut start, mut length) = (std::ptr::null_mut::<u8>(), 0u32);
            two_dimensional
                .Lock2DSize(MF2DBuffer_LockFlags_Read, &raw mut first_row, &raw mut pitch, &raw mut start, &raw mut length)
                .map_err(failed_at(STEP))?;
            let placed = rows_in_buffer((start as usize, length as usize), first_row as usize, pitch, size.1, packed_row as usize);
            let read = placed.and_then(|(offset, span)| {
                opaque_rows(std::slice::from_raw_parts(start.add(offset), span), pitch, size.1, area)
            });
            let _ = two_dimensional.Unlock2D();
            return read.ok_or(refused_at(STEP));
        }
        let (mut start, mut length) = (std::ptr::null_mut::<u8>(), 0u32);
        buffer.Lock(&raw mut start, None, Some(&raw mut length)).map_err(failed_at(STEP))?;
        let read = opaque_rows(std::slice::from_raw_parts(start, length as usize), stride.unwrap_or(packed_row), size.1, area);
        let _ = buffer.Unlock();
        read.ok_or(refused_at(STEP))
    }
}

/// Where the rows of a frame `rows` tall lie in a buffer at `start` of
/// `length` bytes (`buffer`), its top row at `first_row` and its rows
/// `pitch` bytes apart (negative: bottom-up), each `row_bytes` long: the
/// offset of their lowest byte from `start`, and their span. `None` when
/// any byte of them falls outside the buffer.
fn rows_in_buffer((start, length): (usize, usize), first_row: usize, pitch: i32, rows: u32, row_bytes: usize) -> Option<(usize, usize)> {
    let step = pitch.unsigned_abs() as usize;
    let below = step.checked_mul(rows.checked_sub(1)? as usize)?;
    let lowest = if pitch < 0 { first_row.checked_sub(below)? } else { first_row };
    let span = below.checked_add(row_bytes)?;
    let offset = lowest.checked_sub(start)?;
    (offset.checked_add(span)? <= length).then_some((offset, span))
}

/// The rows of `area` from a frame `frame_height` rows tall held in `block`,
/// whose first byte is its lowest address and whose rows are `pitch` bytes
/// apart, top row first when the pitch is positive, last when it is
/// negative: top row first, every pixel's alpha 255. `None` when the block
/// does not hold them.
fn opaque_rows(block: &[u8], pitch: i32, frame_height: u32, area: ShownArea) -> Option<Vec<u8>> {
    let step = pitch.unsigned_abs() as usize;
    let (left, row_bytes) = (area.left as usize * 4, area.width as usize * 4);
    if step < left + row_bytes || area.top + area.height > frame_height || frame_height == 0 {
        return None;
    }
    let mut rows = Vec::with_capacity(row_bytes * area.height as usize);
    for row in area.top..area.top + area.height {
        let line = if pitch < 0 { frame_height - 1 - row } else { row } as usize;
        let start = line * step + left;
        rows.extend_from_slice(block.get(start..start + row_bytes)?);
    }
    for pixel in rows.chunks_exact_mut(4) {
        pixel[3] = 255;
    }
    Some(rows)
}

/// The part of a frame of `size` shown, from its minimum display aperture
/// (an `MFVideoArea`: two offsets, each a 16-bit fraction then a 16-bit
/// whole, then the area's 32-bit width and height) when it names one inside
/// the frame; else the whole frame.
fn shown_area((width, height): (u32, u32), aperture: Option<&[u8; 16]>) -> ShownArea {
    let whole = ShownArea { left: 0, top: 0, width, height };
    let Some(aperture) = aperture else {
        return whole;
    };
    let short = |at: usize| i16::from_le_bytes([aperture[at], aperture[at + 1]]);
    let long = |at: usize| i32::from_le_bytes([aperture[at], aperture[at + 1], aperture[at + 2], aperture[at + 3]]);
    let (left, top, shown_width, shown_height) = (short(2), short(6), long(8), long(12));
    let fits = |offset: i16, side: i32, frame: u32| {
        offset >= 0 && side > 0 && i64::from(offset) + i64::from(side) <= i64::from(frame)
    };
    if !fits(left, shown_width, width) || !fits(top, shown_height, height) {
        return whole;
    }
    ShownArea { left: left as u32, top: top as u32, width: shown_width as u32, height: shown_height as u32 }
}

/// The size a frame of `size` takes in `box_size`, its shape kept, never
/// enlarged.
fn fitted((width, height): (u32, u32), (box_width, box_height): (u32, u32)) -> (u32, u32) {
    let scale = (f64::from(box_width) / f64::from(width.max(1))).min(f64::from(box_height) / f64::from(height.max(1))).min(1.0);
    let fit = |side: u32| ((f64::from(side) * scale).round() as u32).max(1);
    (fit(width), fit(height))
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{ShownArea, fitted, first_frame, opaque_rows, rows_in_buffer, shown_area};

    #[test]
    fn rows_are_read_only_when_every_one_lies_inside_the_buffer() {
        // A 4-row frame of 8-byte rows, 12 bytes apart, in a 44-byte buffer at 1000.
        let buffer = (1000, 44);
        assert_eq!(rows_in_buffer(buffer, 1000, 12, 4, 8), Some((0, 44)), "top-down, exactly filling it");
        assert_eq!(rows_in_buffer(buffer, 1036, -12, 4, 8), Some((0, 44)), "bottom-up: the top row is the highest");
        assert_eq!(rows_in_buffer(buffer, 1004, 12, 4, 8), None, "the last row runs past the end");
        assert_eq!(rows_in_buffer(buffer, 1030, -12, 4, 8), None, "the bottom row starts before the buffer");
        assert_eq!(rows_in_buffer(buffer, 1000, 12, 0, 8), None, "no rows");
        assert_eq!(rows_in_buffer((0, usize::MAX), usize::MAX - 4, 12, 2, 8), None, "an end past the address space");
    }
    use crate::platform::ComApartment;
    use std::path::PathBuf;

    const WHOLE: ShownArea = ShownArea { left: 0, top: 0, width: 2, height: 2 };

    /// A 2 x 2 frame, each pixel's blue byte naming it (row * 10 + column),
    /// its fourth byte 0, rows `pitch` bytes apart in memory order.
    fn block(pitch: usize, memory_rows: [[u8; 2]; 2]) -> Vec<u8> {
        let mut bytes = Vec::new();
        for row in memory_rows {
            for pixel in row {
                bytes.extend([pixel, 0, 0, 0]);
            }
            bytes.resize(bytes.len() + pitch - 8, 0xEE);
        }
        bytes
    }

    #[test]
    fn rows_are_read_top_first_by_their_pitch_and_made_opaque() {
        let top_down = block(12, [[0, 1], [10, 11]]);
        assert_eq!(opaque_rows(&top_down, 12, 2, WHOLE), Some(vec![0, 0, 0, 255, 1, 0, 0, 255, 10, 0, 0, 255, 11, 0, 0, 255]));
        let bottom_up = block(8, [[10, 11], [0, 1]]);
        assert_eq!(opaque_rows(&bottom_up, -8, 2, WHOLE), opaque_rows(&top_down, 12, 2, WHOLE), "a negative pitch is bottom-up");
        let corner = ShownArea { left: 1, top: 1, width: 1, height: 1 };
        assert_eq!(opaque_rows(&top_down, 12, 2, corner), Some(vec![11, 0, 0, 255]), "only the part shown");
        assert_eq!(opaque_rows(&bottom_up, -8, 2, corner), Some(vec![11, 0, 0, 255]));
        assert_eq!(opaque_rows(&top_down[..18], 12, 2, WHOLE), None, "a short block holds no frame");
        assert_eq!(opaque_rows(&top_down, 4, 2, WHOLE), None, "a pitch shorter than a row");
    }

    #[test]
    fn the_aperture_crops_a_padded_frame_and_one_outside_it_is_ignored() {
        let aperture = |left: i16, top: i16, width: i32, height: i32| {
            let mut bytes = [0u8; 16];
            bytes[2..4].copy_from_slice(&left.to_le_bytes());
            bytes[6..8].copy_from_slice(&top.to_le_bytes());
            bytes[8..12].copy_from_slice(&width.to_le_bytes());
            bytes[12..16].copy_from_slice(&height.to_le_bytes());
            bytes
        };
        let padded = (1920, 1088);
        assert_eq!(shown_area(padded, Some(&aperture(0, 0, 1920, 1080))), ShownArea { left: 0, top: 0, width: 1920, height: 1080 });
        assert_eq!(shown_area(padded, None), ShownArea { left: 0, top: 0, width: 1920, height: 1088 });
        assert_eq!(shown_area(padded, Some(&aperture(0, 0, 1920, 1100))).height, 1088, "past the frame: the whole frame");
        assert_eq!(shown_area(padded, Some(&aperture(-2, 0, 100, 100))).width, 1920);
    }

    #[test]
    fn a_frame_is_scaled_down_into_its_box_and_never_up() {
        assert_eq!(fitted((1920, 1080), (768, 480)), (768, 432));
        assert_eq!(fitted((640, 360), (768, 480)), (640, 360));
        assert_eq!(fitted((0, 0), (768, 480)), (1, 1));
    }

    /// By hand, on a recording of your own:
    /// `set HEXWAY_FIRST_FRAME=C:\path\to\Screen Recording.mp4` then
    /// `cargo test first_frame_of_a_real_recording -- --ignored --nocapture`.
    #[test]
    #[ignore = "reads a real recording named by HEXWAY_FIRST_FRAME"]
    fn first_frame_of_a_real_recording() {
        let _apartment = ComApartment::enter_multithreaded();
        let path = PathBuf::from(std::env::var_os("HEXWAY_FIRST_FRAME").expect("HEXWAY_FIRST_FRAME names a recording"));
        let frame = first_frame(&path, (768, 480)).expect("its first frame");
        println!("{} x {}, {:?} ms, thumbnail {} x {}", frame.width, frame.height, frame.duration_ms, frame.pixels.width(), frame.pixels.height());
        assert!(frame.pixels.width() <= 768 && frame.pixels.height() <= 480);
        assert!(frame.pixels.bytes().chunks_exact(4).all(|pixel| pixel[3] == 255), "opaque");
    }
}
