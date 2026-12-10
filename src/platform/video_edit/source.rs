//! A recording's video, decoded for the editor. The source decodes on the
//! GPU, through a device of its own on the default adapter, with the
//! reader's advanced processing scaling each frame to the size asked; where
//! that device or its decoder is missing it decodes on the CPU, scaled the
//! same way. A frame comes back as CPU pixels of its picture, or, decoded
//! at the clip's own size on the GPU, as the texture the decoder wrote. A
//! seek goes to the stored keyframe at or before its point, never to the
//! point itself: the keyframes come from the file's index, else, for a
//! file cut short with none, from a read of every sample. The index lists
//! a keyframe per second; one it leaves out only costs a little more
//! decoding. An exact seek then decodes forward, unshown, to the frame
//! showing the point. Not `Send`: it lives and drops on the thread that
//! opened it.

// -- Std Imports --
use std::fs::File;
use std::marker::PhantomData;
use std::path::{Path, PathBuf};

// -- Windows Imports --
use windows::Win32::Graphics::Direct3D11::ID3D11Texture2D;
use windows::Win32::Media::MediaFoundation::{
    IMFDXGIBuffer, IMFDXGIDeviceManager, IMFSample, IMFSourceReader, MF_MT_AVG_BITRATE, MF_MT_FRAME_RATE,
    MF_SOURCE_READER_FIRST_AUDIO_STREAM,
};
use windows::core::Interface;

// -- Crate Imports --
use super::frame_layout::{FrameLayout, frame_layout, frame_rows};
use super::keyframes::{indexed_keyframes, keyframe_at_or_before, seek_point};
use super::reader::{self, Frame, Output, VIDEO};
use super::{VideoEditFailure, VideoEditStep, failed_at, refused_at};
use crate::platform::image_pixels::ImagePixels;
use crate::platform::recording::RecordingDevice;

/// Media Foundation's time unit, 100 nanoseconds, in a millisecond.
const UNITS_PER_MS: i64 = 10_000;
/// A frame's length when the stream names no rate: 30 a second.
const DEFAULT_FRAME_LENGTH: i64 = 333_333;

/// What a recording says of its video.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VideoFacts {
    /// The picture's size, without a decoder's padding.
    pub width: u32,
    pub height: u32,
    pub duration_ms: u64,
    /// Frames a second, as numerator and denominator.
    pub frame_rate: (u32, u32),
    /// The average bit rate the stream declares, when it does.
    pub bits_per_second: Option<u32>,
    pub has_sound: bool,
    /// Decoded on the GPU, not the CPU.
    pub on_gpu: bool,
    /// The keyframes came from the file's index, not a read of its samples.
    pub indexed: bool,
}

/// A device to decode on, and its manager.
struct DecodeDevice {
    manager: IMFDXGIDeviceManager,
    device: RecordingDevice,
}

/// A recording's video, open for decoding.
pub struct VideoSource {
    reader: IMFSourceReader,
    path: PathBuf,
    /// The size frames are scaled to; none for the clip's own size.
    size: Option<(u32, u32)>,
    /// Dropped after the reader that decodes on it.
    device: Option<DecodeDevice>,
    keyframes: Vec<i64>,
    facts: VideoFacts,
    /// Frames ending at or before this time are decoded and not shown.
    skip_before: Option<i64>,
    /// The keyframe the last seek asked for, until its first frame comes.
    landing: Option<i64>,
    /// How many times a seek opened the reader again.
    reopened: u32,
    _not_send: PhantomData<*const ()>,
}

/// One decoded frame.
pub struct DecodedFrame {
    frame: Frame,
    layout: FrameLayout,
    length: i64,
}

impl VideoSource {
    /// Open the recording at `path` decoding frames at `size`, or at its own
    /// size when none: on the GPU when it can, else, when a size is asked,
    /// on the CPU.
    pub fn open(path: &Path, size: Option<(u32, u32)>) -> Result<VideoSource, VideoEditFailure> {
        let device = decode_device().ok();
        let (reader, device) = match device {
            Some(device) => match reader::open(path, Some(&device.manager), Output::Frames(size)) {
                Ok((reader, _)) => (reader, Some(device)),
                Err(_) if size.is_some() => (cpu_reader(path, size)?, None),
                Err(error) => return Err(failed_at(VideoEditStep::Open)(error)),
            },
            None if size.is_some() => (cpu_reader(path, size)?, None),
            None => return Err(refused_at(VideoEditStep::Device)),
        };
        let (keyframes, indexed, span_ms) = keyframes_of(path)?;
        let facts = facts_of(&reader, (device.is_some(), indexed), span_ms)?;
        let path = path.to_path_buf();
        let (skip_before, landing, reopened) = (None, None, 0);
        Ok(VideoSource { reader, path, size, device, keyframes, facts, skip_before, landing, reopened, _not_send: PhantomData })
    }

