//! The export worker end to end. A source that does not open fails and
//! leaves nothing behind. By hand, a real recording named by
//! `HEXWAY_TRIAL_CLIP_1080` is exported with two cuts, a crop and a text
//! span across the first cut, on each encoder the machine has, into a
//! scratch folder: the output must last the plan's length to the frame, its
//! video must spend no more than its area's share of the source's bits
//! with a tenth to spare, and the text must show over a frame inside its
//! span and not over one outside it. One line is printed per encoder.
//!
//! ```text
//! $env:HEXWAY_TRIAL_CLIP_1080='C:\clips\1080.mp4'; cargo test --release an_export_with_two_cuts -- --ignored --nocapture --test-threads=1
//! ```

// -- Std Imports --
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::export_worker::{ExportFailure, ExportJob, ExportOutcome, ExportRequest, ExportShared, Exported, export};
use super::output::{OutputFailure, OutputTo};
use crate::config::scratch::ScratchDirectory;
use crate::platform::{ComApartment, ExportSource, SoundSource, VideoSource, WorkerPoster, probe_video_encoders, start_media, stored_video};
use crate::screen_tools::{Document, MarkKind, Pixel, StillRect, TimeSpan, VirtualRect};

/// The text's ink: far from any screen's colours.
const INK: Pixel = Pixel { red: 255, green: 0, blue: 255 };
/// Media Foundation's time unit, 100 nanoseconds, in a millisecond.
const UNITS_PER_MS: i64 = 10_000;

#[test]
fn a_source_that_does_not_open_fails_and_leaves_no_partial() {
    let scratch = ScratchDirectory::new("export_worker_missing_source");
    let document = Document::new_video(640, 360, 2000).expect("a video document");
    let job = ExportJob::start(request(&scratch.path.join("missing.mp4"), keep_both(&scratch), &document), WorkerPoster::nowhere()).expect("the worker starts");
    let outcome = outcome_of(&job);
    assert!(matches!(outcome, ExportOutcome::Failed(ExportFailure::Video(_))), "{outcome:?}");
    assert_eq!(names(&scratch.path), Vec::<String>::new(), "nothing is written");
    assert_eq!((job.take_outcome(), job.percent()), (None, 0), "the outcome is taken once, and nothing was written");
    let gone = OutputTo::KeepBoth { folder: scratch.path.join("gone"), stem: "out".to_owned() };
    let refused = outcome_of(&ExportJob::start(request(&scratch.path.join("missing.mp4"), gone, &document), WorkerPoster::nowhere()).expect("starts"));
    assert_eq!(refused, ExportOutcome::Failed(ExportFailure::Output(OutputFailure::NoFolder)));
}

/// An export of `document` over the recording at `source`, sent `to`.
pub(super) fn request(source: &Path, to: OutputTo, document: &Document) -> ExportRequest {
    ExportRequest { source: source.to_owned(), to, state: document.state().clone(), scale: 1.0, release: None, entry: None }
}

/// Keep both beside the recordings in `scratch`.
pub(super) fn keep_both(scratch: &ScratchDirectory) -> OutputTo {
    OutputTo::KeepBoth { folder: scratch.path.clone(), stem: "out (edited)".to_owned() }
}

