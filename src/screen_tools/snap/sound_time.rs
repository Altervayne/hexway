//! A recording's sound against its clock: units and frames, when a packet
//! was heard, and how far the video's frames trail their ticks. Times are in
//! 100-nanosecond units on the recording's clock, the performance counter
//! less the clock's start; sound is 48 kHz frames.
//!
//! A video frame is laid at its tick, but it shows the screen as it was
//! when the frame was composed, a little before the tick, while a packet of
//! sound is laid at the moment it was heard. Laid as they are, the sound
//! would lead the picture by that little. `FrameLag` follows how much it
//! is, frame after frame, and the sound is laid that much later.

// -- Std Imports --
use std::time::Duration;

/// Frames of sound in a second.
pub const SOUND_RATE: u32 = 48_000;

/// Clock units in a second.
const UNITS_PER_SECOND: i64 = 10_000_000;
/// How long before the moment it was surely heard by a packet's stamp is
/// still believed.
const STALE_STAMP: i64 = 50_000_000;
/// How far past that moment a packet may seem to end and still be believed:
/// the two clocks are read a moment apart.
const EARLY_SLACK: i64 = 20_000;
/// How far the frames may be held to trail their ticks, either way: 100 ms.
const LONGEST_LAG: i64 = 1_000_000;
/// Each frame moves the lag followed this part of the way to its own.
const LAG_STEPS: i64 = 16;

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

/// How far the video's frames trail their ticks, followed frame by frame.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FrameLag {
    followed: Option<i64>,
}

impl FrameLag {
    /// A new frame laid at the tick `tick`, taken at `taken`, was `age` old
    /// when taken: composed at `taken - age`, so it trails its tick by
    /// `tick - (taken - age)`. A lag past the longest believed is held to it.
    pub fn on_frame(&mut self, tick: i64, taken: i64, age: i64) {
        let lag = (tick - (taken - age)).clamp(-LONGEST_LAG, LONGEST_LAG);
        self.followed = Some(match self.followed {
            Some(followed) => followed + (lag - followed) / LAG_STEPS,
            None => lag,
        });
    }

    /// How much later the sound is laid, in clock units.
    pub fn lag(&self) -> i64 {
        self.followed.unwrap_or(0)
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{FrameLag, packet_start};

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
        assert_eq!(lag.lag(), 250_000, "one frame moves it a sixteenth of the way");
        for tick in 3..200 {
            lag.on_frame(tick * 1_000_000, tick * 1_000_000, 80_000);
        }
        assert!((lag.lag() - 80_000).abs() < 2_000, "it settles on a steady lag: {}", lag.lag());
    }

    #[test]
    fn a_lag_past_100_ms_either_way_is_held_to_it() {
        let mut late = FrameLag::default();
        late.on_frame(0, 0, 50_000_000);
        assert_eq!(late.lag(), 1_000_000);
        let mut early = FrameLag::default();
        early.on_frame(0, 5_000_000, 0);
        assert_eq!(early.lag(), -1_000_000, "a frame composed after its tick: the sound comes earlier");
    }
}
