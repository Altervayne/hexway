//! The video source: a frame's length from its rate, and, by hand on real
//! recordings, that the file's index names the keyframes its samples do and
//! that seeks land where they should.

// -- Std Imports --
use std::fs::File;
use std::path::PathBuf;
use std::time::Instant;

// -- Crate Imports --
use super::keyframes::{indexed_keyframes, seek_point};
use super::reader::{self, Output};
use super::source::{VideoSource, frame_length};
use super::sound_source::SoundSource;
use super::start_media;
use crate::platform::ComApartment;

#[test]
fn a_frame_lasts_one_period_of_its_rate() {
    assert_eq!(frame_length((30, 1)), 333_333);
    assert_eq!(frame_length((30_000, 1001)), 333_666);
    assert_eq!(frame_length((0, 1)), 333_333, "no rate: 30 a second");
}

#[test]
fn an_exact_seek_to_a_tick_s_millisecond_shows_that_tick_s_frame_and_one_a_millisecond_before_the_frame_before() {
    // The recorder's grid: tick `t` starts at t * 10^7 / 30, cut to the
    // 100 ns, and the editor names it by its millisecond, cut the same way.
    // An exact seek passes over the frames ending at or before its point.
    let start = |tick: i64| tick * 10_000_000 / 30;
    let shown = |ms: u64| (0..400).find(|&tick| start(tick + 1) > seek_point(ms)).expect("a frame");
    for tick in 1..300 {
        let ms = (start(tick) / 10_000) as u64;
        assert_eq!(shown(ms), tick, "{ms} ms is tick {tick}");
        assert_eq!(shown(ms - 1), tick - 1, "{} ms is still tick {}", ms - 1, tick - 1);
    }
}

/// The keyframes of the file at `path`, as a read of its samples finds them.
fn scanned_keyframes(path: &std::path::Path) -> Vec<i64> {
    let (samples, _) = reader::open(path, None, Output::Compressed).expect("the clip's samples");
    let mut keyframes = Vec::new();
    while let Some(frame) = reader::next(&samples).expect("a sample") {
        if reader::is_keyframe(&frame.sample) {
            keyframes.push(frame.time);
        }
    }
    keyframes
}

/// By hand, for the clips `HEXWAY_TRIAL_CLIP_1080` and `HEXWAY_TRIAL_PARTIAL`
/// name: the index against a read of the samples, then 50 exact and 50
/// keyframe seeks spread over the clip, a sound seek at each tenth, and a
/// GPU frame's texture. One line per clip and per check.
#[test]
#[ignore = "reads the clips named by HEXWAY_TRIAL_CLIP_1080 and HEXWAY_TRIAL_PARTIAL; run by hand"]
fn a_recording_seeks_to_its_stored_keyframes_and_lands_on_the_frame_asked() {
    let _apartment = ComApartment::enter_multithreaded();
    let _media = start_media().expect("Media Foundation starts");
    for variable in ["HEXWAY_TRIAL_CLIP_1080", "HEXWAY_TRIAL_PARTIAL"] {
        let Some(path) = std::env::var_os(variable).map(PathBuf::from).filter(|path| path.is_file()) else {
            println!("source {variable} skipped=no-file");
            continue;
        };
        let indexed = indexed_keyframes(&mut File::open(&path).expect("the clip opens")).expect("the clip reads");
        let scanned = scanned_keyframes(&path);
        println!("source {variable} indexed={:?} scanned={}", indexed.as_ref().map(Vec::len), scanned.len());
        if let Some(indexed) = &indexed {
            let only_scanned: Vec<i64> = scanned.iter().filter(|time| !indexed.contains(time)).copied().collect();
            println!("source {variable} keyframes_not_indexed_100ns={only_scanned:?}");
            assert!(indexed.iter().all(|time| scanned.contains(time)), "every indexed time is a keyframe the samples have");
        }
        let begun = Instant::now();
        let mut source = VideoSource::open(&path, Some((960, 540))).expect("the clip opens for decoding");
        let facts = source.facts();
        println!("source {variable} open_ms={} facts={facts:?}", begun.elapsed().as_millis());
        let span = facts.duration_ms.saturating_sub(100).max(1);
        let (mut slowest, mut total) = (0f64, 0f64);
        for index in 0..50u64 {
            let target = index * 7919 % span;
            let begun = Instant::now();
            source.seek(target, true).expect("an exact seek");
            let frame = source.next_frame().expect("a frame").expect("a frame at the point, not the end");
            let took = begun.elapsed().as_secs_f64() * 1000.0;
            (slowest, total) = (slowest.max(took), total + took);
            let shown = frame.time_ms() < target as f64 + 1.0 && target as f64 <= frame.time_ms() + frame.length_ms() + 0.5;
            assert!(shown, "{target} ms shows {} ms", frame.time_ms());
            source.seek(target, false).expect("a keyframe seek");
            let keyframe = source.next_frame().expect("a frame").expect("a keyframe");
            let stored = scanned.iter().any(|&time| (time as f64 / 10_000.0 - keyframe.time_ms()).abs() < 0.01);
            assert!(stored && keyframe.time_ms() < target as f64 + 1.0, "{target} ms lands on {} ms", keyframe.time_ms());
        }
        println!(
            "source {variable} seeks=100 exact_mean_ms={:.1} exact_max_ms={slowest:.1} reopened={}",
            total / 50.0,
            source.reopened()
        );
        let pixels = source.next_frame().expect("a frame").expect("a frame").pixels().expect("its pixels");
        println!("source {variable} pixels={}x{}", pixels.width(), pixels.height());
        if facts.has_sound {
            let mut sound = SoundSource::open(&path).expect("the sound opens");
            for tenth in 0..10 {
                sound.seek(facts.duration_ms * tenth / 10).expect("a sound seek");
                let mut samples = Vec::new();
                sound.read(&mut samples).expect("a packet");
                assert!(!samples.is_empty(), "sound at {tenth} tenths");
            }
            println!("source {variable} sound_seeks=10");
        }
        if facts.on_gpu {
            let mut full = VideoSource::open(&path, None).expect("the clip opens at its own size");
            let frame = full.next_frame().expect("a frame").expect("a first frame");
            let (_, index, picture) = frame.texture().expect("its texture");
            println!("source {variable} texture_index={index} picture={picture:?}");
        }
    }
}
