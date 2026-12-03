//! Reading a clip's video stream for the trials, with Media Foundation's
//! source reader: its compressed samples as stored, or decoded frames. A
//! reader given the device manager decodes on the GPU and gives textures;
//! without it, it decodes on the CPU. A frame asked at another size than
//! the clip's goes through the reader's advanced video processing.

// -- Std Imports --
use std::path::Path;

// -- Windows Imports --
use windows::Win32::Media::MediaFoundation::{
    IMF2DBuffer2, IMFDXGIDeviceManager, IMFMediaType, IMFSample, IMFSourceReader, MF_MT_AVG_BITRATE, MF_MT_FRAME_RATE,
    MF_MT_FRAME_SIZE, MF_MT_GEOMETRIC_APERTURE, MF_MT_MAJOR_TYPE, MF_MT_MINIMUM_DISPLAY_APERTURE, MF_MT_SUBTYPE,
    MF_PD_DURATION, MF_READWRITE_ENABLE_HARDWARE_TRANSFORMS,
    MF_SOURCE_READER_ALL_STREAMS, MF_SOURCE_READER_D3D_MANAGER, MF_SOURCE_READER_ENABLE_ADVANCED_VIDEO_PROCESSING,
    MF_SOURCE_READER_ENABLE_VIDEO_PROCESSING, MF_SOURCE_READER_FIRST_VIDEO_STREAM, MF_SOURCE_READER_MEDIASOURCE,
    MF_SOURCE_READERF_ENDOFSTREAM, MF_SOURCE_READERF_ERROR, MF2DBuffer_LockFlags_Read, MFCreateAttributes,
    MFCreateMediaType, MFCreateSourceReaderFromURL, MFMediaType_Video, MFSampleExtension_CleanPoint,
    MFVideoFormat_ARGB32, MFVideoFormat_RGB32,
};
use windows::Win32::System::Com::StructuredStorage::{PROPVARIANT, PropVariantClear};
use windows::Win32::System::Variant::{VT_I8, VT_UI8};
use windows::core::{GUID, Interface, PCWSTR};

// -- Crate Imports --
use super::Area;
use crate::platform::file_move::wide;

/// The video stream, as the reader names it.
pub(super) const VIDEO: u32 = MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32;

/// What a reader gives.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Output {
    /// The samples as the file stores them.
    Compressed,
    /// Decoded BGRA frames, at the clip's size or at another.
    Frames(Option<(u32, u32)>),
}

/// A sample read, with its time and length in 100-nanosecond units.
pub(super) struct Frame {
    pub(super) sample: IMFSample,
    pub(super) time: i64,
    pub(super) duration: i64,
}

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

/// A reader on the clip at `path` giving `output` from its video stream
/// alone, on the GPU when `manager` is given. Frames come as ARGB32 when
/// the reader gives it, else RGB32; the subtype chosen comes back.
pub(super) fn open(
    path: &Path,
    manager: Option<&IMFDXGIDeviceManager>,
    output: Output,
) -> windows::core::Result<(IMFSourceReader, Option<GUID>)> {
    let name = wide(path);
    // SAFETY: Media Foundation runs on this thread; the attributes, the
    // reader and the types are made and used here, and the path is a
    // NUL-terminated wide string that outlives the call.
    unsafe {
        let mut attributes = None;
        MFCreateAttributes(&mut attributes, 3)?;
        let attributes = attributes.ok_or_else(windows::core::Error::empty)?;
        if let Some(manager) = manager {
            attributes.SetUnknown(&MF_SOURCE_READER_D3D_MANAGER, manager)?;
            attributes.SetUINT32(&MF_READWRITE_ENABLE_HARDWARE_TRANSFORMS, 1)?;
        }
        if let Output::Frames(size) = output {
            let advanced = manager.is_some() || size.is_some();
            let processing =
                if advanced { MF_SOURCE_READER_ENABLE_ADVANCED_VIDEO_PROCESSING } else { MF_SOURCE_READER_ENABLE_VIDEO_PROCESSING };
            attributes.SetUINT32(&processing, 1)?;
        }
        let reader = MFCreateSourceReaderFromURL(PCWSTR(name.as_ptr()), &attributes)?;
        reader.SetStreamSelection(MF_SOURCE_READER_ALL_STREAMS.0 as u32, false)?;
        reader.SetStreamSelection(VIDEO, true)?;
        let Output::Frames(size) = output else {
            return Ok((reader, None));
        };
        let mut refused = None;
        for subtype in [MFVideoFormat_ARGB32, MFVideoFormat_RGB32] {
            let wanted = MFCreateMediaType()?;
            wanted.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)?;
            wanted.SetGUID(&MF_MT_SUBTYPE, &subtype)?;
            if let Some((width, height)) = size {
                wanted.SetUINT64(&MF_MT_FRAME_SIZE, (u64::from(width) << 32) | u64::from(height))?;
            }
            match reader.SetCurrentMediaType(VIDEO, None, &wanted) {
                Ok(()) => return Ok((reader, Some(subtype))),
                Err(error) => refused = Some(error),
            }
        }
        Err(refused.unwrap_or_else(windows::core::Error::empty))
    }
}

