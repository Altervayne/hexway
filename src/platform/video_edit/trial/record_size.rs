//! How small a recording can get and what it costs in picture and in seeks.
//! A scratch copy of the 1080 clip is written again through the recorder's
//! own writer (`VideoWriter`, its fragmented MP4 sink and its settings'
//! settle), once per row of settings: each decoded frame is copied into a
//! texture of its own and held at the time and for the length the recorder
//! first gave it, rebased to the first frame's, so the encoder sees a
//! recording's 30 fps pacing without its wall clock. Each output's video is
//! weighed, every 7th frame's luma is compared with the source frame shown
//! at its time (a stride no keyframe spacing tried here divides, so the
//! compared frames are not all keyframes), and the output is sought twice:
//! by the reader alone (`seek`, on the GPU, from the keyframe at or before
//! each point), and through the preview's own source, which opens its
//! reader again when a seek loses its way. The source is itself lossy: the
//! likeness is to it, not to the screen.
//!
//! `HEXWAY_TRIAL_SIZE_ROWS`, a comma-separated list of row names such as
//! `hw-q50-gop60`, runs only those rows; unset, every hardware row runs and
//! the software rows `SOFTWARE_ROWS` name. `HEXWAY_TRIAL_SIZE_KEEP`, a
//! folder, made when missing, keeps each output there under its clip's and
//! row's names; an output whose name is taken there is refused, never
//! overwritten.

// -- Std Imports --
use std::path::{Path, PathBuf};
use std::time::Instant;

// -- Windows Imports --
use windows::Win32::Media::MediaFoundation::{
    eAVEncCommonRateControlMode_PeakConstrainedVBR, eAVEncCommonRateControlMode_Quality,
    eAVEncCommonRateControlMode_UnconstrainedVBR,
};
use windows::core::HRESULT;

// -- Crate Imports --
use super::export::{StoredVideo, stored_video};
use super::gpu::{Cropper, TrialDevice, sample_texture};
use super::quality::likeness_series;
use super::reader::{self, Output};
use super::seek::seek_clip;
use super::writer::held;
use super::{Area, Clip, UNITS_PER_MS, VIEW_SIZE, clips, measure, percentile, spread_points, trial_thread};
use crate::config::scratch::ScratchDirectory;
use crate::platform::probe_video_encoders;
use crate::platform::recording::{EncoderSettings, RecordingDevice, RecordingFailure, VideoWriter, WriterFormat, average_bitrate};
use crate::platform::video_edit::{VideoEditFailure, VideoSource};

/// The gate the size lines are printed under.
const GATE: &str = "size";
/// The points each output is sought at through the preview's source.
const SEEK_POINTS: usize = 50;
/// Every this many output frames, one is compared.
const EVERY: u64 = 7;
/// The lowest values averaged as a clip's worst frames.
const WORST: usize = 5;
/// The quality levels tried, each with the encoder's keyframe spacing and
/// with each of `GOPS`.
const LEVELS: [u32; 4] = [70, 60, 50, 40];
/// Keyframe spacings tried, in frames.
const GOPS: [u32; 2] = [60, 150];
/// Ceilings under quality control, in kilobits a second.
const CEILINGS_KBPS: [u32; 2] = [4000, 6000];
/// Rates for the bit-rate modes, in kilobits a second.
const RATES_KBPS: [u32; 3] = [2500, 4000, 6000];
/// The keyframe spacing the bit-rate modes run with, in frames.
const RATE_GOP: u32 = 60;
/// The rows the software encoder runs when no row is named.
const SOFTWARE_ROWS: [&str; 3] = ["sw-baseline", "sw-q50-gop60", "sw-q60-gop60"];

/// One set of recorder settings, named for its line and its file.
struct SizeRow {
    name: String,
    hardware: bool,
    settings: EncoderSettings,
}