    pub fn facts(&self) -> VideoFacts {
        self.facts
    }

    /// How many seeks opened the reader again.
    pub fn reopened(&self) -> u32 {
        self.reopened
    }

    /// The device a GPU source decodes on, where its textures lie.
    pub(in crate::platform) fn device(&self) -> Option<&RecordingDevice> {
        self.device.as_ref().map(|device| &device.device)
    }

    /// Decode at `size` from now on, from the start until the next seek.
    pub fn set_size(&mut self, size: (u32, u32)) -> Result<(), VideoEditFailure> {
        self.size = Some(size);
        self.reader = self.fresh_reader()?;
        (self.skip_before, self.landing) = (None, None);
        Ok(())
    }

    /// Move to `ms` (`seek_point`): the next frame is the keyframe at or before
    /// it, or, when `exact`, the frame showing it. A file with no index can
    /// land before the keyframe asked, so both decode forward to their frame.
    pub fn seek(&mut self, ms: u64, exact: bool) -> Result<(), VideoEditFailure> {
        let target = seek_point(ms);
        let keyframe = keyframe_at_or_before(&self.keyframes, target).unwrap_or(0);
        reader::seek(&self.reader, keyframe).map_err(failed_at(VideoEditStep::Seek))?;
        self.skip_before = Some(if exact { target } else { keyframe });
        self.landing = Some(keyframe);
        Ok(())
    }

    /// The next sample. The first after a seek that lands past its keyframe,
    /// or finds the stream ended, comes from a fresh reader sought once: a
    /// reader that has sought before can lose its way in a fragmented file.
    fn read(&mut self) -> Result<Option<Frame>, VideoEditFailure> {
        let frame = reader::next(&self.reader).map_err(failed_at(VideoEditStep::Read))?;
        let Some(keyframe) = self.landing.take() else {
            return Ok(frame);
        };
        if frame.as_ref().is_some_and(|frame| frame.time <= keyframe + UNITS_PER_MS) {
            return Ok(frame);
        }
        self.reader = self.fresh_reader()?;
        self.reopened += 1;
        reader::seek(&self.reader, keyframe).map_err(failed_at(VideoEditStep::Seek))?;
        reader::next(&self.reader).map_err(failed_at(VideoEditStep::Read))
    }

    fn fresh_reader(&self) -> Result<IMFSourceReader, VideoEditFailure> {
        let manager = self.device.as_ref().map(|device| &device.manager);
        let (reader, _) = reader::open(&self.path, manager, Output::Frames(self.size)).map_err(failed_at(VideoEditStep::Open))?;
        Ok(reader)
    }

    /// The next frame, or none at the end of the video. After an exact seek
    /// past the last frame, the last frame.
    pub fn next_frame(&mut self) -> Result<Option<DecodedFrame>, VideoEditFailure> {
        let frame_length = frame_length(self.facts.frame_rate);
        let mut passed = None;
        loop {
            let Some(frame) = self.read()? else {
                self.skip_before = None;
                return passed.map(|frame| self.decoded(frame, frame_length)).transpose();
            };
            let length = if frame.duration > 0 { frame.duration } else { frame_length };
            if self.skip_before.is_some_and(|target| frame.time + length <= target) {
                passed = Some(frame);
                continue;
            }
            self.skip_before = None;
            return self.decoded(frame, frame_length).map(Some);
        }
    }

    fn decoded(&self, frame: Frame, frame_length: i64) -> Result<DecodedFrame, VideoEditFailure> {
        // SAFETY: the reader's type now, after the frame it gave, so a format
        // change on the way to it is seen.
        let current = unsafe { self.reader.GetCurrentMediaType(VIDEO) }.map_err(failed_at(VideoEditStep::Read))?;
        let layout = frame_layout(&current).map_err(failed_at(VideoEditStep::Read))?;
        let length = if frame.duration > 0 { frame.duration } else { frame_length };
        Ok(DecodedFrame { frame, layout, length })
    }
}

impl DecodedFrame {
    /// When the frame shows, from the recording's start.
    pub fn time_ms(&self) -> f64 {
        self.frame.time as f64 / UNITS_PER_MS as f64
    }

    /// How long it shows.
    pub fn length_ms(&self) -> f64 {
        self.length as f64 / UNITS_PER_MS as f64
    }

    /// When it shows and for how long, in 100-nanosecond units.
    pub(in crate::platform) fn span(&self) -> (i64, i64) {
        (self.frame.time, self.length)
    }

    /// Its picture's pixels, opaque, copied to the CPU.
    pub fn pixels(&self) -> Result<ImagePixels, VideoEditFailure> {
        let rows = frame_rows(&self.frame.sample, self.layout).map_err(failed_at(VideoEditStep::Pixels))?;
        let picture = self.layout.picture;
        ImagePixels::new(picture.width, picture.height, rows).ok_or(refused_at(VideoEditStep::Pixels))
    }

