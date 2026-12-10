//! Hides over an export, by hand. A scratch copy of the recording named by
//! `HEXWAY_TRIAL_CLIP_1080` is exported with the two cuts, the crop and the
//! text span of the export's own by-hand test, plus a solid hide and a
//! mosaic hide over the middle of the picture, the mosaic's span across the
//! first cut, on each encoder the machine has. The output must last the
//! plan's length to the frame and spend no more than its area's share of
//! the source's bits with a tenth to spare. Inside each hide's span the
//! region must be black, or the mosaic of that frame's own source pixels and
//! not the source; outside it, nearer the source than the source hidden.
//! Each output frame is held to the source frame within a frame it shows.
//! One line is printed per encoder: each difference is the mean per channel
//! over the region, inside the span against the hide then the source, and
//! outside it against the source then the source hidden.
//!
//! ```text
//! $env:HEXWAY_TRIAL_CLIP_1080='F:\clips\1080.mp4'; cargo test --release hides_over_an_export -- --ignored --nocapture --test-threads=1
//! ```

// -- Std Imports --
use std::path::{Path, PathBuf};

// -- Crate Imports --
use super::export_tests::{edited, keep_both, request};
use super::export_worker::{ExportShared, Exported, export};
use crate::config::scratch::ScratchDirectory;
use crate::platform::{ComApartment, ExportMosaic, ExportSource, VideoSource, WorkerPoster, probe_video_encoders, start_media, stored_video};
use crate::screen_tools::{Document, ExportPlan, MarkKind, Pixel, StillRect, TimeSpan};

/// Media Foundation's time unit, 100 nanoseconds, in a millisecond.
const UNITS_PER_MS: i64 = 10_000;
/// The mosaic's cell size.
const BLOCK: u32 = 12;
/// The most a channel may differ on average, re-encoded, from what it
/// should show.
const CLOSE: f64 = 8.0;
/// The source frames an output frame is matched against, from its moment:
/// the frame showing it and one either side.
const NEAR_MS: [i64; 3] = [-33, 0, 33];

#[test]
#[ignore = "exports a scratch copy of the clip named by HEXWAY_TRIAL_CLIP_1080; run by hand"]
fn hides_over_an_export_cover_their_spans_and_leave_the_length_and_size() {
    let Some(clip) = std::env::var_os("HEXWAY_TRIAL_CLIP_1080").map(PathBuf::from).filter(|path| path.is_file()) else {
        println!("export skipped: HEXWAY_TRIAL_CLIP_1080 names no file");
        return;
    };
    let _apartment = ComApartment::enter_multithreaded();
    let media = start_media().expect("Media Foundation starts");
    let probe = probe_video_encoders().expect("the encoders are listed");
    // A line of its own: the harness writes the test's name ahead of the first.
    println!("\nhides encoders hardware={} software={}", probe.hardware, probe.software);
    let scratch = ScratchDirectory::new("hide_export_by_hand");
    let copy = scratch.path.join("source.mp4");
    std::fs::copy(&clip, &copy).expect("a scratch copy of the clip");
    let facts = ExportSource::open(&copy).expect("the copy opens on the GPU").facts();
    let (document, regions) = hidden(facts.width, facts.height, facts.duration_ms);
    let kept = document.kept().expect("a video").clone();
    let source_rate = stored_video(&copy).expect("the clip's video").bits_per_second().expect("a rate");
    let plan = ExportPlan::new(&kept, (facts.width, facts.height), document.crop(), 1, &[]).expect("a plan");
    for (name, hardware) in [("hw", true), ("sw", false)].into_iter().filter(|(_, hardware)| !hardware || probe.hardware) {
        let partial = scratch.path.join(format!("{name}.hexsnap-export"));
        let written = export(&request(&copy, keep_both(&scratch), &document), &partial, (&ExportShared::default(), WorkerPoster::nowhere()), hardware, &mut false);
        let Exported { duration_ms, width, height, .. } = written.expect("the export is written").expect("not cancelled");
        let stored = stored_video(&partial).expect("the output's video");
        let area_share = f64::from(width * height) / f64::from(facts.width * facts.height);
        let over_area = stored.bits_per_second().expect("a rate") / (source_rate * area_share);
        let frames = Frames { source: &copy, output: &partial, picture: (facts.width, facts.height), output_size: (width, height), plan: &plan };
        let solid = frames.region(regions.solid, None);
        let mosaic = frames.region(regions.mosaic, Some(BLOCK));
        println!(
            "hides {name} out={width}x{height} expected_ms={duration_ms} span_ms={} frames={} ratio_over_area={over_area:.3} solid_in={:.1}/{:.1} solid_out={:.1}/{:.1} mosaic_in={:.1}/{:.1} mosaic_out={:.1}/{:.1}",
            stored.span / UNITS_PER_MS,
            stored.frames,
            solid.inside_to_wanted,
            solid.inside_to_source,
            solid.outside_to_source,
            solid.outside_to_hidden,
            mosaic.inside_to_wanted,
            mosaic.inside_to_source,
            mosaic.outside_to_source,
            mosaic.outside_to_hidden,
        );
        assert!((stored.span - duration_ms as i64 * UNITS_PER_MS).abs() < 333_333 / 2, "the length to the frame");
        assert!(over_area <= 1.10, "within the area's share and a tenth: {over_area:.3}");
        for (what, found) in [("solid", solid), ("mosaic", mosaic)] {
            assert!(found.inside_to_wanted < CLOSE && found.inside_to_source > found.inside_to_wanted + 1.0, "{what} covers its region inside its span");
            assert!(found.outside_to_source + 1.0 < found.outside_to_hidden, "{what} leaves the source outside its span");
        }
    }
    drop(media);
}