/// Prints, per row, the output's bit rate and megabytes a minute, its
/// keyframe spacing, its PSNR and SSIM against the source (mean, worst
/// frames' mean, least), what the encoder holds, then the seek lines and
/// their summary.
#[test]
#[ignore = "re-records a scratch copy of the clip named by HEXWAY_TRIAL_CLIP_1080 at many settings; run by hand"]
fn recordings_shrink_by_their_encoder_settings() {
    let clips = clips(GATE, &["1080"]);
    if clips.is_empty() {
        return;
    }
    let _thread = trial_thread();
    let probe = probe_video_encoders().expect("the encoders are listed");
    let device = TrialDevice::new().expect("a hardware D3D11 device");
    let recorder = RecordingDevice { device: device.device.clone(), context: device.context.clone() };
    let scratch = ScratchDirectory::new("video_edit_trial_record_size");
    let named: Option<Vec<String>> =
        std::env::var("HEXWAY_TRIAL_SIZE_ROWS").ok().map(|list| list.split(',').map(|name| name.trim().to_owned()).collect());
    let keep = std::env::var_os("HEXWAY_TRIAL_SIZE_KEEP").map(PathBuf::from);
    if let Some(folder) = &keep {
        std::fs::create_dir_all(folder).expect("the folder outputs are kept in");
    }
    for clip in &clips {
        // A line of its own: the harness writes the test's name ahead of the first.
        println!();
        let stem = clip.path.file_stem().map_or("clip".to_owned(), |stem| stem.to_string_lossy().replace(' ', "-"));
        let copy = scratch.path.join("source.mp4");
        std::fs::copy(&clip.path, &copy).expect("a scratch copy of the clip");
        let source = stored_video(&copy).expect("the clip's video stream");
        let frame_rate = frames_a_second(source.facts.rate);
        measure(GATE, &stem, &format!("source {}", weight(&source)));
        let seeks = preview_seeks(&copy).unwrap_or_else(|failure| format!("preview_failed={:?}:0x{:08X}", failure.step, failure.code));
        measure(GATE, &stem, &format!("source {seeks}"));
        let chosen = rows(source.facts.size, frame_rate).into_iter().filter(|row| match &named {
            Some(names) => names.contains(&row.name),
            None => row.hardware || SOFTWARE_ROWS.contains(&row.name.as_str()),
        });
        for row in chosen {
            if row.hardware && !probe.hardware {
                measure(GATE, &stem, &format!("row={} skipped=no-hardware-encoder", row.name));
                continue;
            }
            let folder = keep.as_deref().unwrap_or(&scratch.path);
            let output = folder.join(format!("{stem}-{}.mp4", row.name));
            let measured = record(&device, &recorder, &copy, &output, &row).and_then(|said| {
                let written = stored_video(&output)?;
                let (psnrs, ssims) = likeness_series(&device, (&copy, &source), &output, Area::whole(source.facts.size), EVERY)?;
                Ok((said, written, psnrs, ssims))
            });
            match measured {
                Ok((said, written, psnrs, ssims)) => {
                    let line = format!(
                        "row={} {} psnr={} ssim={} compared={} {said}",
                        row.name,
                        weight(&written),
                        spread(&psnrs, 2),
                        spread(&ssims, 4),
                        psnrs.len()
                    );
                    measure(GATE, &stem, &line);
                    if let Err(error) = seek_clip(&Clip { label: "size", path: output.clone() }, ("gpu", Some(&device.manager)), true) {
                        measure(GATE, &stem, &format!("row={} seek_failed=0x{:08X}", row.name, error.code().0 as u32));
                    }
                    let seeks = preview_seeks(&output).unwrap_or_else(|failure| format!("preview_failed={:?}:0x{:08X}", failure.step, failure.code));
                    measure(GATE, &stem, &format!("row={} {seeks}", row.name));
                }
                Err(error) => measure(GATE, &stem, &format!("row={} failed=0x{:08X}", row.name, error.code().0 as u32)),
            }
            if keep.is_none() {
                let _ = std::fs::remove_file(&output);
            }
        }
        let _ = std::fs::remove_file(&copy);
    }
}

/// Every row, the recorder's own settings first, on the hardware encoder
/// and then on the software one.
fn rows((width, height): (u32, u32), frame_rate: u32) -> Vec<SizeRow> {
    let quality = eAVEncCommonRateControlMode_Quality.0 as u32;
    let baseline = EncoderSettings {
        target_bits: average_bitrate(width, height, frame_rate),
        rate_mode: Some(quality),
        quality: None,
        ceiling: false,
        profile: None,
        b_frames: None,
        gop: None,
        b_frames_required: false,
    };
    let mut settings = vec![("baseline".to_owned(), baseline)];
    for level in LEVELS {
        settings.push((format!("q{level}"), EncoderSettings { quality: Some(level), ..baseline }));
        for gop in GOPS {
            settings.push((format!("q{level}-gop{gop}"), EncoderSettings { quality: Some(level), gop: Some(gop), ..baseline }));
        }
    }
    for kbps in CEILINGS_KBPS {
        settings.push((format!("qcap{kbps}k"), EncoderSettings { target_bits: kbps * 1000, ceiling: true, ..baseline }));
    }
    let modes = [("vbr", eAVEncCommonRateControlMode_UnconstrainedVBR.0, false), ("pcvbr", eAVEncCommonRateControlMode_PeakConstrainedVBR.0, true)];
    for (mode_name, mode, ceiling) in modes {
        for kbps in RATES_KBPS {
            let rated = EncoderSettings { target_bits: kbps * 1000, rate_mode: Some(mode as u32), ceiling, gop: Some(RATE_GOP), ..baseline };
            settings.push((format!("{mode_name}{kbps}k-gop{RATE_GOP}"), rated));
        }
    }
    [(true, "hw"), (false, "sw")]
        .into_iter()
        .flat_map(|(hardware, encoder)| {
            settings.iter().map(move |(name, settings)| SizeRow { name: format!("{encoder}-{name}"), hardware, settings: *settings })
        })
        .collect()
}

