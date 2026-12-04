//! Reading a clip's video stream for the trials: the editor's own reader
//! (`video_edit::reader`), with what only the trials read of it beside it:
//! the stream's declared facts, a sample's bytes, and a decoded frame's
//! whole padded buffer as CPU pixels.

// -- Windows Imports --
use windows::Win32::Media::MediaFoundation::{
    IMF2DBuffer2, IMFMediaType, IMFSample, IMFSourceReader, MF_MT_AVG_BITRATE, MF_MT_FRAME_RATE, MF_MT_FRAME_SIZE,
    MF2DBuffer_LockFlags_Read,
};
use windows::core::{GUID, Interface};

// -- Crate Imports --
use super::Area;
use crate::platform::video_edit::frame_layout;
pub(super) use crate::platform::video_edit::reader::{Frame, Output, frame_size, is_keyframe, next, open, seek};
use crate::platform::video_edit::reader::{VIDEO, duration_ms};

/// What the file says of its video stream before anything is decoded.
#[derive(Clone, Copy, Debug)]
pub(super) struct StreamFacts {
    pub(super) size: (u32, u32),
    /// Frames per second, as numerator and denominator.
    pub(super) rate: (u32, u32),
    /// The average bit rate the stream declares, when it does.
    pub(super) declared_bits: Option<u32>,
    pub(super) duration_ms: Option<u64>,
}

/// The part of the frames the reader gives now that holds the picture, as
/// `frame_layout` reads it from the current type.
pub(super) fn picture_area(reader: &IMFSourceReader) -> windows::core::Result<Area> {
    // SAFETY: the reader's current type, read on this thread.
    let current = unsafe { reader.GetCurrentMediaType(VIDEO) }?;
    let picture = frame_layout(&current)?.picture;
    Ok(Area { left: picture.left, top: picture.top, width: picture.width, height: picture.height })
}

/// What the stream declares of itself, from its native type.
pub(super) fn stream_facts(reader: &IMFSourceReader) -> windows::core::Result<StreamFacts> {
    // SAFETY: values read from the stream's first native type.
    let native: IMFMediaType = unsafe { reader.GetNativeMediaType(VIDEO, 0) }?;
    let pair = |key: &GUID| {
        // SAFETY: as above.
        unsafe { native.GetUINT64(key) }.map(|packed| ((packed >> 32) as u32, packed as u32))
    };
    // SAFETY: as above.
    let declared_bits = unsafe { native.GetUINT32(&MF_MT_AVG_BITRATE) }.ok();
    Ok(StreamFacts { size: pair(&MF_MT_FRAME_SIZE)?, rate: pair(&MF_MT_FRAME_RATE)?, declared_bits, duration_ms: duration_ms(reader) })
}

/// The bytes a sample holds.
pub(super) fn sample_bytes(sample: &IMFSample) -> u64 {
    // SAFETY: a value read from a live sample.
    u64::from(unsafe { sample.GetTotalLength() }.unwrap_or(0))
}

/// The pixels of a decoded frame `width` by `height`, packed top row first,
/// copied to the CPU. A GPU frame is read back here.
pub(super) fn cpu_pixels(sample: &IMFSample, (width, height): (u32, u32)) -> windows::core::Result<Vec<u8>> {
    let row = width as usize * 4;
    let mut pixels = Vec::with_capacity(row * height as usize);
    // SAFETY: the buffer is locked while its bytes are read and unlocked
    // after; a 2D buffer's rows are read only once the lock's own start and
    // length are found to hold every one of them, a contiguous buffer's
    // only within the length its lock gives.
    unsafe {
        let buffer = sample.ConvertToContiguousBuffer()?;
        if let Ok(planes) = buffer.cast::<IMF2DBuffer2>() {
            let (mut first_row, mut pitch) = (std::ptr::null_mut::<u8>(), 0i32);
            let (mut start, mut length) = (std::ptr::null_mut::<u8>(), 0u32);
            planes.Lock2DSize(MF2DBuffer_LockFlags_Read, &raw mut first_row, &raw mut pitch, &raw mut start, &raw mut length)?;
            let step = pitch.unsigned_abs() as usize;
            let below = step * (height as usize).saturating_sub(1);
            let lowest = if pitch < 0 { (first_row as usize).checked_sub(below) } else { Some(first_row as usize) };
            let inside = lowest.is_some_and(|lowest| {
                lowest >= start as usize && lowest + below + row <= start as usize + length as usize && step >= row
            });
            if inside {
                for line in 0..height as isize {
                    let at = first_row.offset(line * pitch as isize);
                    pixels.extend_from_slice(std::slice::from_raw_parts(at, row));
                }
            }
            let _ = planes.Unlock2D();
            return if inside { Ok(pixels) } else { Err(windows::core::Error::empty()) };
        }
        let (mut start, mut length) = (std::ptr::null_mut::<u8>(), 0u32);
        buffer.Lock(&raw mut start, None, Some(&raw mut length))?;
        let enough = length as usize >= row * height as usize;
        if enough {
            pixels.extend_from_slice(std::slice::from_raw_parts(start, row * height as usize));
        }
        let _ = buffer.Unlock();
        if enough { Ok(pixels) } else { Err(windows::core::Error::empty()) }
    }
}