/// The next video sample, or none at the end of the stream.
pub(super) fn next(reader: &IMFSourceReader) -> windows::core::Result<Option<Frame>> {
    let ended = (MF_SOURCE_READERF_ENDOFSTREAM.0 | MF_SOURCE_READERF_ERROR.0) as u32;
    loop {
        let (mut flags, mut time) = (0u32, 0i64);
        let mut sample: Option<IMFSample> = None;
        // SAFETY: a synchronous read into locals that outlive the call.
        unsafe { reader.ReadSample(VIDEO, 0, None, Some(&raw mut flags), Some(&raw mut time), Some(&raw mut sample)) }?;
        if let Some(sample) = sample {
            // SAFETY: a value read from the sample just given.
            let duration = unsafe { sample.GetSampleDuration() }.unwrap_or(0);
            return Ok(Some(Frame { sample, time, duration }));
        }
        if flags & ended != 0 {
            return Ok(None);
        }
    }
}

/// Move the reader to `time`, in 100-nanosecond units.
pub(super) fn seek(reader: &IMFSourceReader, time: i64) -> windows::core::Result<()> {
    let mut position = PROPVARIANT::default();
    // SAFETY: the variant is written as a signed 64-bit value, read by the
    // call, and cleared after.
    unsafe {
        (*position.Anonymous.Anonymous).vt = VT_I8;
        (*position.Anonymous.Anonymous).Anonymous.hVal = time;
        let moved = reader.SetCurrentPosition(&GUID::zeroed(), &position);
        let _ = PropVariantClear(&mut position);
        moved
    }
}

/// The size of the frames the reader gives now.
pub(super) fn frame_size(reader: &IMFSourceReader) -> windows::core::Result<(u32, u32)> {
    // SAFETY: a value read from the reader's current type.
    let packed = unsafe { reader.GetCurrentMediaType(VIDEO)?.GetUINT64(&MF_MT_FRAME_SIZE) }?;
    Ok(((packed >> 32) as u32, packed as u32))
}

/// The part of the frames the reader gives now that holds the picture: the
/// current type's minimum display aperture, else its geometric aperture,
/// else the whole frame. A decoder's frames are padded to whole macroblocks
/// (1920 x 1088 for a 1914 x 1074 picture); the padding is not picture.
pub(super) fn picture_area(reader: &IMFSourceReader) -> windows::core::Result<Area> {
    let size = frame_size(reader)?;
    // SAFETY: values read from the reader's current type into a local
    // buffer of the aperture's exact size.
    let current = unsafe { reader.GetCurrentMediaType(VIDEO) }?;
    for key in [MF_MT_MINIMUM_DISPLAY_APERTURE, MF_MT_GEOMETRIC_APERTURE] {
        let mut aperture = [0u8; 16];
        // SAFETY: as above.
        let named = unsafe { current.GetBlob(&key, &mut aperture, None) }.is_ok();
        if let Some(area) = named.then(|| aperture_area(size, &aperture)).flatten() {
            return Ok(area);
        }
    }
    Ok(Area::whole(size))
}

