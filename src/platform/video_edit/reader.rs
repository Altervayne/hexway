//! Reading a clip's video stream with Media Foundation's source reader: its
//! compressed samples as stored, or decoded frames. A reader given the
//! device manager decodes on the GPU and gives textures; without it, it
//! decodes on the CPU. A frame asked at another size than the clip's goes
//! through the reader's advanced video processing, which scales it. The
//! reader's other streams are deselected, so it reads the video alone.

// -- Std Imports --
use std::path::Path;

// -- Windows Imports --
use windows::Win32::Media::MediaFoundation::{
    IMFDXGIDeviceManager, IMFSample, IMFSourceReader, MF_MT_FRAME_SIZE, MF_MT_MAJOR_TYPE, MF_MT_SUBTYPE, MF_PD_DURATION,
    MF_READWRITE_ENABLE_HARDWARE_TRANSFORMS, MF_SOURCE_READER_ALL_STREAMS, MF_SOURCE_READER_D3D_MANAGER,
    MF_SOURCE_READER_ENABLE_ADVANCED_VIDEO_PROCESSING, MF_SOURCE_READER_ENABLE_VIDEO_PROCESSING,
    MF_SOURCE_READER_FIRST_VIDEO_STREAM, MF_SOURCE_READER_MEDIASOURCE, MF_SOURCE_READERF_ENDOFSTREAM,
    MF_SOURCE_READERF_ERROR, MFCreateAttributes, MFCreateMediaType, MFCreateSourceReaderFromURL, MFMediaType_Video,
    MFSampleExtension_CleanPoint, MFVideoFormat_ARGB32, MFVideoFormat_RGB32,
};
use windows::Win32::System::Com::StructuredStorage::{PROPVARIANT, PropVariantClear};
use windows::Win32::System::Variant::{VT_I8, VT_UI8};
use windows::core::{GUID, PCWSTR};

// -- Crate Imports --
use crate::platform::file_move::wide;

/// The video stream, as the reader names it.
pub(in crate::platform) const VIDEO: u32 = MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32;

/// What a reader gives.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::platform) enum Output {
    /// The samples as the file stores them.
    Compressed,
    /// Decoded BGRA frames, at the clip's size or at another.
    Frames(Option<(u32, u32)>),
}

/// A sample read, with its time and length in 100-nanosecond units.
pub(in crate::platform) struct Frame {
    pub(in crate::platform) sample: IMFSample,
    pub(in crate::platform) time: i64,
    pub(in crate::platform) duration: i64,
}

/// A reader on the clip at `path` giving `output` from its video stream
/// alone, on the GPU when `manager` is given. Frames come as ARGB32 when
/// the reader gives it, else RGB32; the subtype chosen comes back.
pub(in crate::platform) fn open(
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
pub(in crate::platform) fn next(reader: &IMFSourceReader) -> windows::core::Result<Option<Frame>> {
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
pub(in crate::platform) fn seek(reader: &IMFSourceReader, time: i64) -> windows::core::Result<()> {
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
pub(in crate::platform) fn frame_size(reader: &IMFSourceReader) -> windows::core::Result<(u32, u32)> {
    // SAFETY: a value read from the reader's current type.
    let packed = unsafe { reader.GetCurrentMediaType(VIDEO)?.GetUINT64(&MF_MT_FRAME_SIZE) }?;
    Ok(((packed >> 32) as u32, packed as u32))
}

/// The file's length from its media source, in milliseconds.
pub(in crate::platform) fn duration_ms(reader: &IMFSourceReader) -> Option<u64> {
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
pub(in crate::platform) fn is_keyframe(sample: &IMFSample) -> bool {
    // SAFETY: a value read from a live sample.
    unsafe { sample.GetUINT32(&MFSampleExtension_CleanPoint) }.is_ok_and(|clean| clean != 0)
}
