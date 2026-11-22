//! A recording by hand, shaped by environment variables, for measuring the
//! recorder: its CPU and GPU load and frame times at a given size, whether
//! the capture honours a window left out of captures, and the encoder's
//! largest and smallest sizes, hardware and software. It reports what it
//! measured and judges nothing; it fails only when no finished MP4 exists or
//! a partial is left.

// -- Std Imports --
use std::path::PathBuf;
use std::sync::{Arc, PoisonError};
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::spike_harness::{
    Shared, SizeChoice, SpikeHost, Stats, area_for, describe, parse_size, read_variables,
};
use super::platform_host::PlatformHost;
use super::worker::RecordingWorker;
use super::{RecordTo, RecordedFile, RecordingOutcome, RecordingRequest};
use crate::platform::{
    ScreenRectangle, Swatch, enable_per_monitor_dpi_awareness, enumerate_monitors, show_swatch,
};
use crate::screen_tools::{FRAMES_PER_SECOND, Tracks, VirtualRect};

/// Two magenta windows inside `area`, one left out of captures and one not.
fn show_swatches(area: &VirtualRect) -> Vec<Swatch> {
    let (width, height) = ((area.right - area.left - 40).min(420), ((area.bottom - area.top - 60) / 2).min(120));
    if width < 80 || height < 24 {
        println!("spike: the area is too small for the two windows; none shown");
        return Vec::new();
    }
    [("should NOT be in the video", true, 20), ("should be in the video", false, 40 + height)]
        .into_iter()
        .filter_map(|(label, excluded, top)| {
            let (left, top) = (area.left + 20, area.top + top);
            let place = ScreenRectangle { left, top, right: left + width, bottom: top + height };
            let swatch = show_swatch(label, place, excluded);
            let said = if swatch.is_some() { "shown" } else { "not made" };
            println!("spike: window '{label}' at ({left}, {top}) {width}x{height}: {said}");
            swatch
        })
        .collect()
}

/// Print what the run measured.
fn report(file: &RecordedFile, wall: Duration, stats: &mut Stats) {
    let fps = i64::from(FRAMES_PER_SECOND);
    let ticks = (stats.last_time * fps + 5_000_000) / 10_000_000 + 1;
    let expected = (file.length.as_secs_f64() * f64::from(FRAMES_PER_SECOND)).round();
    let bytes = file.bytes.map_or("?".to_owned(), |bytes| bytes.to_string());
    println!("spike: file {} ({bytes} bytes)", file.path.display());
    println!("spike: encoded {}x{}, software path {}", stats.encoded.0, stats.encoded.1, stats.software);
    println!("spike: video plays {:.2} s; wall time {:.2} s", file.length.as_secs_f64(), wall.as_secs_f64());
    println!("spike: frames written {} of {expected} expected for that length", stats.written);
    println!(
        "spike: samples held {}, new frames {}, repeats of the last frame {}, ticks skipped {}",
        stats.held,
        stats.new,
        stats.held.saturating_sub(stats.new),
        ticks - stats.held as i64
    );
    println!("spike: take frame   {}", describe(&mut stats.take));
    println!("spike: hold frame   {}", describe(&mut stats.hold));
    println!("spike: write frame  {}", describe(&mut stats.write));
    println!("spike: wake lateness {}", describe(&mut stats.late));
    println!("spike: CPU and GPU are not measured here; read this process in Task Manager during the run");
}

