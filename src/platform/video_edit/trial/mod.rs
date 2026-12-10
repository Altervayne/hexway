//! By-hand trials on real recordings, each an ignored test run on request.
//! A trial reads the clips its variables name: `HEXWAY_TRIAL_CLIP_1080` and
//! `HEXWAY_TRIAL_CLIP_4K`, finished recordings, and `HEXWAY_TRIAL_PARTIAL`,
//! a recording cut short at a fragment boundary. A clip whose variable is
//! unset, or names no file, is skipped with a line saying so. Outputs go
//! into a scratch folder that is removed after. Every measurement is one
//! printed line, `trial <gate> <clip> <name>=<value> ...`, so the lines paste
//! as they are. The pure measures (`likeness`) have tests that run with the
//! rest.
//!
//! No real 4K recording exists on a machine without a 4K screen, so
//! `make_a_4k_clip_from_the_1080_clip` makes one from the 1080 clip: it
//! writes `HEXWAY_TRIAL_MAKE_4K`, a new file path (never an existing file),
//! with each frame's picture tiled 2 x 2. Point `HEXWAY_TRIAL_CLIP_4K` at the result
//! afterwards. A made 4K clip measures speed only; its size and quality rows
//! are not a real 4K desktop's.
//!
//! One trial by hand, under the lock other test runs take, `<trial>` being
//! the test's name (each test says which clips it reads):
//!
//! ```text
//! $l='F:\Dev\hexway\target\test-run.lock'; $mine=$false; while(-not $mine){ try { New-Item -ItemType File $l -ErrorAction Stop | Out-Null; $mine=$true } catch { Start-Sleep 30 } }; try { $env:HEXWAY_TRIAL_CLIP_1080='C:\clips\1080.mp4'; $env:HEXWAY_TRIAL_CLIP_4K='C:\clips\4k.mp4'; $env:HEXWAY_TRIAL_PARTIAL='C:\clips\partial.mp4'; cargo test --release <trial> -- --ignored --nocapture --test-threads=1 } finally { Remove-Item Env:HEXWAY_TRIAL_*; Remove-Item $l }
//! ```

// -- Std Imports --
use std::marker::PhantomData;
use std::path::PathBuf;

// -- Windows Imports --
use windows::Win32::Media::MediaFoundation::{MF_VERSION, MFSTARTUP_LITE, MFShutdown, MFStartup};

// -- Crate Imports --
use crate::platform::ComApartment;

// Submodules.
mod boxes;
mod encode;
mod export;
mod gpu;
mod likeness;
mod make_4k;
mod quality;
mod reader;
mod record_size;
mod scale;
mod seek;
mod sound;
mod timing;
mod writer;

/// Media Foundation's time unit, 100 nanoseconds, in a millisecond.
const UNITS_PER_MS: i64 = 10_000;
/// The size a preview decodes to.
const VIEW_SIZE: (u32, u32) = (960, 540);

/// Each clip's label in the printed lines, and the variable naming it.
const CLIP_VARIABLES: [(&str, &str); 3] =
    [("1080", "HEXWAY_TRIAL_CLIP_1080"), ("4k", "HEXWAY_TRIAL_CLIP_4K"), ("partial", "HEXWAY_TRIAL_PARTIAL")];

/// A clip a trial reads.
struct Clip {
    label: &'static str,
    path: PathBuf,
}

/// A part of a frame: left, top, width and height, in pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Area {
    left: u32,
    top: u32,
    width: u32,
    height: u32,
}

impl Area {
    fn whole((width, height): (u32, u32)) -> Area {
        Area { left: 0, top: 0, width, height }
    }

    /// The middle of a frame of `size`, each side `numerator / denominator`
    /// of the frame's, rounded down to even.
    fn middle((width, height): (u32, u32), numerator: u32, denominator: u32) -> Area {
        let side = |whole: u32| (whole * numerator / denominator) & !1;
        let (cut_width, cut_height) = (side(width), side(height));
        Area { left: ((width - cut_width) / 2) & !1, top: ((height - cut_height) / 2) & !1, width: cut_width, height: cut_height }
    }

    fn pixels(self) -> u64 {
        u64::from(self.width) * u64::from(self.height)
    }
}

/// The clips among `labels` whose variable names a file; a line for each
/// one skipped.
fn clips(gate: &str, labels: &[&str]) -> Vec<Clip> {
    let mut found = Vec::new();
    for (label, variable) in CLIP_VARIABLES.into_iter().filter(|(label, _)| labels.contains(label)) {
        match std::env::var_os(variable).map(PathBuf::from) {
            Some(path) if path.is_file() => found.push(Clip { label, path }),
            Some(_) => measure(gate, label, &format!("skipped=no-file variable={variable}")),
            None => measure(gate, label, &format!("skipped=unset variable={variable}")),
        }
    }
    found
}

/// Print one measurement.
fn measure(gate: &str, clip: &str, fields: &str) {
    println!("trial {gate} {clip} {fields}");
}

/// Media Foundation started on this thread, shut down when dropped. Not
/// `Send`.
struct MediaStart {
    _not_send: PhantomData<*const ()>,
}

impl MediaStart {
    fn new() -> windows::core::Result<MediaStart> {
        // SAFETY: balanced by the `MFShutdown` of `drop`.
        unsafe { MFStartup(MF_VERSION, MFSTARTUP_LITE) }?;
        Ok(MediaStart { _not_send: PhantomData })
    }
}

impl Drop for MediaStart {
    fn drop(&mut self) {
        // SAFETY: balances the successful `MFStartup` of `new`.
        let _ = unsafe { MFShutdown() };
    }
}

/// The thread a trial runs on: in the multithreaded apartment, with Media
/// Foundation started. Media Foundation shuts down first.
struct TrialThread {
    _media: MediaStart,
    _apartment: ComApartment,
}

fn trial_thread() -> TrialThread {
    let apartment = ComApartment::enter_multithreaded();
    TrialThread { _media: MediaStart::new().expect("Media Foundation starts"), _apartment: apartment }
}

/// The value at `part` percent of `sorted`, which is in ascending order;
/// 0 for none.
fn percentile(sorted: &[f64], part: usize) -> f64 {
    match sorted.len() {
        0 => 0.0,
        length => sorted[(length * part / 100).min(length - 1)],
    }
}

/// `count` points in `0..span`, the same on every run: a linear
/// congruential sequence from a fixed seed.
fn spread_points(count: usize, span: u64) -> Vec<u64> {
    let mut state = 0x2545_F491_4F6C_DD1D_u64;
    (0..count)
        .map(|_| {
            state = state.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
            (state >> 33) % span.max(1)
        })
        .collect()
}
