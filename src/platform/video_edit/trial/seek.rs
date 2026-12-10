//! Seeking, as a preview does it, and where the keyframes fall. A seek
//! moves the reader to a point; the first frame it gives says where it
//! landed (on a keyframe at or before the point, or not), and frames are
//! decoded forward to the one showing the point, read back as CPU pixels at
//! the view's size. Both are timed, on the GPU decoder and the CPU one, over
//! the same 50 points on every run. The keyframe spacing is read from the
//! stream as stored.
//!
//! Each point is sought two ways: at the point itself, and at the stored
//! keyframe at or before it. Media Foundation's fragmented-MP4 source ends
//! the stream on some seeks between keyframes in a file's later part, while
//! a seek to a keyframe's own time lands there; the lines show both.

// -- Std Imports --
use std::time::Instant;

// -- Windows Imports --
use windows::Win32::Media::MediaFoundation::IMFDXGIDeviceManager;

// -- Crate Imports --
use super::export::stored_video;
use super::gpu::TrialDevice;
use super::reader::{self, Output};
use super::{Clip, UNITS_PER_MS, VIEW_SIZE, clips, measure, percentile, spread_points, trial_thread};
use crate::platform::video_edit::keyframes::keyframe_at_or_before;

const POINTS: usize = 50;
/// The gate the seek lines are printed under.
const GATE: &str = "g1";

/// Prints, per clip and decoder, a line per point (where it landed and the
/// time to the first and to the exact frame), then a summary with the
/// exact frame's p50 and p95. A clip that cannot seek prints the refusal.
#[test]
#[ignore = "seeks in the clips named by the HEXWAY_TRIAL variables; run by hand"]
fn seeks_land_on_a_keyframe_and_reach_the_exact_frame() {
    let clips = clips(GATE, &["1080", "4k", "partial"]);
    if clips.is_empty() {
        return;
    }
    let _thread = trial_thread();
    let device = TrialDevice::new().expect("a hardware D3D11 device");
    for clip in &clips {
        for (mode, manager) in [("gpu", Some(&device.manager)), ("cpu", None)] {
            for at_keyframe in [false, true] {
                if let Err(error) = seek_clip(clip, (mode, manager), at_keyframe) {
                    measure(GATE, clip.label, &format!("mode={mode} failed=0x{:08X}", error.code().0 as u32));
                }
            }
        }
    }
}

/// The time a seek for `target` asks for: the target itself, or the last
/// of `keyframes` (in ascending order) at or before it, else the first.
fn seek_time(target: i64, keyframes: &[i64], at_keyframe: bool) -> i64 {
    if !at_keyframe {
        return target;
    }
    keyframe_at_or_before(keyframes, target).unwrap_or(target)
}