/// A hide's region and the moments of the source inside and outside its
/// span, in milliseconds.
#[derive(Clone, Copy)]
struct Region {
    area: [u32; 4],
    inside_ms: u64,
    outside_ms: u64,
}

/// Where the hides lie.
struct Regions {
    solid: Region,
    mosaic: Region,
}

/// The export's by-hand document with a solid hide right of its text and a
/// mosaic hide under it, both inside the crop, drawn after the text.
fn hidden(width: u32, height: u32, duration_ms: u64) -> (Document, Regions) {
    let (mut document, _) = edited(width, height, duration_ms);
    let crop = document.crop().expect("a crop");
    let (left, top) = (crop.left as u32, crop.top as u32);
    // Mid-frame: 100 ms is three ticks, and 50 ms in lies inside the second.
    let at = |share: u64| duration_ms * share / 100 / 100 * 100 + 50;
    let black = Pixel { red: 0, green: 0, blue: 0 };
    let mut add = |kind: MarkKind, from: u64, to: u64| document.add_with_span(kind, black, 1.0, TimeSpan::new(from, to, duration_ms)).expect("a hide");
    let solid = [left + 460, top + 40, 300, 200];
    let mosaic = [left + 200, top + 300, 800, 400];
    let bounds = |[left, top, width, height]: [u32; 4]| StillRect { left: left as f32, top: top as f32, right: (left + width) as f32, bottom: (top + height) as f32 };
    add(MarkKind::Solid { bounds: bounds(solid) }, at(40), at(55));
    add(MarkKind::Mosaic { bounds: bounds(mosaic), block: BLOCK }, at(5), at(50));
    let regions = Regions {
        solid: Region { area: solid, inside_ms: at(45), outside_ms: at(70) },
        mosaic: Region { area: mosaic, inside_ms: at(15), outside_ms: at(57) },
    };
    (document, regions)
}

/// How a region of the output compares: on average per channel, inside the
/// span against what the hide should show and against the source, and
/// outside it against the source and against the source hidden.
#[derive(Clone, Copy)]
struct Compared {
    inside_to_wanted: f64,
    inside_to_source: f64,
    outside_to_source: f64,
    outside_to_hidden: f64,
}

