//! What the by-hand recording spike is made of: the variables read from the
//! environment, and the real recording host wrapped so the run is the
//! product's own while the wrapper counts and times the steps it passes on.

// -- Std Imports --
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::platform_host::PlatformHost;
use super::record_clicks::ClickFeed;
use super::record_run::{RecordingEngine, RecordingHost};
use super::record_sound::SoundFeed;
use super::RecordTo;
use crate::platform::{
    ClockWake, EncoderProbe, FrameNews, RecordingFailure, RecordingSetup, RingMark, ScreenRecorder, ScreenRectangle,
    SoundDevice,
};
use crate::screen_tools::VirtualRect;

// #############
// # Variables #
// #############

/// How much of the primary screen is recorded.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum SizeChoice {
    Full,
    Half,
    /// This many physical pixels from the screen's top-left corner.
    Pixels(u32, u32),
}

/// `full`, `half` or `WxH`, in any case; none for anything else.
pub(super) fn parse_size(text: &str) -> Option<SizeChoice> {
    let text = text.trim().to_ascii_lowercase();
    match text.as_str() {
        "" | "full" => Some(SizeChoice::Full),
        "half" => Some(SizeChoice::Half),
        _ => {
            let (width, height) = text.split_once('x')?;
            Some(SizeChoice::Pixels(width.trim().parse().ok()?, height.trim().parse().ok()?))
        }
    }
}

/// What the environment asked for, read once.
#[derive(Debug)]
pub(super) struct Variables {
    pub(super) seconds: u64,
    pub(super) size: SizeChoice,
    pub(super) excluded: bool,
    pub(super) software: bool,
}

pub(super) fn read_variables() -> Variables {
    let read = |name: &str| std::env::var(name).ok();
    let flag = |name: &str| read(name).is_some_and(|value| value.trim() == "1");
    let seconds = read("HEXSNAP_SPIKE_SECONDS").and_then(|text| text.trim().parse::<u64>().ok());
    let size = read("HEXSNAP_SPIKE_SIZE").map_or(SizeChoice::Full, |text| {
        parse_size(&text).unwrap_or_else(|| {
            println!("spike: HEXSNAP_SPIKE_SIZE '{text}' is not full, half or WxH; using full");
            SizeChoice::Full
        })
    });
    Variables {
        seconds: seconds.unwrap_or(30).clamp(1, 600),
        size,
        excluded: flag("HEXSNAP_SPIKE_EXCLUDED"),
        software: flag("HEXSNAP_SPIKE_SOFTWARE"),
    }
}

/// The area `size` names on `screen`: at its top-left corner, each side
/// rounded down to even and held between the minimum and a sane ceiling. A
/// side larger than the screen is cut to it by the area rule at the start.
pub(super) fn area_for(size: SizeChoice, screen: ScreenRectangle) -> VirtualRect {
    let (full_width, full_height) = ((screen.right - screen.left) as u32, (screen.bottom - screen.top) as u32);
    let (width, height) = match size {
        SizeChoice::Full => (full_width, full_height),
        SizeChoice::Half => (full_width / 2, full_height / 2),
        SizeChoice::Pixels(width, height) => (width, height),
    };
    let side = |length: u32| (length & !1).clamp(64, 65_536) as i32;
    VirtualRect { left: screen.left, top: screen.top, right: screen.left + side(width), bottom: screen.top + side(height) }
}

// #########
// # Stats #
// #########

/// What the wrapped run counted and timed.
#[derive(Default)]
pub(super) struct Stats {
    pub(super) encoded: (u32, u32),
    pub(super) software: bool,
    /// Looks that found a new frame, and that found none.
    pub(super) new: u64,
    pub(super) same: u64,
    /// Samples held, and samples the writer took.
    pub(super) held: u64,
    pub(super) written: u64,
    /// The time of the last sample held, in 100-nanosecond units.
    pub(super) last_time: i64,
    /// The time each step took, and how late each tick woke.
    pub(super) take: Vec<Duration>,
    pub(super) hold: Vec<Duration>,
    pub(super) write: Vec<Duration>,
    pub(super) late: Vec<Duration>,
}

pub(super) type Shared = Arc<Mutex<Stats>>;

fn with(stats: &Shared, change: impl FnOnce(&mut Stats)) {
    change(&mut stats.lock().unwrap_or_else(PoisonError::into_inner));
}

