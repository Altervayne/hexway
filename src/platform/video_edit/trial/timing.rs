//! Where an export's frames land in time. The 1080 clip is exported through
//! the editor's own transcode, whole and with a cut, on each encoder the
//! machine has. Both files are then decoded from their start, in order, at
//! a small size, and each output frame is matched against the source frames
//! around the one its time maps back to: the shift of the best match, in
//! frames, says how early or late it shows. Frames too alike to tell apart
//! are not counted. The output's boxes and its first samples, as stored and
//! decoded, are printed beside it. Each output frame must show the source
//! frame its time maps back to: a stream that reorders its frames comes out
//! of the fragmented MP4 sink a frame late, and this test fails on it.

// -- Std Imports --
use std::path::Path;

// -- Crate Imports --
use super::boxes::print_boxes;
use super::gpu::TrialDevice;
use super::likeness::luma;
use super::reader::{self, Output};
use super::{Area, UNITS_PER_MS, clips, measure, trial_thread};
use crate::config::scratch::ScratchDirectory;
use crate::platform::probe_video_encoders;
use crate::platform::video_edit::{ExportFormat, ExportRun, ExportSource, stored_video};

/// The gate the timing lines are printed under.
const GATE: &str = "timing";
/// The size frames are compared at.
const COMPARED: (u32, u32) = (320, 180);
/// The frames either side of the expected one a match is looked for in.
const REACH: i64 = 4;
/// A match counts only when it beats the expected frame, or the expected
/// frame beats the runner-up, by this much mean luma difference.
const MARGIN: f64 = 0.5;
/// The frames whose times are printed, from the start.
const FIRST: usize = 6;
/// The share of counted frames, in percent, that must show their own
/// source frame: a still stretch can make one look like a neighbour.
const OWN_PERCENT: usize = 99;

/// A decoded frame: its time and length, in 100-nanosecond units, and its
/// luma at the compared size.
struct Picture {
    time: i64,
    length: i64,
    luma: Vec<u8>,
}

/// Prints, per encoder and edit, the output's boxes, its first frames'
/// times, and how many frames show the source frame of their time, or one
/// so many frames before or after it.
#[test]
#[ignore = "exports a scratch copy of the clip named by HEXWAY_TRIAL_CLIP_1080; run by hand"]
fn export_frames_show_the_source_frame_of_their_time() {
    let clips = clips(GATE, &["1080"]);
    if clips.is_empty() {
        return;
    }
    let _thread = trial_thread();
    let probe = probe_video_encoders().expect("the encoders are listed");
    let device = TrialDevice::new().expect("a hardware D3D11 device");
    let scratch = ScratchDirectory::new("video_edit_trial_timing");
    for clip in &clips {
        // A line of its own: the harness writes the test's name ahead of the first.
        println!();
        measure(GATE, clip.label, &format!("encoders hardware={} software={}", probe.hardware, probe.software));
        let copy = scratch.path.join("source.mp4");
        std::fs::copy(&clip.path, &copy).expect("a scratch copy of the clip");
        let source = pictures(&device, &copy).expect("the source decodes");
        let facts = ExportSource::open(&copy).expect("the copy opens").facts();
        let span = i64::try_from(facts.duration_ms).unwrap_or(0) * UNITS_PER_MS;
        let bits = stored_video(&copy).expect("the clip's video").bits_per_second().unwrap_or(8e6) as u32;
        let whole = vec![ExportRun { start: 0, end: span, output: 0 }];
        let (cut_from, cut_to) = (span / 5, span * 3 / 10);
        let cut = vec![ExportRun { start: 0, end: cut_from, output: 0 }, ExportRun { start: cut_to, end: span, output: cut_from }];
        for (encoder, hardware) in [("hw", true), ("sw", false)].into_iter().filter(|(_, hardware)| !hardware || probe.hardware) {
            for (edit, runs) in [("whole", &whole), ("cut", &cut)] {
                let output = scratch.path.join(format!("{encoder}-{edit}.mp4"));
                let format = ExportFormat { area: [0, 0, facts.width, facts.height], target_bits: bits, hardware, software_fits: true, sound: false };
                let mut transcode = ExportSource::open(&copy).expect("opens").begin(&output, format, runs.clone(), (&[], &[])).expect("begins");
                while transcode.step().expect("a step").is_some() {}
                transcode.finish().expect("finishes");
                print_boxes(encoder, &output);
                stored_times(encoder, edit, &output);
                let written = pictures(&device, &output).expect("the output decodes");
                let firsts: Vec<String> = written.iter().take(FIRST).map(|picture| (picture.time / UNITS_PER_MS).to_string()).collect();
                measure(GATE, encoder, &format!("edit={edit} decoded_first_ms={}", firsts.join(",")));
                let (line, counted, own) = shifts(&source, &written, runs);
                measure(GATE, encoder, &format!("edit={edit} {line}"));
                assert!(counted > 0 && own * 100 >= counted * OWN_PERCENT, "{encoder} {edit}: {own} of {counted} frames show their own source frame");
            }
        }
    }
}

