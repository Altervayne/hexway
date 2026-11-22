//! The start of a run's sound track, read against a clean ramp: the sound
//! waits for the lag to be read, then keeps one delay, so its start holds no
//! silence, cut or repeated frame, whether the first frame is stale, the lag
//! rises, a pause falls in the window, the frame age is unknown or a stop
//! comes early.

// -- Std Imports --
use std::ops::Range;

// -- Crate Imports --
use super::super::RecordingControls;
use super::super::record_sound::SoundRun;
use super::{SoundOnly, TEN_MS, TEN_MS_FRAMES, feed};
use crate::screen_tools::{FRAMES_PER_SECOND, RecordTimeline, SoundPacket, Track, clock_units};

/// Frames in a second, and the span the start of the sound is read over.
const SECOND_FRAMES: usize = 48_000;
const SPAN_END: usize = 3 * SECOND_FRAMES;
/// The ramp's period; its values run 1 to this.
const RAMP: i64 = 16_384;

/// The ramp heard at frame `index`: never 0, so a 0 in the file is silence
/// the fill laid.
fn ramp(index: i64) -> i16 {
    1 + index.rem_euclid(RAMP) as i16
}

/// 10 ms of the ramp heard from `at`, left and right alike.
fn ramp_packet(at: i64) -> SoundPacket {
    let first = at * 48_000 / 10_000_000;
    let samples = (0..TEN_MS_FRAMES as i64).flat_map(|offset| [ramp(first + offset); 2]).collect();
    SoundPacket { at, samples }
}

/// Run the start of a recording: three ticks without a frame, then a frame
/// each tick for `ticks` ticks, `age(n)` old for the n-th (None: unknown),
/// paused over the ticks `paused` counts from the first frame, the ramp
/// arriving one packet at a time, each 10 ms after it ended. Returns the
/// file's left samples and the clock time of its first frame.
fn run_start(age: impl Fn(u32) -> Option<i64>, paused: Range<u32>, ticks: u32) -> (Vec<i16>, i64) {
    let (sender, system) = feed();
    let mut sound = SoundRun::new(vec![(Track::SystemSound, system)]);
    let mut engine = SoundOnly::default();
    let (mut timeline, controls) = (RecordTimeline::new(), RecordingControls::default());
    let (mut sent, mut first) = (0, None);
    for tick in 0..ticks + 3 {
        let now = timeline.next_due();
        while (sent + 2) * TEN_MS <= clock_units(now) {
            sender.send(ramp_packet(sent * TEN_MS)).expect("the feed is open");
            sent += 1;
        }
        if tick >= 3 && paused.contains(&(tick - 3)) {
            timeline.pass(now);
            sound.paused(&timeline);
        } else if let Some(sample) = timeline.on_tick(now, tick >= 3) {
            sound.recorded(&timeline);
            let origin = timeline.origin().expect("started");
            first.get_or_insert(origin);
            if let Some(age) = age(tick - 3) {
                sound.frame_shown(origin + sample.time, now, age);
            }
        }
        sound.write(&mut engine, now, &controls).expect("written");
    }
    let _ = sound.close(&mut engine);
    (engine.left, first.expect("started"))
}

/// How many frames the file's frame 480 is off the sound heard 10 ms after
/// `origin` less `lag`.
fn sync_off(left: &[i16], origin: i64, lag: i64) -> i64 {
    let heard = (origin - lag) * 48_000 / 10_000_000 + TEN_MS_FRAMES as i64;
    let (found, wanted) = (i64::from(left[TEN_MS_FRAMES]), i64::from(ramp(heard)));
    (found - wanted).rem_euclid(RAMP).min((wanted - found).rem_euclid(RAMP))
}

/// What the file holds over `[from, to)` that a clean ramp would not.
#[derive(Default)]
struct Edits {
    /// Runs of zero frames: where each starts, and its length.
    silent: Vec<(usize, usize)>,
    repeated: Vec<usize>,
    dropped: Vec<usize>,
    cut: Vec<(usize, i64)>,
}