/// Record the primary screen as the spike variables say, report, and check
/// that a finished MP4 exists and no partial is left. Variables, each read
/// once and printed back:
///
/// - `HEXSNAP_SPIKE_SECONDS`: how long to record, 30 by default, 600 at most.
/// - `HEXSNAP_SPIKE_SIZE`: `full` (default), `half`, or `WxH` physical pixels
///   from the screen's top-left corner, rounded down to even, 64 x 64 at least.
///   A size past the screen is cut to the screen by the area rule; the encoder
///   scales down only an area larger than its limit, so the scale-to-fit rule
///   shows on a screen larger than the limit, or with the software path.
/// - `HEXSNAP_SPIKE_EXCLUDED=1`: before recording, show two magenta windows in
///   the area, one left out of captures and labelled "should NOT be in the
///   video", one not and labelled "should be in the video"; both close after.
/// - `HEXSNAP_SPIKE_SOFTWARE=1`: report no hardware encoder to the run, so it
///   takes the software path and its 1080p cap.
///
/// Spike 11.3, CPU and GPU at 1080p30 and 4K30 (frame times are printed; read
/// the CPU and GPU of the test process in Task Manager while it runs):
///
/// ```text
/// $l='F:\Dev\hexway\target\test-run.lock'; $mine=$false; while(-not $mine){ try { New-Item -ItemType File $l -ErrorAction Stop | Out-Null; $mine=$true } catch { Start-Sleep 30 } }; try { $env:HEXSNAP_SPIKE_SECONDS=60; foreach($s in '1920x1080','3840x2160'){ $env:HEXSNAP_SPIKE_SIZE=$s; cargo test --release the_real_engine_records_as_the_spike_variables_say -- --ignored --nocapture } } finally { Remove-Item Env:HEXSNAP_SPIKE_*; Remove-Item $l }
/// ```
///
/// Spike 11.5, the capture honours `WDA_EXCLUDEFROMCAPTURE` (play the file:
/// only the "should be in the video" window may appear):
///
/// ```text
/// $l='F:\Dev\hexway\target\test-run.lock'; $mine=$false; while(-not $mine){ try { New-Item -ItemType File $l -ErrorAction Stop | Out-Null; $mine=$true } catch { Start-Sleep 30 } }; try { $env:HEXSNAP_SPIKE_SECONDS=10; $env:HEXSNAP_SPIKE_EXCLUDED=1; cargo test --release the_real_engine_records_as_the_spike_variables_say -- --ignored --nocapture } finally { Remove-Item Env:HEXSNAP_SPIKE_*; Remove-Item $l }
/// ```
///
/// Spike 11.6, the encoder's smallest and largest sizes, then the software
/// path (each run prints its encoded size or the refusal):
///
/// ```text
/// $l='F:\Dev\hexway\target\test-run.lock'; $mine=$false; while(-not $mine){ try { New-Item -ItemType File $l -ErrorAction Stop | Out-Null; $mine=$true } catch { Start-Sleep 30 } }; try { $env:HEXSNAP_SPIKE_SECONDS=5; foreach($s in '64x64','66x66','1280x720','4096x2304','8192x4608','full'){ $env:HEXSNAP_SPIKE_SIZE=$s; cargo test --release the_real_engine_records_as_the_spike_variables_say -- --ignored --nocapture }; $env:HEXSNAP_SPIKE_SOFTWARE=1; foreach($s in '1280x720','1920x1080','full'){ $env:HEXSNAP_SPIKE_SIZE=$s; cargo test --release the_real_engine_records_as_the_spike_variables_say -- --ignored --nocapture } } finally { Remove-Item Env:HEXSNAP_SPIKE_*; Remove-Item $l }
/// ```
#[test]
#[ignore = "records the primary screen for a time the environment sets, into target/; run by hand"]
fn the_real_engine_records_as_the_spike_variables_say() {
    let _ = enable_per_monitor_dpi_awareness();
    let variables = read_variables();
    println!("spike: {variables:?}");
    let folder = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target").join("recording-test");
    std::fs::create_dir_all(&folder).expect("a folder under target");
    let monitors = enumerate_monitors().expect("the screens");
    let primary = monitors.iter().find(|monitor| monitor.is_primary).expect("a primary screen").bounds;
    let area = area_for(variables.size, primary);
    println!(
        "spike: screen {}x{}, area asked {}x{} at ({}, {})",
        primary.right - primary.left,
        primary.bottom - primary.top,
        area.right - area.left,
        area.bottom - area.top,
        area.left,
        area.top
    );
    let swatches = if variables.excluded { show_swatches(&area) } else { Vec::new() };
    if !swatches.is_empty() {
        std::thread::sleep(Duration::from_millis(1500));
    }
    let stem = format!("Spike {}", std::process::id());
    let request = RecordingRequest {
        screen: primary,
        area,
        border: 0,
        pointer: true,
        clicks: None,
        tracks: Tracks::default(),
        save_to: RecordTo::Chosen(folder.clone()),
        stem: stem.clone(),
    };
    let stats = Shared::default();
    let (spy, software) = (Arc::clone(&stats), variables.software);
    let begun = Instant::now();
    let make_host = move |stop| PlatformHost::new(stop).map(|inner| SpikeHost { inner, stats: spy, software });
    let mut worker = RecordingWorker::spawn_with(request, || {}, make_host).expect("the worker starts");
    std::thread::sleep(Duration::from_secs(variables.seconds));
    worker.signal_stop();
    worker.finish_by(Instant::now() + Duration::from_secs(30));
    let wall = begun.elapsed();
    let outcomes = worker.answered();
    drop(worker);
    drop(swatches);
    for outcome in &outcomes {
        println!("spike: outcome {outcome:?}");
    }
    let file = match outcomes.last() {
        Some(RecordingOutcome::Finished(file) | RecordingOutcome::Stopped { file, .. }) => file,
        _ => panic!("no finished file: {outcomes:?}"),
    };
    report(file, wall, &mut stats.lock().unwrap_or_else(PoisonError::into_inner));
    let bytes = std::fs::read(&file.path).expect("the finished file");
    assert_eq!(&bytes[4..8], b"ftyp", "an MP4 opens with its ftyp box");
    assert!(!folder.join(format!("{stem}.hexsnap-recording")).exists(), "no partial is left");
}

#[test]
fn a_size_is_read_as_full_half_or_pixels() {
    assert_eq!(parse_size(""), Some(SizeChoice::Full));
    assert_eq!(parse_size(" Half "), Some(SizeChoice::Half));
    assert_eq!(parse_size("1920X1080"), Some(SizeChoice::Pixels(1920, 1080)));
    assert_eq!(parse_size("wide"), None);
    assert_eq!(parse_size("1920x"), None);
}

#[test]
fn an_area_is_even_at_the_corner_and_never_under_the_minimum() {
    let screen = ScreenRectangle { left: -1920, top: 0, right: 0, bottom: 1080 };
    let area = area_for(SizeChoice::Pixels(1001, 7), screen);
    assert_eq!((area.left, area.top, area.right, area.bottom), (-1920, 0, -920, 64));
    let half = area_for(SizeChoice::Half, screen);
    assert_eq!((half.right - half.left, half.bottom - half.top), (960, 540));
}
