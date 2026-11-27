//! How fast an export runs, decoding, cropping and encoding together, on the
//! hardware encoder and the software one, at the clip's size and cropped to
//! the middle three quarters of each side, with the export's settings. The
//! software encoder takes at most 1920 x 1080, so a larger clip is not run
//! on it.

// -- Crate Imports --
use super::export::{export, size_fields, stored_video};
use super::gpu::TrialDevice;
use super::writer::EXPORT;
use super::{Area, clips, measure, trial_thread};
use crate::config::scratch::ScratchDirectory;
use crate::platform::probe_video_encoders;

/// The largest frame the software encoder takes.
const SOFTWARE_MOST: (u32, u32) = (1920, 1080);

/// Prints, per clip, `source` (its size, rate, frames and bit rates), then
/// per encoder and crop the run's speed, its size against the source's,
/// and what the encoder held.
#[test]
#[ignore = "exports the clips named by HEXWAY_TRIAL_CLIP_1080 and HEXWAY_TRIAL_CLIP_4K; run by hand"]
fn export_speed_on_each_encoder() {
    const GATE: &str = "g4";
    let clips = clips(GATE, &["1080", "4k"]);
    if clips.is_empty() {
        return;
    }
    let _thread = trial_thread();
    let probe = probe_video_encoders().expect("the encoders are listed");
    let device = TrialDevice::new().expect("a hardware D3D11 device");
    let scratch = ScratchDirectory::new("video_edit_trial_speed");
    for clip in &clips {
        let source = stored_video(&clip.path).expect("the clip's video stream");
        let size = source.facts.size;
        let declared = source.facts.declared_bits.map_or("none".to_owned(), |bits| (bits / 1000).to_string());
        measure(
            GATE,
            clip.label,
            &format!(
                "source size={}x{} rate={}/{} frames={} duration_ms={} kbps={:.0} declared_kbps={declared}",
                size.0,
                size.1,
                source.facts.rate.0,
                source.facts.rate.1,
                source.frames,
                source.facts.duration_ms.map_or("none".to_owned(), |duration| duration.to_string()),
                source.bits_per_second() / 1000.0
            ),
        );
        for (encoder, hardware) in [("hw", true), ("sw", false)] {
            if hardware && !probe.hardware {
                measure(GATE, clip.label, &format!("encoder={encoder} skipped=no-hardware-encoder"));
                continue;
            }
            if !hardware && (size.0 > SOFTWARE_MOST.0 || size.1 > SOFTWARE_MOST.1) {
                measure(GATE, clip.label, &format!("encoder={encoder} skipped=over-1920x1080"));
                continue;
            }
            for (crop, area) in [("same", Area::whole(size)), ("crop", Area::middle(size, 3, 4))] {
                let output = scratch.path.join(format!("{}-{encoder}-{crop}.mp4", clip.label));
                let run = export(&device, (&clip.path, &source), &output, Some(area), (hardware, &EXPORT));
                let line = match run.and_then(|run| Ok((stored_video(&output)?, run))) {
                    Ok((written, run)) => format!(
                        "encoder={encoder} crop={crop} out={}x{} {} target_kbps={} {} {}",
                        area.width,
                        area.height,
                        run.speed(),
                        run.target_bits / 1000,
                        size_fields(&source, &written, area),
                        run.said
                    ),
                    Err(error) => format!("encoder={encoder} crop={crop} failed=0x{:08X}", error.code().0 as u32),
                };
                measure(GATE, clip.label, &line);
            }
        }
    }
}