/// What `job` came to, once it ended.
pub(super) fn outcome_of(job: &ExportJob) -> ExportOutcome {
    let deadline = Instant::now() + Duration::from_secs(120);
    loop {
        if let Some(outcome) = job.take_outcome() {
            return outcome;
        }
        assert!(Instant::now() < deadline, "the export ends");
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// The names in `folder`, sorted.
pub(super) fn names(folder: &Path) -> Vec<String> {
    let mut found: Vec<String> =
        std::fs::read_dir(folder).expect("read").map(|entry| entry.expect("entry").file_name().to_string_lossy().into_owned()).collect();
    found.sort();
    found
}

#[test]
#[ignore = "exports the clip named by HEXWAY_TRIAL_CLIP_1080; run by hand"]
fn an_export_with_two_cuts_a_crop_and_a_text_span_keeps_its_length_and_size() {
    let Some(clip) = std::env::var_os("HEXWAY_TRIAL_CLIP_1080").map(PathBuf::from).filter(|path| path.is_file()) else {
        println!("export skipped: HEXWAY_TRIAL_CLIP_1080 names no file");
        return;
    };
    let _apartment = ComApartment::enter_multithreaded();
    let media = start_media().expect("Media Foundation starts");
    let probe = probe_video_encoders().expect("the encoders are listed");
    // A line of its own: the harness writes the test's name ahead of the first.
    println!("\nexport encoders hardware={} software={}", probe.hardware, probe.software);
    let scratch = ScratchDirectory::new("export_worker_by_hand");
    let facts = ExportSource::open(&clip).expect("the clip opens on the GPU").facts();
    let (document, text_span) = edited(facts.width, facts.height, facts.duration_ms);
    let kept = document.kept().expect("a video").clone();
    let source_rate = stored_video(&clip).expect("the clip's video").bits_per_second().expect("a rate");
    for (name, hardware) in [("hw", true), ("sw", false)].into_iter().filter(|(_, hardware)| !hardware || probe.hardware) {
        let partial = scratch.path.join(format!("{name}.hexsnap-export"));
        let asked = request(&clip, keep_both(&scratch), &document);
        let begun = Instant::now();
        let written = export(&asked, &partial, (&ExportShared::default(), WorkerPoster::nowhere()), hardware, &mut false);
        let Exported { duration_ms, width, height, .. } = written.expect("the export is written").expect("not cancelled");
        let stored = stored_video(&partial).expect("the output's video");
        let expected = duration_ms as i64 * UNITS_PER_MS;
        let frame = 333_333;
        let area_share = f64::from(width * height) / f64::from(facts.width * facts.height);
        let over_area = stored.bits_per_second().expect("a rate") / (source_rate * area_share);
        let sound_ms = sound_length(&partial).map_or("none".to_owned(), |ms| ms.to_string());
        let (inside, outside) = (text_shows(&partial, (width, height), output_ms(&kept, text_span.0 + 200)), text_shows(&partial, (width, height), 200));
        println!(
            "export {name} out={width}x{height} seconds={:.1} expected_ms={duration_ms} span_ms={} frames={} sound_ms={sound_ms} ratio_over_area={over_area:.3} text_inside={inside} text_outside={outside}",
            begun.elapsed().as_secs_f64(),
            stored.span / UNITS_PER_MS,
            stored.frames,
        );
        assert!((stored.span - expected).abs() < frame / 2, "the length to the frame: {} against {expected}", stored.span);
        assert!(over_area <= 1.10, "within the area's share and a tenth: {over_area:.3}");
        assert!(inside && !outside, "the text shows inside its span only");
    }
    drop(media);
}

/// A document over a video `width` by `height` lasting `duration_ms`: two
/// cuts, a crop of the middle three quarters, and a text mark showing from
/// a tenth of the way in to past the first cut; the text's span comes back.
pub(super) fn edited(width: u32, height: u32, duration_ms: u64) -> (Document, (u64, u64)) {
    let mut document = Document::new_video(width, height, duration_ms).expect("a video document");
    let at = |share: u64| duration_ms * share / 100;
    document.cut(at(20), at(30)).expect("the first cut");
    document.cut(at(60), at(65)).expect("the second cut");
    let (left, top) = ((width / 8) as i32, (height / 8) as i32);
    let crop = VirtualRect { left, top, right: left + (width * 3 / 4) as i32, bottom: top + (height * 3 / 4) as i32 };
    document.set_crop(Some(crop)).expect("a crop");
    let bounds = StillRect { left: left as f32 + 40.0, top: top as f32 + 40.0, right: left as f32 + 400.0, bottom: top as f32 + 120.0 };
    let text = MarkKind::Text { bounds, text: "Exported".to_owned(), plate: true, wrap: None };
    let span = (at(10), at(35));
    document.add_with_span(text, INK, 32.0, TimeSpan::new(span.0, span.1, duration_ms)).expect("the text");
    (document, span)
}

/// Where `source_ms` lands on the output of `kept`.
fn output_ms(kept: &Arc<crate::screen_tools::KeptRanges>, source_ms: u64) -> u64 {
    kept.to_output(source_ms).expect("a kept moment")
}

/// Whether the output's frame at `ms` shows the text's plate: the pixel just
/// inside its top-left corner, 40 pixels in from the crop's, near its ink.
fn text_shows(output: &Path, size: (u32, u32), ms: u64) -> bool {
    let mut video = VideoSource::open(output, Some(size)).expect("the output opens");
    video.seek(ms, true).expect("a seek");
    let pixels = video.next_frame().expect("a frame").expect("a frame there").pixels().expect("its pixels");
    let start = ((48 * pixels.width() + 380) * 4) as usize;
    let [blue, green, red] = [pixels.bytes()[start], pixels.bytes()[start + 1], pixels.bytes()[start + 2]];
    red > 200 && blue > 200 && green < 60
}

/// How long the output's sound lasts, in milliseconds; none without it.
fn sound_length(output: &Path) -> Option<u64> {
    let mut sound = SoundSource::open(output).ok()?;
    let (mut samples, mut frames) = (Vec::new(), 0u64);
    while !sound.ended() {
        samples.clear();
        sound.read(&mut samples).ok()?;
        frames += samples.len() as u64 / 2;
    }
    Some(frames / 48)
}
