//! An export's video, frame by frame. The source decodes on the GPU at its
//! own size; each stretch the export keeps is sought as the source seeks,
//! from its stored keyframe forward to the exact frame. Each frame is copied,
//! cropped, out of the decoder's texture into a new texture of its own, its
//! area placed in the decoded picture and never in the decoder's padding;
//! the pixelated regions of its stretch of output are worked out from its
//! own pixels (`frame_mosaic`), the marks of the stretch are drawn over them
//! (`plate_compositor`) and it is written at its time on the output,
//! rebased past the cuts. A texture handed to the writer is never drawn
//! into again: the encoder holds
//! frames for as long as it needs them, and a texture rewritten while held
//! would put a later picture under an earlier frame's time. A frame that a
//! cut runs through is split: the part before the cut ends its stretch and
//! the part after starts the next. The writer is the recorder's, on the
//! source's device, asking each encoder for no B-frames, which the hardware
//! one must take, and the software one for its tuned quality level, each
//! with the target as its ceiling, a keyframe every two seconds and the High
//! profile where the encoder takes it. B-frames would put every frame late:
//! the fragmented MP4 sink writes no edit list and only positive composition
//! offsets, so the first frame of a stream that reorders shows a frame
//! after its time, and the picture trails the sound.

// -- Std Imports --
use std::path::Path;

// -- Windows Imports --
use windows::Win32::Graphics::Direct3D11::{D3D11_BOX, D3D11_TEXTURE2D_DESC};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::Media::MediaFoundation::{eAVEncCommonRateControlMode_Quality, eAVEncH264VProfile_High, eAVEncH264VProfile_Main};

// -- Crate Imports --
use super::frame_mosaic::{ExportMosaic, MosaicPass};
use super::plate_compositor::PlateCompositor;
use super::source::{DecodedFrame, VideoFacts, VideoSource};
use super::{VideoEditFailure, VideoEditStep, refused_at};
use crate::platform::ImagePixels;
use crate::platform::recording::{EncoderSettings, RecordingDevice, RecordingFailure, RecordingStep, VideoWriter, WriterFormat};

/// Media Foundation's time unit, 100 nanoseconds, in a millisecond.
const UNITS_PER_MS: i64 = 10_000;
/// The software encoder's quality level, 0 to 100: at it, a crop of a busy
/// recording and of a still one each spent less than its area's share of
/// the source's bits; at 60 the busy one spent nearly a tenth more.
const SOFTWARE_QUALITY: u32 = 57;
/// Seconds from one keyframe to the next.
const KEYFRAME_SECONDS: u32 = 2;

/// What an export writes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ExportFormat {
    /// The part of the picture kept: left, top, width and height, in its
    /// pixels, each side even.
    pub area: [u32; 4],
    /// The rate the encoder aims under, in bits a second.
    pub target_bits: u32,
    /// Encode on the hardware encoder, the software one after it fails.
    pub hardware: bool,
    /// The software encoder takes the area's size.
    pub software_fits: bool,
    /// Give the file a sound stream.
    pub sound: bool,
}

/// A stretch of the source the export keeps, from `start` up to `end`, and
/// where it starts on the output, in 100-nanosecond units.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ExportRun {
    pub start: i64,
    pub end: i64,
    pub output: i64,
}

/// The marks of a stretch of the output, painted: premultiplied pixels laid
/// with their top-left corner at `left`, `top` of the frame, over every
/// frame whose output time falls from `start` up to `end`, in 100-nanosecond
/// units.
#[derive(Clone, Debug, PartialEq)]
pub struct ExportPlate {
    pub start: i64,
    pub end: i64,
    pub left: u32,
    pub top: u32,
    pub pixels: ImagePixels,
}

/// A recording opened for an export, before its writer.
pub struct ExportSource {
    source: VideoSource,
}

