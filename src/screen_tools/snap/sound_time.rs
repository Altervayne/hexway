//! A recording's sound against its clock: units and frames, when a packet
//! was heard, and how far the video's frames trail their ticks. Times are in
//! 100-nanosecond units on the recording's clock, the performance counter
//! less the clock's start; sound is 48 kHz frames.
//!
//! A video frame is laid at its tick, but it shows the screen as it was
//! when the frame was composed, a little before the tick, while a packet of
//! sound is laid at the moment it was heard. Laid as they are, the sound
//! would lead the picture by that little. `FrameLag` reads how much it is
//! from the first frames, and the sound is laid that much later for the
//! whole recording: one delay for every packet, so nothing in the track is
//! moved once laid. The first frame can be stale, composed well before the
//! recording opened, so the lag is read from the frames after it: their
//! median, two averaged. When none follows, as on a still screen, the first
//! frame's lag is held between 0 and one tick: a fresh frame keeps its own,
//! and a stale one cannot leave the sound late for the whole file.

// -- Std Imports --
use std::time::Duration;

// -- Crate Imports --
use super::record_timeline::tick_time;

/// Frames of sound in a second.
pub const SOUND_RATE: u32 = 48_000;
/// How long after the first frame the sound may wait for the lag to be
/// read, in clock units: 250 ms.
pub const SEED_WINDOW: i64 = 2_500_000;

/// Clock units in a second.
const UNITS_PER_SECOND: i64 = 10_000_000;
/// How long before the moment it was surely heard by a packet's stamp is
/// still believed.
const STALE_STAMP: i64 = 50_000_000;
/// How far past that moment a packet may seem to end and still be believed:
/// the two clocks are read a moment apart.
const EARLY_SLACK: i64 = 20_000;
/// How far the frames may be held to trail their ticks, either way: 100 ms.
pub(super) const LONGEST_LAG: i64 = 1_000_000;
/// How many frames after the first the lag is read from.
const SEED_FRAMES: usize = 5;

/// The frames that fit in `units`, rounded down.
pub(super) fn frames_in(units: i64) -> i64 {
    (units * i64::from(SOUND_RATE)).div_euclid(UNITS_PER_SECOND)
}

/// The frames that fit in `units`, rounded up.
pub(super) fn frames_reaching(units: i64) -> i64 {
    (units * i64::from(SOUND_RATE) + UNITS_PER_SECOND - 1).div_euclid(UNITS_PER_SECOND)
}

/// How long `frames` last, in clock units, rounded down.
pub(super) fn units_of(frames: i64) -> i64 {
    (frames * UNITS_PER_SECOND).div_euclid(i64::from(SOUND_RATE))
}

/// `elapsed` in clock units.
pub fn clock_units(elapsed: Duration) -> i64 {
    (elapsed.as_nanos() / 100).min(i64::MAX as u128) as i64
}

/// When a packet of `frames` began, on the recording's clock, given the
/// moment it was surely heard by (its arrival, or the start of the packet
/// after it): its own stamp when Windows gave one that fits, else that
/// moment less its length.
pub fn packet_start(stamp: Option<i64>, heard_by: i64, frames: usize) -> i64 {
    let length = units_of(frames as i64);
    match stamp {
        Some(start) if start + length <= heard_by + EARLY_SLACK && start >= heard_by - STALE_STAMP => start,
        _ => heard_by - length,
    }
}

/// How far the video's frames trail their ticks, read from the first frame
/// and the few after it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FrameLag {
    /// The first frame's lag.
    first: Option<i64>,
    /// The lags of the frames after it, the first `count` filled.
    after: [i64; SEED_FRAMES],
    count: usize,
}

impl FrameLag {
    /// A new frame laid at the tick `tick`, taken at `taken`, was `age` old
    /// when taken: composed at `taken - age`, so it trails its tick by
    /// `tick - (taken - age)`. A lag past the longest believed is held to it.
    /// Frames past the ones the lag is read from change nothing.
    pub fn on_frame(&mut self, tick: i64, taken: i64, age: i64) {
        let lag = (tick - (taken - age)).clamp(-LONGEST_LAG, LONGEST_LAG);
        if self.first.is_none() {
            self.first = Some(lag);
        } else if self.count < SEED_FRAMES {
            self.after[self.count] = lag;
            self.count += 1;
        }
    }

    /// Whether every frame the lag is read from has come.
    pub fn seeded(&self) -> bool {
        self.count == SEED_FRAMES
    }