/// The area an `MFVideoArea` names in a frame of `size`: two offsets, each
/// a 16-bit fraction then a 16-bit whole, then the 32-bit width and height,
/// little-endian. None when it does not lie inside the frame.
fn aperture_area((width, height): (u32, u32), aperture: &[u8; 16]) -> Option<Area> {
    let short = |at: usize| i16::from_le_bytes([aperture[at], aperture[at + 1]]);
    let long = |at: usize| i32::from_le_bytes([aperture[at], aperture[at + 1], aperture[at + 2], aperture[at + 3]]);
    let (left, top, shown_width, shown_height) = (short(2), short(6), long(8), long(12));
    let fits = |offset: i16, side: i32, frame: u32| offset >= 0 && side > 0 && i64::from(offset) + i64::from(side) <= i64::from(frame);
    let area = Area { left: left as u32, top: top as u32, width: shown_width as u32, height: shown_height as u32 };
    (fits(left, shown_width, width) && fits(top, shown_height, height)).then_some(area)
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

/// The file's length from its media source, in milliseconds.
fn duration_ms(reader: &IMFSourceReader) -> Option<u64> {
    // SAFETY: the value is read while the variant holds it, and the variant
    // is cleared after.
    unsafe {
        let mut value = reader.GetPresentationAttribute(MF_SOURCE_READER_MEDIASOURCE.0 as u32, &MF_PD_DURATION).ok()?;
        let fields = &value.Anonymous.Anonymous;
        let length = (fields.vt == VT_UI8).then(|| fields.Anonymous.uhVal);
        let _ = PropVariantClear(&mut value);
        length.map(|length| length / 10_000)
    }
}

/// Whether a compressed sample starts a group of pictures.
pub(super) fn is_keyframe(sample: &IMFSample) -> bool {
    // SAFETY: a value read from a live sample.
    unsafe { sample.GetUINT32(&MFSampleExtension_CleanPoint) }.is_ok_and(|clean| clean != 0)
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

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::super::Area;
    use super::aperture_area;

    /// An `MFVideoArea` at whole offsets `left` and `top`, `width` by
    /// `height`.
    fn aperture(left: i16, top: i16, width: i32, height: i32) -> [u8; 16] {
        let mut bytes = [0u8; 16];
        bytes[2..4].copy_from_slice(&left.to_le_bytes());
        bytes[6..8].copy_from_slice(&top.to_le_bytes());
        bytes[8..12].copy_from_slice(&width.to_le_bytes());
        bytes[12..16].copy_from_slice(&height.to_le_bytes());
        bytes
    }

    #[test]
    fn a_padded_frame_keeps_only_its_picture() {
        let area = aperture_area((1920, 1088), &aperture(0, 0, 1914, 1074));
        assert_eq!(area, Some(Area { left: 0, top: 0, width: 1914, height: 1074 }));
        let offset = aperture_area((1920, 1088), &aperture(2, 4, 1916, 1080));
        assert_eq!(offset, Some(Area { left: 2, top: 4, width: 1916, height: 1080 }));
    }

    #[test]
    fn an_aperture_outside_the_frame_names_nothing() {
        assert_eq!(aperture_area((1920, 1088), &aperture(8, 0, 1914, 1074)), None, "past the right edge");
        assert_eq!(aperture_area((1920, 1088), &aperture(-2, 0, 1914, 1074)), None, "a negative offset");
        assert_eq!(aperture_area((1920, 1088), &aperture(0, 0, 0, 1074)), None, "no width");
    }
}