/// Writes the clip at `clip` into a new file at `output` through the
/// recorder's writer set by `row`, each frame at its own time and length;
/// what the encoder holds once writing.
fn record(device: &TrialDevice, recorder: &RecordingDevice, clip: &Path, output: &Path, row: &SizeRow) -> windows::core::Result<String> {
    let (frames_in, _) = reader::open(clip, Some(&device.manager), Output::Frames(None))?;
    let Some(first) = reader::next(&frames_in)? else {
        return Err(windows::core::Error::empty());
    };
    let picture = reader::picture_area(&frames_in)?;
    let size = (picture.width, picture.height);
    let cropper = Cropper::new(&sample_texture(&first.sample)?.0, picture);
    let rate = frames_a_second(reader::stream_facts(&frames_in)?.rate);
    let format = WriterFormat { input: size, output: size, frame_rate: rate, hardware: row.hardware, sound: false, encoder: row.settings };
    let mut writer = VideoWriter::create(recorder, output, format).map_err(as_error)?;
    let said = held(writer.sink_writer(), 0);
    let (start, default_length) = (first.time, 10_000_000 / i64::from(rate));
    let mut next = Some(first);
    while let Some(frame) = next {
        let length = if frame.duration > 0 { frame.duration } else { default_length };
        let time = frame.time - start;
        let texture = sample_texture(&frame.sample)?;
        let copied = cropper.crop((&device.device, &device.context), (&texture.0, texture.1))?;
        // Released before the write, so the decoder can reuse its texture.
        drop((texture, frame));
        writer.hold(&copied, time).map_err(as_error)?;
        writer.write_held(length).map_err(as_error)?;
        next = reader::next(&frames_in)?;
    }
    writer.finish().map_err(as_error)?;
    Ok(said)
}

/// `preview_on_gpu=... preview_p50_ms=... preview_p95_ms=... preview_max_ms=...
/// reopened=... missed=...`: the trial's seek points through the preview's own
/// source at the view's size, each an exact seek to the frame showing the
/// point, read back to the CPU. A seek missed gives no frame, or one that
/// does not show its point.
fn preview_seeks(path: &Path) -> Result<String, VideoEditFailure> {
    let mut source = VideoSource::open(path, Some(VIEW_SIZE))?;
    let facts = source.facts();
    let (mut times, mut missed) = (Vec::new(), 0);
    for point in spread_points(SEEK_POINTS, facts.duration_ms.saturating_sub(1000)) {
        let begun = Instant::now();
        source.seek(point, true)?;
        let Some(frame) = source.next_frame()? else {
            missed += 1;
            continue;
        };
        frame.pixels()?;
        times.push(begun.elapsed().as_secs_f64() * 1000.0);
        let ((time, length), target) = (frame.span(), point as i64 * UNITS_PER_MS);
        missed += usize::from(time > target + UNITS_PER_MS || time + length + UNITS_PER_MS <= target);
    }
    times.sort_by(f64::total_cmp);
    Ok(format!(
        "preview_on_gpu={} preview_p50_ms={:.1} preview_p95_ms={:.1} preview_max_ms={:.1} reopened={} missed={missed}",
        facts.on_gpu,
        percentile(&times, 50),
        percentile(&times, 95),
        times.last().copied().unwrap_or(0.0),
        source.reopened()
    ))
}

/// `mbps=... mb_per_min=... frames=... gop_median=...` of a stored video.
fn weight(video: &StoredVideo) -> String {
    let bits = video.bits_per_second();
    let mut spacing: Vec<i64> = video.keyframes.windows(2).map(|pair| pair[1] - pair[0]).collect();
    spacing.sort_unstable();
    let median = spacing.get(spacing.len() / 2).map_or(0.0, |&gap| gap as f64 / video.frame_length().max(1) as f64);
    format!(
        "mbps={:.2} mb_per_min={:.1} frames={} keyframes={} gop_median={median:.0}",
        bits / 1e6,
        bits * 60.0 / 8.0 / 1e6,
        video.frames,
        video.keyframes.len()
    )
}

/// `mean/worst/least` of `values`, the worst being the mean of the `WORST`
/// lowest, with `digits` decimals.
fn spread(values: &[f64], digits: usize) -> String {
    let mut sorted = values.to_vec();
    sorted.sort_by(f64::total_cmp);
    let mean = |values: &[f64]| values.iter().sum::<f64>() / values.len().max(1) as f64;
    let least = sorted.first().copied().unwrap_or(0.0);
    format!("{:.digits$}/{:.digits$}/{least:.digits$}", mean(&sorted), mean(&sorted[..WORST.min(sorted.len())]))
}

/// Whole frames a second at `rate`, as numerator and denominator.
fn frames_a_second((numerator, denominator): (u32, u32)) -> u32 {
    let denominator = denominator.max(1);
    ((numerator + denominator / 2) / denominator).max(1)
}

/// The writer's failure as an error with its code.
fn as_error(failure: RecordingFailure) -> windows::core::Error {
    windows::core::Error::from(HRESULT(failure.code as i32))
}