/// Prints the first samples' times of the file at `path` as stored.
fn stored_times(label: &str, edit: &str, path: &Path) {
    let Ok((samples, _)) = reader::open(path, None, Output::Compressed) else {
        return;
    };
    let mut times = Vec::new();
    while times.len() < FIRST {
        let Ok(Some(frame)) = reader::next(&samples) else { break };
        times.push(format!("{}{}", frame.time / UNITS_PER_MS, if reader::is_keyframe(&frame.sample) { "k" } else { "" }));
    }
    measure(GATE, label, &format!("edit={edit} stored_first_ms={}", times.join(",")));
}

/// Every frame of the file at `path`, decoded in order.
fn pictures(device: &TrialDevice, path: &Path) -> windows::core::Result<Vec<Picture>> {
    let (frames, _) = reader::open(path, Some(&device.manager), Output::Frames(Some(COMPARED)))?;
    let size = reader::frame_size(&frames)?;
    let mut found = Vec::new();
    while let Some(frame) = reader::next(&frames)? {
        let plane = luma(&reader::cpu_pixels(&frame.sample, size)?, size.0, Area::whole(size));
        let luma = plane.into_iter().map(|value| value.round() as u8).collect();
        found.push(Picture { time: frame.time, length: frame.duration.max(1), luma });
    }
    Ok(found)
}

/// `counted=... shift_-4=... ... shift_4=... first_shifted=...`: each
/// output frame against the source frames near the one its time maps back
/// to through `runs`; with the frames counted and those that show their own.
fn shifts(source: &[Picture], written: &[Picture], runs: &[ExportRun]) -> (String, usize, usize) {
    let mut counts = [0usize; (2 * REACH + 1) as usize];
    let mut shifted = Vec::new();
    for picture in written {
        let middle = picture.time + picture.length / 2;
        let Some(run) = runs.iter().find(|run| run.output <= middle && middle < run.output + run.end - run.start) else { continue };
        let at = run.start + middle - run.output;
        let Some(expected) = source.iter().position(|frame| frame.time <= at && at < frame.time + frame.length) else { continue };
        let mut scored: Vec<(i64, f64)> = (-REACH..=REACH)
            .filter_map(|shift| source.get(usize::try_from(expected as i64 + shift).ok()?).map(|frame| (shift, difference(&frame.luma, &picture.luma))))
            .collect();
        scored.sort_by(|one, other| one.1.total_cmp(&other.1));
        let at_expected = scored.iter().find(|(shift, _)| *shift == 0).map_or(f64::INFINITY, |found| found.1);
        let (best, runner_up) = (scored[0], scored.get(1).map_or(f64::INFINITY, |found| found.1));
        let telling = if best.0 == 0 { runner_up - best.1 > MARGIN } else { at_expected - best.1 > MARGIN };
        if !telling {
            continue;
        }
        counts[(best.0 + REACH) as usize] += 1;
        if best.0 != 0 && shifted.len() < 8 {
            shifted.push(format!("{}ms:{}", picture.time / UNITS_PER_MS, best.0));
        }
    }
    let columns: Vec<String> = counts.iter().enumerate().map(|(index, count)| format!("shift_{}={count}", index as i64 - REACH)).collect();
    let counted = counts.iter().sum::<usize>();
    (format!("counted={counted} {} first_shifted={}", columns.join(" "), shifted.join(",")), counted, counts[REACH as usize])
}

/// The mean absolute difference of two luma planes.
fn difference(one: &[u8], other: &[u8]) -> f64 {
    let total: u64 = one.iter().zip(other).map(|(a, b)| u64::from(a.abs_diff(*b))).sum();
    total as f64 / one.len().max(1) as f64
}