/// An export under way. Fields drop in order: the writer first, the source
/// and the device it decodes on last.
pub struct Transcode {
    writer: VideoWriter,
    plates: Option<PlateCompositor>,
    mosaics: Option<MosaicPass>,
    source: VideoSource,
    runs: Vec<ExportRun>,
    /// The run written now.
    next: usize,
    /// The source was sought to that run's start.
    sought: bool,
    area: [u32; 4],
}

impl ExportSource {
    /// Open the recording at `path`, decoding on the GPU at its own size.
    pub fn open(path: &Path) -> Result<ExportSource, VideoEditFailure> {
        Ok(ExportSource { source: VideoSource::open(path, None)? })
    }

    pub fn facts(&self) -> VideoFacts {
        self.source.facts()
    }

    /// Start writing `format` to a new file at `partial`: `runs` of the
    /// source, in order, with `mosaics` pixelated and `plates` over them.
    /// Refused when an area lies past the picture or a file has the name.
    pub fn begin(self, partial: &Path, format: ExportFormat, runs: Vec<ExportRun>, over: (&[ExportPlate], &[ExportMosaic])) -> Result<Transcode, VideoEditFailure> {
        let (plates, mosaics) = over;
        let facts = self.source.facts();
        let [left, top, width, height] = format.area;
        let inside = width > 0 && height > 0 && left + width <= facts.width && top + height <= facts.height;
        let device = self.source.device().ok_or(refused_at(VideoEditStep::Device))?;
        if !inside {
            return Err(refused_at(VideoEditStep::Open));
        }
        let plates = if plates.is_empty() { None } else { Some(PlateCompositor::new(device, plates)?) };
        let mosaics = MosaicPass::new(device, mosaics)?;
        let writer = writer_for(device, partial, format, frames_a_second(facts.frame_rate))?;
        Ok(Transcode { writer, plates, mosaics, source: self.source, runs, next: 0, sought: false, area: format.area })
    }
}

impl Transcode {
    /// Write the export's next frame: the output time written up to, in
    /// 100-nanosecond units, or none once every run is written.
    pub fn step(&mut self) -> Result<Option<i64>, VideoEditFailure> {
        while let Some(&run) = self.runs.get(self.next) {
            if !self.sought {
                self.source.seek((run.start / UNITS_PER_MS).max(0) as u64, true)?;
                self.sought = true;
            }
            let Some(frame) = self.source.next_frame()? else {
                (self.next, self.sought) = (self.next + 1, false);
                continue;
            };
            let (time, length) = frame.span();
            match place(run, (time, time + length)) {
                Placed::Before => continue,
                Placed::After => (self.next, self.sought) = (self.next + 1, false),
                Placed::Kept { time, length, last } => {
                    self.write(frame, time, length)?;
                    if last {
                        (self.next, self.sought) = (self.next + 1, false);
                    }
                    return Ok(Some(time + length));
                }
            }
        }
        Ok(None)
    }

    /// Write `samples`, left then right, as the sound at output `time`
    /// lasting `length`, in 100-nanosecond units.
    pub fn write_sound(&mut self, time: i64, length: i64, samples: &[i16]) -> Result<(), VideoEditFailure> {
        self.writer.write_sound(time, length, samples).map_err(written(VideoEditStep::Write))
    }

    /// Finish the file and close it, so it can be renamed.
    pub fn finish(self) -> Result<(), VideoEditFailure> {
        let Transcode { writer, plates, mosaics, source, .. } = self;
        let finished = writer.finish().map_err(written(VideoEditStep::Finish));
        drop((plates, mosaics, source));
        finished
    }