    /// How much later the sound is laid, in clock units: the median of the
    /// frames after the first, two averaged, so from three on one frame off
    /// the others moves nothing; the first alone, held between 0 and one
    /// tick, when none followed; 0 before any frame.
    pub fn lag(&self) -> i64 {
        if self.count == 0 {
            return self.first.map_or(0, |first| first.clamp(0, tick_time(1)));
        }
        let mut lags = self.after;
        let lags = &mut lags[..self.count];
        lags.sort_unstable();
        (lags[(self.count - 1) / 2] + lags[self.count / 2]) / 2
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{FrameLag, packet_start, tick_time};

    /// A lag that has read `lags` from frames taken at their tick, in turn.
    fn read(lags: &[i64]) -> FrameLag {
        let mut lag = FrameLag::default();
        lags.iter().for_each(|each| lag.on_frame(0, 0, *each));
        lag
    }

    #[test]
    fn a_stamp_that_fits_is_kept_and_any_other_is_replaced_by_when_it_was_surely_heard() {
        assert_eq!(packet_start(Some(1_000_000), 1_200_000, 480), 1_000_000);
        assert_eq!(packet_start(None, 1_200_000, 480), 1_100_000, "no stamp: less its length");
        assert_eq!(packet_start(Some(5_000_000), 1_200_000, 480), 1_100_000, "heard after it arrived");
        assert_eq!(packet_start(Some(-90_000_000), 1_200_000, 480), 1_100_000, "too old to be true");
    }

    #[test]
    fn a_packet_seeming_to_end_a_millisecond_after_its_arrival_is_still_believed_three_are_not() {
        assert_eq!(packet_start(Some(1_010_000), 1_100_000, 480), 1_010_000, "the clocks read a moment apart");
        assert_eq!(packet_start(Some(1_030_000), 1_100_000, 480), 1_000_000);
    }

    #[test]
    fn a_frame_trails_its_tick_by_its_age_less_how_late_it_was_taken() {
        let mut lag = FrameLag::default();
        assert_eq!(lag.lag(), 0, "nothing before the first frame");
        lag.on_frame(1_000_000, 1_010_000, 250_000);
        assert_eq!(lag.lag(), 240_000, "25 ms old, taken 1 ms after its tick: 24 ms behind");
        lag.on_frame(2_000_000, 2_000_000, 400_000);
        assert_eq!(lag.lag(), 400_000, "the frame after the first is read on its own");
        lag.on_frame(3_000_000, 3_000_000, 600_000);
        assert_eq!(lag.lag(), 500_000, "two after the first: halfway between them");
    }

    #[test]
    fn a_stale_first_frame_does_not_move_the_lag_read_from_the_frames_after_it() {
        let mut lag = read(&[1_000_000, 200_000, 200_000, 200_000, 200_000]);
        assert!(!lag.seeded(), "four after the first");
        lag.on_frame(0, 0, 200_000);
        assert!(lag.seeded());
        assert_eq!(lag.lag(), 200_000);
        lag.on_frame(0, 0, 900_000);
        assert_eq!(lag.lag(), 200_000, "once read, later frames change nothing");
    }

    #[test]
    fn the_lag_is_the_median_of_five_jittered_frames() {
        let lag = read(&[0, 180_000, 260_000, 200_000, 150_000, 210_000]);
        assert!(lag.seeded());
        assert_eq!(lag.lag(), 200_000);
    }

    #[test]
    fn on_a_still_screen_the_first_frame_alone_gives_the_lag_held_between_0_and_one_tick() {
        let fresh = read(&[100_000]);
        assert!(!fresh.seeded());
        assert_eq!(fresh.lag(), 100_000, "10 ms old: as it is");
        assert_eq!(read(&[1_000_000]).lag(), tick_time(1), "100 ms old, maybe stale: one tick");
        assert_eq!(read(&[-200_000]).lag(), 0, "composed after its tick: none");
    }

    #[test]
    fn a_lag_past_100_ms_either_way_is_held_to_it() {
        let mut late = read(&[0]);
        late.on_frame(0, 0, 50_000_000);
        assert_eq!(late.lag(), 1_000_000);
        let mut early = read(&[0]);
        early.on_frame(0, 5_000_000, 0);
        assert_eq!(early.lag(), -1_000_000, "a frame composed after its tick: the sound comes earlier");
    }
}