/// Seeks `clip` at the 50 points on one decoder, at each point or at the
/// stored keyframe at or before it; a line per point and a summary.
pub(super) fn seek_clip(
    clip: &Clip,
    (mode, manager): (&str, Option<&IMFDXGIDeviceManager>),
    at_keyframe: bool,
) -> windows::core::Result<()> {
    let stored = stored_video(&clip.path)?;
    let (frames_in, _) = reader::open(&clip.path, manager, Output::Frames(Some(VIEW_SIZE)))?;
    let size = reader::frame_size(&frames_in)?;
    let span_ms = (stored.span / UNITS_PER_MS).max(0) as u64;
    let seek_to = if at_keyframe { "keyframe" } else { "target" };
    let mode = format!("{mode} seek_to={seek_to}");
    let (mut firsts, mut exacts) = (Vec::new(), Vec::new());
    let (mut before, mut on_keyframe, mut ended) = (0, 0, 0);
    for (index, point) in spread_points(POINTS, span_ms.saturating_sub(1000)).into_iter().enumerate() {
        let target = point as i64 * UNITS_PER_MS;
        let begun = Instant::now();
        if let Err(error) = reader::seek(&frames_in, seek_time(target, &stored.keyframes, at_keyframe)) {
            measure(GATE, clip.label, &format!("mode={mode} point={index} target_ms={point} seek=refused hresult=0x{:08X}", error.code().0 as u32));
            return Ok(());
        }
        let Some(mut frame) = reader::next(&frames_in)? else {
            measure(GATE, clip.label, &format!("mode={mode} point={index} target_ms={point} landed=end"));
            ended += 1;
            continue;
        };
        let first_ms = begun.elapsed().as_secs_f64() * 1000.0;
        let landed = frame.time;
        let mut decoded = 1;
        while frame.time + frame.duration.max(stored.frame_length()) <= target {
            let Some(later) = reader::next(&frames_in)? else { break };
            (frame, decoded) = (later, decoded + 1);
        }
        let pixels = reader::cpu_pixels(&frame.sample, size)?;
        let exact_ms = begun.elapsed().as_secs_f64() * 1000.0;
        let keyframe = stored.keyframes.contains(&landed);
        before += usize::from(landed <= target);
        on_keyframe += usize::from(keyframe);
        firsts.push(first_ms);
        exacts.push(exact_ms);
        measure(
            GATE,
            clip.label,
            &format!(
                "mode={mode} point={index} target_ms={point} landed_ms={} on_keyframe={keyframe} shown_ms={} decoded={decoded} \
                 first_ms={first_ms:.1} exact_ms={exact_ms:.1} bytes={}",
                landed / UNITS_PER_MS,
                frame.time / UNITS_PER_MS,
                pixels.len()
            ),
        );
    }
    for times in [&mut firsts, &mut exacts] {
        times.sort_by(f64::total_cmp);
    }
    measure(
        GATE,
        clip.label,
        &format!(
            "mode={mode} summary points={} ended={ended} at_or_before={before} on_keyframe={on_keyframe} size={}x{} \
             first_p50_ms={:.1} exact_p50_ms={:.1} exact_p95_ms={:.1} exact_max_ms={:.1}",
            exacts.len(),
            size.0,
            size.1,
            percentile(&firsts, 50),
            percentile(&exacts, 50),
            percentile(&exacts, 95),
            exacts.last().copied().unwrap_or(0.0)
        ),
    );
    Ok(())
}

/// Prints, per clip, how many keyframes it has and their spacing: least,
/// median and most, in milliseconds and in frames.
#[test]
#[ignore = "reads the clips named by HEXWAY_TRIAL_CLIP_1080 and HEXWAY_TRIAL_CLIP_4K; run by hand"]
fn keyframes_are_this_far_apart() {
    const SPACING_GATE: &str = "g3";
    let clips = clips(SPACING_GATE, &["1080", "4k"]);
    if clips.is_empty() {
        return;
    }
    let _thread = trial_thread();
    for clip in &clips {
        let stored = stored_video(&clip.path).expect("the clip's video stream");
        let mut spacing: Vec<f64> =
            stored.keyframes.windows(2).map(|pair| (pair[1] - pair[0]) as f64 / UNITS_PER_MS as f64).collect();
        spacing.sort_by(f64::total_cmp);
        let frame_ms = stored.frame_length() as f64 / UNITS_PER_MS as f64;
        let median = percentile(&spacing, 50);
        measure(
            SPACING_GATE,
            clip.label,
            &format!(
                "keyframes={} frames={} spacing_min_ms={:.0} spacing_median_ms={median:.0} spacing_max_ms={:.0} \
                 spacing_median_frames={:.0}",
                stored.keyframes.len(),
                stored.frames,
                spacing.first().copied().unwrap_or(0.0),
                spacing.last().copied().unwrap_or(0.0),
                median / frame_ms.max(1e-9)
            ),
        );
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::seek_time;

    #[test]
    fn a_keyframe_seek_asks_for_the_last_keyframe_at_or_before_the_target() {
        let keyframes = [0, 10, 20, 30];
        assert_eq!(seek_time(25, &keyframes, true), 20);
        assert_eq!(seek_time(20, &keyframes, true), 20, "a target on a keyframe asks for it");
        assert_eq!(seek_time(99, &keyframes, true), 30);
        assert_eq!(seek_time(25, &keyframes, false), 25, "a target seek asks for the target");
    }

    #[test]
    fn a_target_before_every_keyframe_asks_for_the_first() {
        assert_eq!(seek_time(5, &[10, 20], true), 10);
        assert_eq!(seek_time(5, &[], true), 5, "no keyframe known: the target");
    }
}