/// Mean, median, 99th percentile and worst of `times`, in milliseconds.
pub(super) fn describe(times: &mut [Duration]) -> String {
    if times.is_empty() {
        return "none".to_owned();
    }
    times.sort_unstable();
    let ms = |time: Duration| time.as_secs_f64() * 1000.0;
    let mean = times.iter().map(|time| ms(*time)).sum::<f64>() / times.len() as f64;
    let at = |part: usize| ms(times[(times.len() * part / 100).min(times.len() - 1)]);
    format!("mean {mean:.2} ms, median {:.2}, p99 {:.2}, worst {:.2}", at(50), at(99), ms(times[times.len() - 1]))
}

// ###########
// # Wrapper #
// ###########

/// The real engine, counting and timing each step it passes on.
pub(super) struct SpyEngine {
    inner: ScreenRecorder,
    stats: Shared,
}

impl RecordingEngine for SpyEngine {
    fn take_newest_frame(&mut self) -> Result<FrameNews, RecordingFailure> {
        let begun = Instant::now();
        let news = self.inner.take_newest_frame();
        with(&self.stats, |stats| {
            stats.take.push(begun.elapsed());
            match news {
                Ok(FrameNews::New) => stats.new += 1,
                Ok(FrameNews::Same) => stats.same += 1,
                _ => {}
            }
        });
        news
    }

    fn hold_frame(&mut self, time: i64, marks: &[RingMark]) -> Result<(), RecordingFailure> {
        let begun = Instant::now();
        let held = self.inner.hold_frame(time, marks);
        with(&self.stats, |stats| {
            stats.hold.push(begun.elapsed());
            stats.held += 1;
            stats.last_time = time;
        });
        held
    }

    fn write_held(&mut self, length: i64) -> Result<(), RecordingFailure> {
        let begun = Instant::now();
        let written = self.inner.write_held(length);
        with(&self.stats, |stats| {
            stats.write.push(begun.elapsed());
            stats.written += u64::from(written.is_ok());
        });
        written
    }

    fn frame_age(&self) -> Option<i64> {
        self.inner.frame_age()
    }

    fn has_sound(&self) -> bool {
        self.inner.has_sound()
    }

    fn draws_rings(&self) -> bool {
        self.inner.draws_rings()
    }

    fn write_sound(&mut self, time: i64, length: i64, samples: &[i16]) -> Result<(), RecordingFailure> {
        self.inner.write_sound(time, length, samples)
    }

    fn finish(self) -> Result<(), RecordingFailure> {
        self.inner.finish()
    }
}

/// The real host, with the encoder choice forced to software on request and
/// every step watched. The software path is the product's own: the run takes
/// it whenever the probe finds no hardware encoder.
pub(super) struct SpikeHost {
    pub(super) inner: PlatformHost,
    pub(super) stats: Shared,
    pub(super) software: bool,
}

impl RecordingHost for SpikeHost {
    type Engine = SpyEngine;

    fn folder(&mut self, place: &RecordTo) -> Option<PathBuf> {
        self.inner.folder(place)
    }

    fn free_space(&mut self, folder: &Path) -> Option<u64> {
        self.inner.free_space(folder)
    }

    fn screen_present(&mut self, screen: ScreenRectangle) -> bool {
        self.inner.screen_present(screen)
    }

    fn probe(&mut self) -> Result<EncoderProbe, RecordingFailure> {
        let probe = self.inner.probe()?;
        println!("spike: encoders found: hardware {}, software {}", probe.hardware, probe.software);
        Ok(EncoderProbe { hardware: probe.hardware && !self.software, ..probe })
    }

    fn lower_priority(&mut self) {
        self.inner.lower_priority();
    }

    fn open(&mut self, setup: &RecordingSetup) -> Result<SpyEngine, RecordingFailure> {
        let inner = self.inner.open(setup)?;
        with(&self.stats, |stats| (stats.encoded, stats.software) = (setup.encoded, !setup.hardware));
        Ok(SpyEngine { inner, stats: Arc::clone(&self.stats) })
    }

    fn start_sound(&mut self, device: SoundDevice) -> SoundFeed {
        self.inner.start_sound(device)
    }

    fn start_clicks(&mut self) -> Result<Box<dyn ClickFeed>, RecordingFailure> {
        self.inner.start_clicks()
    }

    fn wait_until(&mut self, due: Duration) -> Result<ClockWake, RecordingFailure> {
        let woke = self.inner.wait_until(due);
        if matches!(woke, Ok(ClockWake::Due)) {
            let late = self.inner.now().saturating_sub(due);
            with(&self.stats, |stats| stats.late.push(late));
        }
        woke
    }

    fn now(&self) -> Duration {
        self.inner.now()
    }
}