    /// Crop `frame` into a texture of its own, pixelate its regions from its
    /// own pixels, draw its plate over it and write it at output `time` for
    /// `length`.
    fn write(&mut self, frame: DecodedFrame, time: i64, length: i64) -> Result<(), VideoEditFailure> {
        let (texture, index, picture) = frame.texture()?;
        let device = self.source.device().ok_or(refused_at(VideoEditStep::Device))?;
        let mut description = D3D11_TEXTURE2D_DESC::default();
        // SAFETY: fills a local description of a live texture.
        unsafe { texture.GetDesc(&mut description) };
        let [left, top, width, height] = self.area;
        if description.Format != DXGI_FORMAT_B8G8R8A8_UNORM || left + width > picture[2] || top + height > picture[3] {
            return Err(refused_at(VideoEditStep::Pixels));
        }
        let cropped = device.frame_texture(width, height).map_err(written(VideoEditStep::Pixels))?;
        let (left, top) = (picture[0] + left, picture[1] + top);
        let region = D3D11_BOX { left, top, front: 0, right: left + width, bottom: top + height, back: 1 };
        // SAFETY: two live textures of one format on the source's device,
        // which is multithread protected; the region lies inside the
        // decoded picture, checked above.
        unsafe { device.context.CopySubresourceRegion(&cropped, 0, 0, 0, 0, &texture, index, Some(&region)) };
        if let Some(mosaics) = &mut self.mosaics {
            mosaics.draw(device, (&texture, index, picture), (&cropped, self.area), time)?;
        }
        // Let go of the decoder's texture before the write, so it can reuse it.
        drop((texture, frame));
        if let Some(plates) = &self.plates {
            plates.compose(&cropped, time)?;
        }
        self.writer.hold(&cropped, time).map_err(written(VideoEditStep::Write))?;
        self.writer.write_held(length).map_err(written(VideoEditStep::Write))
    }
}

/// Where a frame showing from `start` up to `end` falls against a run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Placed {
    /// It ends before the run starts.
    Before,
    /// Its part inside the run shows at `time` on the output for `length`;
    /// `last` when it reaches the run's end.
    Kept { time: i64, length: i64, last: bool },
    /// It starts at or past the run's end.
    After,
}

fn place(run: ExportRun, (start, end): (i64, i64)) -> Placed {
    if start >= run.end {
        return Placed::After;
    }
    if end <= run.start {
        return Placed::Before;
    }
    let (from, to) = (start.max(run.start), end.min(run.end));
    Placed::Kept { time: run.output + from - run.start, length: to - from, last: end >= run.end }
}

/// A writer on a new file at `partial` for `format`: the hardware encoder
/// first when asked, then the software one when it takes the size; each with
/// the High profile, then Main, then the encoder's own. A taken name is
/// refused at once. A hardware encoder that will not write without B-frames
/// is never used with them: the software encoder writes instead, and with a
/// size it does not take the export is refused.
fn writer_for(device: &RecordingDevice, partial: &Path, format: ExportFormat, frame_rate: u32) -> Result<VideoWriter, VideoEditFailure> {
    let size = (format.area[2], format.area[3]);
    let profiles = [Some(eAVEncH264VProfile_High.0 as u32), Some(eAVEncH264VProfile_Main.0 as u32), None];
    let mut last = refused_at(VideoEditStep::Write);
    for hardware in encoders(format) {
        for profile in profiles {
            let encoder = export_settings(hardware, format.target_bits, frame_rate, profile);
            let writer_format = WriterFormat { input: size, output: size, frame_rate, hardware, sound: format.sound, encoder };
            match VideoWriter::create(device, partial, writer_format) {
                Ok(writer) => return Ok(writer),
                Err(failure) if failure.step == RecordingStep::File => return Err(written(VideoEditStep::Write)(failure)),
                Err(failure) if failure.step == RecordingStep::Settings => {
                    eprintln!("hexway: the hardware encoder will not write without B-frames, so it does not write this export");
                    last = refused_at(VideoEditStep::BFrames);
                    break;
                }
                Err(failure) => last = written(VideoEditStep::Write)(failure),
            }
        }
    }
    Err(last)
}

/// The encoders an export of `format` tries, in order: hardware is true.
fn encoders(format: ExportFormat) -> Vec<bool> {
    [true, false].into_iter().filter(|hardware| if *hardware { format.hardware } else { format.software_fits }).collect()
}