/// The source and an export of it, with its plan.
struct Frames<'a> {
    source: &'a Path,
    output: &'a Path,
    picture: (u32, u32),
    output_size: (u32, u32),
    plan: &'a ExportPlan,
}

impl Frames<'_> {
    /// `region` compared, a mosaic of `block` or else black, each output
    /// frame against the source frame near its moment that it shows.
    fn region(&self, region: Region, block: Option<u32>) -> Compared {
        let output = self.output_frame(region.inside_ms);
        let (inside_to_wanted, source) =
            self.nearest(region.inside_ms, |source| self.difference(&output, &self.hidden(source.to_vec(), region, block), region.area));
        let inside_to_source = self.difference(&output, &source, region.area);
        let output = self.output_frame(region.outside_ms);
        let (outside_to_source, source) = self.nearest(region.outside_ms, |source| self.difference(&output, source, region.area));
        let outside_to_hidden = self.difference(&output, &self.hidden(source, region, block), region.area);
        Compared { inside_to_wanted, inside_to_source, outside_to_source, outside_to_hidden }
    }

    /// The least `measure` of the source's frames within `NEAR_MS` of `ms`,
    /// and that frame.
    fn nearest(&self, ms: u64, measure: impl Fn(&[u8]) -> f64) -> (f64, Vec<u8>) {
        let frames = NEAR_MS.into_iter().map(|shift| self.source_frame(ms.saturating_add_signed(shift)));
        frames.map(|frame| (measure(&frame), frame)).min_by(|one, other| one.0.total_cmp(&other.0)).expect("a frame")
    }

    /// `picture` with `region` hidden, as a mosaic of `block` or else black.
    fn hidden(&self, mut picture: Vec<u8>, region: Region, block: Option<u32>) -> Vec<u8> {
        match block {
            Some(block) => {
                let mosaic = ExportMosaic { start: 0, end: 1, area: region.area, block };
                mosaic.pixelate(&mut picture, self.picture.0 as usize * 4, [0, 0, self.picture.0, self.picture.1]);
            }
            None => picture.chunks_exact_mut(4).for_each(|pixel| pixel.copy_from_slice(&[0, 0, 0, 255])),
        }
        picture
    }

    /// The mean per-channel difference over `area` of the picture between
    /// `output`, cropped, and `picture`, whole.
    fn difference(&self, output: &[u8], picture: &[u8], [left, top, width, height]: [u32; 4]) -> f64 {
        let [crop_left, crop_top, ..] = self.plan.area;
        let mut total = 0u64;
        for y in top..top + height {
            for x in left..left + width {
                let from = ((y * self.picture.0 + x) * 4) as usize;
                let to = (((y - crop_top) * self.output_size.0 + x - crop_left) * 4) as usize;
                total += (0..3).map(|channel| u64::from(output[to + channel].abs_diff(picture[from + channel]))).sum::<u64>();
            }
        }
        total as f64 / (f64::from(width * height) * 3.0)
    }

    /// The source's frame showing `ms`, whole.
    fn source_frame(&self, ms: u64) -> Vec<u8> {
        frame_at(self.source, self.picture, ms)
    }

    /// The output's frame showing what the source shows at `ms`.
    fn output_frame(&self, ms: u64) -> Vec<u8> {
        let at = ms as i64 * UNITS_PER_MS;
        let (start, _, output) = self.plan.timed_runs().into_iter().find(|(start, end, _)| *start <= at && at < *end).expect("a kept moment");
        frame_at(self.output, self.output_size, ((output + at - start) / UNITS_PER_MS) as u64)
    }
}

/// The pixels of the frame of the video at `path` showing `ms`, `size` large.
fn frame_at(path: &Path, size: (u32, u32), ms: u64) -> Vec<u8> {
    let mut video = VideoSource::open(path, Some(size)).expect("the video opens");
    video.seek(ms, true).expect("a seek");
    let pixels = video.next_frame().expect("a frame").expect("a frame there").pixels().expect("its pixels");
    assert_eq!((pixels.width(), pixels.height()), size, "decoded at its own size");
    pixels.bytes().to_vec()
}
