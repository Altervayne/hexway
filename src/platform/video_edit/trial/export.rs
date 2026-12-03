//! One export as the trials run it: the clip decoded on the GPU, each frame
//! copied, cropped, into a texture of its own and written with its own time
//! (rebased to the first frame's) and length, then the file finished. A
//! crop is placed in the decoded picture, never in the decoder's padding
//! around it. The wall time
//! covers decoding, cropping and encoding together. A clip's video stream
//! is also read as stored, for the bytes it spends and where its keyframes
//! fall.

// -- Std Imports --
use std::path::Path;
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::gpu::{Cropper, TrialDevice, sample_texture, surface_sample};
use super::reader::{self, Output, StreamFacts};
use super::writer::{self, Bits, Variant, WriterSetup};
use super::{Area, UNITS_PER_MS};

/// A video stream read as stored.
pub(super) struct StoredVideo {
    pub(super) facts: StreamFacts,
    pub(super) frames: u64,
    pub(super) bytes: u64,
    /// From the first sample's start to the last one's end, in
    /// 100-nanosecond units.
    pub(super) span: i64,
    /// Each keyframe's time, in 100-nanosecond units.
    pub(super) keyframes: Vec<i64>,
}

impl StoredVideo {
    /// The bits the stream spends a second.
    pub(super) fn bits_per_second(&self) -> f64 {
        self.bytes as f64 * 8.0 / (self.span.max(1) as f64 / 1e7)
    }

    /// The length of one frame, in 100-nanosecond units.
    pub(super) fn frame_length(&self) -> i64 {
        let (numerator, denominator) = self.facts.rate;
        10_000_000 * i64::from(denominator.max(1)) / i64::from(numerator.max(1))
    }
}

/// The video stream of the file at `path`, read as stored.
pub(super) fn stored_video(path: &Path) -> windows::core::Result<StoredVideo> {
    let (source, _) = reader::open(path, None, Output::Compressed)?;
    let facts = reader::stream_facts(&source)?;
    let (mut frames, mut bytes, mut first, mut end, mut keyframes) = (0, 0, None, 0, Vec::new());
    while let Some(frame) = reader::next(&source)? {
        frames += 1;
        bytes += reader::sample_bytes(&frame.sample);
        first.get_or_insert(frame.time);
        end = end.max(frame.time + frame.duration);
        if reader::is_keyframe(&frame.sample) {
            keyframes.push(frame.time);
        }
    }
    Ok(StoredVideo { facts, frames, bytes, span: end - first.unwrap_or(0), keyframes })
}

/// The bit rate `variant` asks for an output of `area` from `source`.
pub(super) fn target_bits(variant: &Variant, source: &StoredVideo, area: Area) -> u32 {
    let (width, height) = source.facts.size;
    let (numerator, denominator) = source.facts.rate;
    let fps = f64::from(numerator) / f64::from(denominator.max(1));
    let bits = match variant.bits {
        Bits::Source => {
            let per_pixel_frame = source.bits_per_second() / (f64::from(width) * f64::from(height) * fps).max(1.0);
            (per_pixel_frame * area.pixels() as f64 * fps).min(source.bits_per_second())
        }
        Bits::Recorder => area.pixels() as f64 * fps / 10.0,
    };
    bits.clamp(1.0, f64::from(u32::MAX)) as u32
}

/// How `output`'s video, of `area`, compares in size with `source`'s: the
/// ratio of their bytes, the ratio of their areas, and the first over the
/// second.
pub(super) fn size_fields(source: &StoredVideo, output: &StoredVideo, area: Area) -> String {
    let (width, height) = source.facts.size;
    let size_ratio = output.bytes as f64 / source.bytes.max(1) as f64;
    let area_ratio = area.pixels() as f64 / (u64::from(width) * u64::from(height)).max(1) as f64;
    format!(
        "bytes={} source_bytes={} size_ratio={size_ratio:.3} area_ratio={area_ratio:.3} ratio_over_area={:.3} frames={} source_frames={}",
        output.bytes,
        source.bytes,
        size_ratio / area_ratio,
        output.frames,
        source.frames
    )
}

/// What an export did.
pub(super) struct ExportRun {
    pub(super) frames: u64,
    pub(super) wall: Duration,
    /// The length of video written.
    pub(super) media: Duration,
    pub(super) target_bits: u32,
    /// What the writer said of its encoder.
    pub(super) said: String,
}

impl ExportRun {
    /// `fps=... realtime=...` of the run.
    pub(super) fn speed(&self) -> String {
        let wall = self.wall.as_secs_f64().max(1e-9);
        format!("fps={:.1} realtime={:.2}", self.frames as f64 / wall, self.media.as_secs_f64() / wall)
    }
}

/// Export `area` of the clip at `clip`'s picture (the whole picture when
/// none) into a
/// new file at `output`, on the hardware encoder or the software one, set by
/// `variant`.
pub(super) fn export(
    device: &TrialDevice,
    (clip, source): (&Path, &StoredVideo),
    output: &Path,
    area: Option<Area>,
    (hardware, variant): (bool, &Variant),
) -> windows::core::Result<ExportRun> {
    let begun = Instant::now();
    let (frames_in, subtype) = reader::open(clip, Some(&device.manager), Output::Frames(None))?;
    let subtype = subtype.ok_or_else(windows::core::Error::empty)?;
    let Some(first) = reader::next(&frames_in)? else {
        return Err(windows::core::Error::empty());
    };
    let picture = reader::picture_area(&frames_in)?;
    let area = area.unwrap_or(Area::whole((picture.width, picture.height)));
    if area.left + area.width > picture.width || area.top + area.height > picture.height {
        return Err(windows::core::Error::empty());
    }
    let placed = Area { left: picture.left + area.left, top: picture.top + area.top, ..area };
    let cropper = Cropper::new(&sample_texture(&first.sample)?.0, placed);
    let target_bits = target_bits(variant, source, area);
    let setup = WriterSetup { size: (area.width, area.height), rate: source.facts.rate, subtype, hardware, target_bits };
    let made = writer::create(output, &device.manager, setup, variant)?;
    let (start, default_length) = (first.time, source.frame_length());
    let (mut frames, mut end) = (0u64, 0i64);
    let mut next = Some(first);
    while let Some(frame) = next {
        let length = if frame.duration > 0 { frame.duration } else { default_length };
        let time = frame.time - start;
        let texture = sample_texture(&frame.sample)?;
        let cropped = cropper.crop((&device.device, &device.context), (&texture.0, texture.1))?;
        // Released before the write, so the decoder can reuse its texture.
        drop((texture, frame));
        let sample = surface_sample(&cropped, time, length)?;
        // SAFETY: a sample made here, handed once to the live writer's
        // stream.
        unsafe { made.writer.WriteSample(made.stream, &sample) }?;
        (frames, end) = (frames + 1, time + length);
        next = reader::next(&frames_in)?;
    }
    // SAFETY: the live writer, finished once.
    unsafe { made.writer.Finalize() }?;
    let media = Duration::from_millis((end / UNITS_PER_MS).max(0) as u64);
    Ok(ExportRun { frames, wall: begun.elapsed(), media, target_bits, said: made.said })
}
