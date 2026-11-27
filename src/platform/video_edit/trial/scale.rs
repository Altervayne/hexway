//! Decoding at the view's size, as a preview does: the reader's advanced
//! video processing asked for frames of 960 x 540, on the GPU decoder (read
//! back to CPU pixels) and the CPU one, against the GPU decoder at the
//! clip's own size with no read back, the decode a scale on the player's
//! device would start from. Each mode reads the clip's first `FRAMES`
//! frames, timed from the reader's opening.

// -- Std Imports --
use std::time::Instant;

// -- Windows Imports --
use windows::Win32::Media::MediaFoundation::IMFDXGIDeviceManager;

// -- Crate Imports --
use super::gpu::TrialDevice;
use super::reader::{self, Output};
use super::{Clip, VIEW_SIZE, clips, measure, trial_thread};

/// The frames each mode reads: 20 s of a 30 fps clip.
const FRAMES: u32 = 600;

/// Prints, per clip and mode, the size delivered, the frames read and the
/// frames a second.
#[test]
#[ignore = "decodes the clips named by HEXWAY_TRIAL_CLIP_1080 and HEXWAY_TRIAL_CLIP_4K; run by hand"]
fn frames_decode_at_the_view_size() {
    const GATE: &str = "g2";
    let clips = clips(GATE, &["1080", "4k"]);
    if clips.is_empty() {
        return;
    }
    let _thread = trial_thread();
    let device = TrialDevice::new().expect("a hardware D3D11 device");
    for clip in &clips {
        let gpu = Some(&device.manager);
        let modes = [("gpu-scaled", gpu, Some(VIEW_SIZE)), ("cpu-scaled", None, Some(VIEW_SIZE)), ("gpu-full", gpu, None)];
        for (mode, manager, size) in modes {
            let line = match decode(clip, manager, size) {
                Ok((delivered, frames, seconds)) => format!(
                    "mode={mode} asked={} delivered={}x{} frames={frames} fps={:.1}",
                    size.map_or("source".to_owned(), |(width, height)| format!("{width}x{height}")),
                    delivered.0,
                    delivered.1,
                    f64::from(frames) / seconds.max(1e-9)
                ),
                Err(error) => format!("mode={mode} failed=0x{:08X}", error.code().0 as u32),
            };
            measure(GATE, clip.label, &line);
        }
    }
}

/// Decode the first `FRAMES` frames of `clip` at `size`, read back to the
/// CPU when a size is asked: the size delivered, the frames read and the
/// seconds taken.
fn decode(
    clip: &Clip,
    manager: Option<&IMFDXGIDeviceManager>,
    size: Option<(u32, u32)>,
) -> windows::core::Result<((u32, u32), u32, f64)> {
    let begun = Instant::now();
    let (frames_in, _) = reader::open(&clip.path, manager, Output::Frames(size))?;
    let delivered = reader::frame_size(&frames_in)?;
    let mut frames = 0;
    while frames < FRAMES {
        let Some(frame) = reader::next(&frames_in)? else { break };
        if size.is_some() {
            reader::cpu_pixels(&frame.sample, delivered)?;
        }
        frames += 1;
    }
    Ok((delivered, frames, begun.elapsed().as_secs_f64()))
}