impl Edits {
    fn read(left: &[i16], from: usize, to: usize) -> Edits {
        let mut edits = Edits::default();
        for index in from..to {
            let (before, here) = (i64::from(left[index - 1]), i64::from(left[index]));
            if here == 0 {
                match edits.silent.last_mut() {
                    Some((start, length)) if before == 0 && *start + *length == index => *length += 1,
                    _ => edits.silent.push((index, 1)),
                }
            }
            if before == 0 || here == 0 {
                continue;
            }
            match (here - before).rem_euclid(RAMP) {
                1 => {}
                0 => edits.repeated.push(index),
                2 => edits.dropped.push(index),
                step => edits.cut.push((index, step)),
            }
        }
        edits
    }

    fn is_clean(&self) -> bool {
        self.silent.is_empty() && self.repeated.is_empty() && self.dropped.is_empty() && self.cut.is_empty()
    }

    fn report(&self) -> String {
        let first = |frames: &[usize]| frames.iter().take(6).map(|frame| frame * 1000 / SECOND_FRAMES).collect::<Vec<_>>();
        format!(
            "silent {} runs (frame, length {:?}), repeated {} (ms {:?}), dropped {} (ms {:?}), cut {} (frame, step {:?})",
            self.silent.len(),
            self.silent.iter().take(6).collect::<Vec<_>>(),
            self.repeated.len(),
            first(&self.repeated),
            self.dropped.len(),
            first(&self.dropped),
            self.cut.len(),
            self.cut.iter().take(6).collect::<Vec<_>>()
        )
    }
}

#[test]
fn the_start_of_the_sound_holds_no_silence_cut_or_repeated_frame_after_a_stale_first_frame_or_a_rising_lag() {
    const LATER: i64 = 200_000;
    let stale = |frame: u32| Some(if frame == 0 { 1_000_000 } else { LATER });
    let rising = |frame: u32| Some(if frame == 0 { 0 } else { 400_000 });
    let mut faults = Vec::new();
    for (name, ages, lag) in [("stale first frame", &stale as &dyn Fn(u32) -> Option<i64>, LATER), ("rising lag", &rising, 400_000)] {
        let (left, origin) = run_start(ages, 0..0, 92);
        assert!(left.len() > SPAN_END, "{name}: about 3 s of video: {}", left.len());
        let edits = Edits::read(&left, TEN_MS_FRAMES, SPAN_END);
        if !edits.is_clean() {
            faults.push(format!("{name}: {}", edits.report()));
        }
        // The sound heard at the origin less the lag, 10 ms into the file.
        let off = sync_off(&left, origin, lag);
        if off > 1 {
            faults.push(format!("{name}: lip sync off by {off} frames"));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

#[test]
fn a_pause_in_the_window_still_fixes_the_delay_from_the_frames_before_it() {
    // 100 ms, then 40 ms; paused past the window; 0 ms after it.
    let ages = |frame: u32| Some([1_000_000, 400_000].get(frame as usize).copied().unwrap_or(0));
    let (left, origin) = run_start(ages, 2..14, 30);
    assert!(!left[..2 * 1600].contains(&0), "the two ticks before the pause hold sound");
    assert!(sync_off(&left, origin, 400_000) <= 1, "laid 40 ms later, fixed while paused");
}

#[test]
fn with_no_frame_age_the_delay_is_fixed_at_0_once_the_window_has_passed() {
    let (left, origin) = run_start(|_| None, 0..0, 30);
    assert!(Edits::read(&left, TEN_MS_FRAMES, SECOND_FRAMES / 2).is_clean());
    assert_eq!(sync_off(&left, origin, 0), 0);
}

#[test]
fn a_lone_first_frame_100_ms_old_fixes_a_delay_of_one_tick() {
    let lone = |frame: u32| (frame == 0).then_some(1_000_000);
    let (left, origin) = run_start(lone, 0..0, 30);
    assert!(Edits::read(&left, TEN_MS_FRAMES, SECOND_FRAMES / 2).is_clean());
    assert!(sync_off(&left, origin, 10_000_000 / i64::from(FRAMES_PER_SECOND)) <= 1, "33 ms, not 100 ms");
}

#[test]
fn a_stop_before_the_lag_is_read_lays_the_sound_with_the_lag_read_so_far() {
    let stale = |frame: u32| Some(if frame == 0 { 1_000_000 } else { 200_000 });
    let (left, origin) = run_start(stale, 0..0, 3);
    assert!(sync_off(&left, origin, 200_000) <= 1, "laid 20 ms later, from the two frames after the first");
}