    /// The texture a GPU frame lies in and its index there, with the area of
    /// it that is picture as left, top, width and height.
    pub(in crate::platform) fn texture(&self) -> Result<(ID3D11Texture2D, u32, [u32; 4]), VideoEditFailure> {
        let (texture, index) = sample_texture(&self.frame.sample).map_err(failed_at(VideoEditStep::Pixels))?;
        let picture = self.layout.picture;
        Ok((texture, index, [picture.left, picture.top, picture.width, picture.height]))
    }
}

/// The texture a decoded GPU sample lies in, and its index there.
pub(in crate::platform) fn sample_texture(sample: &IMFSample) -> windows::core::Result<(ID3D11Texture2D, u32)> {
    // SAFETY: the sample's first buffer, a DXGI buffer from a reader on a
    // device manager; the texture is returned owned.
    unsafe {
        let buffer: IMFDXGIBuffer = sample.GetBufferByIndex(0)?.cast()?;
        let mut raw = std::ptr::null_mut();
        buffer.GetResource(&ID3D11Texture2D::IID, &mut raw)?;
        Ok((ID3D11Texture2D::from_raw(raw), buffer.GetSubresourceIndex()?))
    }
}

/// A device on the default adapter and a manager on it.
fn decode_device() -> Result<DecodeDevice, VideoEditFailure> {
    let device = RecordingDevice::default_adapter()
        .map_err(|failure| VideoEditFailure { step: VideoEditStep::Device, code: failure.code })?;
    let manager = device.manager().map_err(failed_at(VideoEditStep::Device))?;
    Ok(DecodeDevice { manager, device })
}

fn cpu_reader(path: &Path, size: Option<(u32, u32)>) -> Result<IMFSourceReader, VideoEditFailure> {
    reader::open(path, None, Output::Frames(size)).map(|(reader, _)| reader).map_err(failed_at(VideoEditStep::Open))
}

/// The keyframes of the file at `path`, whether they came from its index,
/// and, when they came from its samples, where the last sample ends, in
/// milliseconds.
fn keyframes_of(path: &Path) -> Result<(Vec<i64>, bool, Option<u64>), VideoEditFailure> {
    let indexed = File::open(path).and_then(|mut file| indexed_keyframes(&mut file));
    if let Ok(Some(keyframes)) = indexed {
        return Ok((keyframes, true, None));
    }
    let failed = failed_at(VideoEditStep::Keyframes);
    let (samples, _) = reader::open(path, None, Output::Compressed).map_err(failed)?;
    let (mut keyframes, mut end) = (Vec::new(), 0);
    while let Some(frame) = reader::next(&samples).map_err(failed_at(VideoEditStep::Keyframes))? {
        if reader::is_keyframe(&frame.sample) {
            keyframes.push(frame.time);
        }
        end = end.max(frame.time + frame.duration);
    }
    Ok((keyframes, false, Some((end / UNITS_PER_MS).max(0) as u64)))
}

/// What the reader's video stream says of itself; `span_ms` stands in for
/// a length the file does not name.
fn facts_of(reader: &IMFSourceReader, (on_gpu, indexed): (bool, bool), span_ms: Option<u64>) -> Result<VideoFacts, VideoEditFailure> {
    let failed = failed_at(VideoEditStep::Open);
    // SAFETY: values read from the stream's first native types.
    let (native, has_sound) = unsafe {
        let native = reader.GetNativeMediaType(VIDEO, 0).map_err(failed)?;
        (native, reader.GetNativeMediaType(MF_SOURCE_READER_FIRST_AUDIO_STREAM.0 as u32, 0).is_ok())
    };
    let picture = frame_layout(&native).map_err(failed_at(VideoEditStep::Open))?.picture;
    // SAFETY: as above.
    let (rate, bits_per_second) = unsafe { (native.GetUINT64(&MF_MT_FRAME_RATE).ok(), native.GetUINT32(&MF_MT_AVG_BITRATE).ok()) };
    let frame_rate = rate.map_or((30, 1), |packed| ((packed >> 32) as u32, packed as u32));
    let duration_ms = reader::duration_ms(reader).or(span_ms).unwrap_or(0);
    Ok(VideoFacts { width: picture.width, height: picture.height, duration_ms, frame_rate, bits_per_second, has_sound, on_gpu, indexed })
}

/// One frame's length at `rate`, in 100-nanosecond units.
pub(super) fn frame_length((numerator, denominator): (u32, u32)) -> i64 {
    if numerator == 0 {
        return DEFAULT_FRAME_LENGTH;
    }
    10_000_000 * i64::from(denominator.max(1)) / i64::from(numerator)
}