/// What an export asks of the hardware encoder, or of the software one.
fn export_settings(hardware: bool, target_bits: u32, frame_rate: u32, profile: Option<u32>) -> EncoderSettings {
    EncoderSettings {
        target_bits,
        rate_mode: Some(eAVEncCommonRateControlMode_Quality.0 as u32),
        quality: (!hardware).then_some(SOFTWARE_QUALITY),
        ceiling: true,
        profile,
        b_frames: Some(0),
        gop: Some(KEYFRAME_SECONDS * frame_rate),
        b_frames_required: hardware,
    }
}

/// Whole frames a second at `rate`, as numerator and denominator.
fn frames_a_second((numerator, denominator): (u32, u32)) -> u32 {
    let denominator = denominator.max(1);
    ((numerator + denominator / 2) / denominator).max(1)
}

/// The failure of `step` for a writer's failure, with its code.
fn written(step: VideoEditStep) -> impl Fn(RecordingFailure) -> VideoEditFailure {
    move |failure| VideoEditFailure { step, code: failure.code }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{ExportFormat, ExportRun, Placed, encoders, export_settings, frames_a_second, place};

    const RUN: ExportRun = ExportRun { start: 1_000_000, end: 2_000_000, output: 300_000 };

    #[test]
    fn a_frame_is_placed_on_the_output_rebased_past_the_cuts() {
        assert_eq!(place(RUN, (1_000_000, 1_333_333)), Placed::Kept { time: 300_000, length: 333_333, last: false });
        assert_eq!(place(RUN, (1_666_667, 2_000_000)), Placed::Kept { time: 966_667, length: 333_333, last: true });
    }

    #[test]
    fn a_frame_a_cut_runs_through_keeps_only_its_part_inside_the_run() {
        assert_eq!(place(RUN, (900_000, 1_233_333)), Placed::Kept { time: 300_000, length: 233_333, last: false }, "its head is cut");
        assert_eq!(place(RUN, (1_900_000, 2_233_333)), Placed::Kept { time: 1_200_000, length: 100_000, last: true }, "its tail is cut");
        assert_eq!(place(RUN, (900_000, 2_100_000)), Placed::Kept { time: 300_000, length: 1_000_000, last: true }, "it spans the run");
    }

    #[test]
    fn a_frame_outside_the_run_is_not_written() {
        assert_eq!(place(RUN, (666_667, 1_000_000)), Placed::Before, "it ends where the run starts");
        assert_eq!(place(RUN, (2_000_000, 2_333_333)), Placed::After, "it starts where the run ends");
    }

    #[test]
    fn neither_encoder_gets_b_frames_and_the_software_one_gets_its_quality_level() {
        let hardware = export_settings(true, 5_000_000, 30, None);
        assert_eq!((hardware.b_frames, hardware.quality, hardware.gop, hardware.ceiling), (Some(0), None, Some(60), true));
        let software = export_settings(false, 5_000_000, 30, Some(100));
        assert_eq!((software.b_frames, software.profile, software.target_bits), (Some(0), Some(100), 5_000_000));
        assert!(software.quality.is_some_and(|level| level < 100));
        assert_eq!((frames_a_second((30, 1)), frames_a_second((30_000, 1001)), frames_a_second((0, 0))), (30, 30, 1));
        assert!(hardware.b_frames_required && !software.b_frames_required, "only the hardware encoder must go without them");
    }

    #[test]
    fn the_software_encoder_follows_the_hardware_one_only_for_a_size_it_takes() {
        let format = |hardware, software_fits| ExportFormat { area: [0, 0, 1920, 1080], target_bits: 1, hardware, sound: false, software_fits };
        assert_eq!(encoders(format(true, true)), [true, false]);
        assert_eq!(encoders(format(true, false)), [true], "past 1080p the hardware encoder alone");
        assert_eq!(encoders(format(false, true)), [false]);
    }
}
