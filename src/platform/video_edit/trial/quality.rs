//! What an export costs in size and in picture: each variant of the
//! encoder's settings exports the clip whole, and the export's settings
//! also export its middle three quarters; each output's video is weighed
//! against the source's, and every 30th frame's luma is compared with the
//! source frame shown at the same time (`likeness`). Both files are decoded
//! on the GPU and only the compared frames are read back.

// -- Crate Imports --
use super::export::{StoredVideo, export, size_fields, stored_video};
use super::gpu::TrialDevice;
use super::likeness::{luma, psnr, ssim};
use super::reader::{self, Frame, Output};
use super::writer::{EXPORT, VARIANTS, Variant};
use super::{Area, clips, measure, trial_thread};
use crate::config::scratch::ScratchDirectory;
use crate::platform::probe_video_encoders;

/// Every this many output frames, one is compared.
const EVERY: u64 = 30;
/// A PSNR past this, equal frames included, counts as this.
const PSNR_CEILING: f64 = 100.0;

/// Prints, per clip, encoder and variant, the output's size against the
/// source's, the PSNR and SSIM of its compared frames (mean and least), and
/// what the encoder held. The software encoder runs only on a clip of at
/// most 1920 x 1080.
#[test]
#[ignore = "exports and compares the clips named by HEXWAY_TRIAL_CLIP_1080 and HEXWAY_TRIAL_CLIP_4K; run by hand"]
fn exports_keep_their_size_and_picture() {
    const GATE: &str = "g7";
    let clips = clips(GATE, &["1080", "4k"]);
    if clips.is_empty() {
        return;
    }
    let _thread = trial_thread();
    let probe = probe_video_encoders().expect("the encoders are listed");
    let device = TrialDevice::new().expect("a hardware D3D11 device");
    let scratch = ScratchDirectory::new("video_edit_trial_quality");
    for clip in &clips {
        let source = stored_video(&clip.path).expect("the clip's video stream");
        let size = source.facts.size;
        let mut runs: Vec<(&Variant, &str, Area)> = VARIANTS.iter().map(|variant| (variant, "same", Area::whole(size))).collect();
        runs.push((&EXPORT, "crop", Area::middle(size, 3, 4)));
        for (encoder, hardware) in [("hw", true), ("sw", false)] {
            let skipped = if hardware && !probe.hardware {
                Some("no-hardware-encoder")
            } else if !hardware && (size.0 > 1920 || size.1 > 1080) {
                Some("over-1920x1080")
            } else {
                None
            };
            if let Some(reason) = skipped {
                measure(GATE, clip.label, &format!("encoder={encoder} skipped={reason}"));
                continue;
            }
            for &(variant, crop, area) in &runs {
                let output = scratch.path.join(format!("{}-{encoder}-{}-{crop}.mp4", clip.label, variant.name));
                let measured = export(&device, (&clip.path, &source), &output, Some(area), (hardware, variant)).and_then(|run| {
                    let written = stored_video(&output)?;
                    let likeness = compare(&device, (&clip.path, &source), &output, area)?;
                    Ok((run, written, likeness))
                });
                let line = match measured {
                    Ok((run, written, likeness)) => format!(
                        "encoder={encoder} variant={} crop={crop} target_kbps={} {} {likeness} {}",
                        variant.name,
                        run.target_bits / 1000,
                        size_fields(&source, &written, area),
                        run.said
                    ),
                    Err(error) => format!("encoder={encoder} variant={} crop={crop} failed=0x{:08X}", variant.name, error.code().0 as u32),
                };
                measure(GATE, clip.label, &line);
                let _ = std::fs::remove_file(&output);
            }
        }
    }
}

/// `psnr_mean=... psnr_min=... ssim_mean=... ssim_min=... compared=...`:
/// every `EVERY`th frame of `output` against `area` of the source frame
/// shown at its time, both timed from their first frame.
fn compare(device: &TrialDevice, (clip, source): (&std::path::Path, &StoredVideo), output: &std::path::Path, area: Area) -> windows::core::Result<String> {
    let (source_in, _) = reader::open(clip, Some(&device.manager), Output::Frames(None))?;
    let (output_in, _) = reader::open(output, Some(&device.manager), Output::Frames(None))?;
    let (source_size, output_size) = (reader::frame_size(&source_in)?, reader::frame_size(&output_in)?);
    if output_size.0 < area.width || output_size.1 < area.height {
        return Err(windows::core::Error::empty());
    }
    let half = source.frame_length() / 2;
    let first = |frame: Option<Frame>| frame.ok_or_else(windows::core::Error::empty);
    let mut shown = first(reader::next(&source_in)?)?;
    let source_start = shown.time;
    let mut output_start = None;
    let (mut psnrs, mut ssims, mut index) = (Vec::new(), Vec::new(), 0u64);
    while let Some(frame) = reader::next(&output_in)? {
        let time = frame.time - *output_start.get_or_insert(frame.time);
        index += 1;
        if (index - 1) % EVERY != 0 {
            continue;
        }
        while shown.time - source_start + half <= time {
            let Some(later) = reader::next(&source_in)? else { break };
            shown = later;
        }
        if (shown.time - source_start - time).abs() > half {
            continue;
        }
        let a = luma(&reader::cpu_pixels(&shown.sample, source_size)?, source_size.0, area);
        let b = luma(&reader::cpu_pixels(&frame.sample, output_size)?, output_size.0, Area::whole((area.width, area.height)));
        psnrs.push(psnr(&a, &b).min(PSNR_CEILING));
        ssims.push(ssim(&a, &b, area.width as usize));
    }
    let mean = |values: &[f64]| values.iter().sum::<f64>() / values.len().max(1) as f64;
    let least = |values: &[f64]| values.iter().copied().fold(f64::INFINITY, f64::min);
    Ok(format!(
        "psnr_mean={:.2} psnr_min={:.2} ssim_mean={:.4} ssim_min={:.4} compared={}",
        mean(&psnrs),
        least(&psnrs),
        mean(&ssims),
        least(&ssims),
        psnrs.len()
    ))
}
