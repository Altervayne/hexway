//! The player's clock: where in the recording the picture should be now.
//! While sound plays, the audio clock leads, the video following how far
//! the device has played; muted, with no sound, or while the sound has no
//! device, the performance counter leads. A run starts at a position on one
//! of the two clocks; a pause holds the position. Moving a run to the other
//! clock, or to a new sound device whose clock starts again at zero,
//! carries the position on the counter from its last reading, so the
//! picture never jumps. Which frame is due follows from the position. Pure:
//! every reading is handed in.

/// The clocks read once, in seconds: the performance counter, and how far
/// the sound device has played, when one plays.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::app) struct ClockReading {
    pub(in crate::app) counter: f64,
    pub(in crate::app) sound: Option<f64>,
}

/// The clock a run follows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::app) enum Pace {
    Sound,
    Counter,
}

/// What a decoded frame should do now.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::app) enum Due {
    /// Its time comes in this many milliseconds.
    Wait(f64),
    Show,
    /// Its time has passed: the next frame is due.
    Stale,
}

/// A run: the clock it follows and that clock's reading when it started.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Run {
    pace: Pace,
    start: f64,
}

/// The position, held or running.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::app) struct PlayerClock {
    /// Where the run started, or where the clock holds, in milliseconds.
    origin_ms: f64,
    run: Option<Run>,
    /// The last position read and the counter's reading then.
    last: (f64, f64),
}

impl PlayerClock {
    /// A clock holding at `ms`.
    pub(in crate::app) fn holding(ms: f64) -> PlayerClock {
        PlayerClock { origin_ms: ms, run: None, last: (ms, 0.0) }
    }

    pub(in crate::app) fn running(&self) -> bool {
        self.run.is_some()
    }

    /// Hold at `ms`.
    pub(in crate::app) fn hold(&mut self, ms: f64) {
        *self = PlayerClock::holding(ms);
    }

    /// Run from `ms` on `pace`, its reading now being `reading`.
    pub(in crate::app) fn run_from(&mut self, ms: f64, pace: Pace, reading: ClockReading) {
        let start = match pace {
            Pace::Sound => reading.sound.unwrap_or(0.0),
            Pace::Counter => reading.counter,
        };
        (self.origin_ms, self.run, self.last) = (ms, Some(Run { pace, start }), (ms, reading.counter));
    }

    /// Hold where the run is now.
    pub(in crate::app) fn pause(&mut self, reading: ClockReading) {
        let position = self.position_ms(reading);
        self.hold(position);
    }

    /// Go on running on `pace` from where the last reading put the run,
    /// carried on the counter.
    pub(in crate::app) fn repace(&mut self, pace: Pace, reading: ClockReading) {
        let position = self.carried(reading.counter);
        self.run_from(position, pace, reading);
    }

    /// The position now, in milliseconds. A sound run with no sound
    /// reading goes on by the counter.
    pub(in crate::app) fn position_ms(&mut self, reading: ClockReading) -> f64 {
        let position = match (self.run, reading.sound) {
            (None, _) => self.origin_ms,
            (Some(Run { pace: Pace::Sound, start }), Some(sound)) => self.origin_ms + (sound - start) * 1000.0,
            (Some(Run { pace: Pace::Sound, .. }), None) => self.carried(reading.counter),
            (Some(Run { pace: Pace::Counter, start }), _) => self.origin_ms + (reading.counter - start) * 1000.0,
        };
        self.last = (position, reading.counter);
        position
    }

    /// The last position moved on by the counter since it was read; the
    /// last position itself while holding.
    fn carried(&self, counter: f64) -> f64 {
        let (position, then) = self.last;
        if self.run.is_some() { position + (counter - then).max(0.0) * 1000.0 } else { position }
    }
}

/// What a frame showing from `frame_ms` for `length_ms` does at
/// `position_ms`.
pub(in crate::app) fn frame_due(frame_ms: f64, length_ms: f64, position_ms: f64) -> Due {
    if position_ms < frame_ms {
        Due::Wait(frame_ms - position_ms)
    } else if position_ms >= frame_ms + length_ms {
        Due::Stale
    } else {
        Due::Show
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{ClockReading, Due, Pace, PlayerClock, frame_due};

    const FRAME: f64 = 1000.0 / 30.0;

    fn reading(counter: f64, sound: Option<f64>) -> ClockReading {
        ClockReading { counter, sound }
    }

    /// The frame of a 30 fps clip due at `position`, of `frames` decoded in
    /// order: the one shown, the stale ones passed on the way.
    fn pick(position: f64, frames: usize) -> (Option<usize>, usize) {
        let mut stale = 0;
        for index in 0..frames {
            match frame_due(index as f64 * FRAME, FRAME, position) {
                Due::Stale => stale += 1,
                Due::Show => return (Some(index), stale),
                Due::Wait(_) => return (None, stale),
            }
        }
        (None, stale)
    }

    #[test]
    fn the_sound_clock_picks_the_frame_and_the_counter_does_not_lead() {
        let mut clock = PlayerClock::holding(2000.0);
        clock.run_from(2000.0, Pace::Sound, reading(50.0, Some(0.0)));
        let position = clock.position_ms(reading(50.9, Some(0.05)));
        assert!((position - 2050.0).abs() < 1e-6, "50 ms played, whatever the counter says: {position}");
        assert_eq!(pick(position - 2000.0, 10), (Some(1), 1), "frame 0 is stale, frame 1 shows");
        let Due::Wait(wait) = frame_due(2.0 * FRAME, FRAME, position - 2000.0) else { panic!("frame 2 waits") };
        assert!((wait - (2.0 * FRAME - 50.0)).abs() < 1e-6, "{wait}");
    }

    #[test]
    fn a_pause_holds_and_a_run_on_the_counter_goes_on_from_there() {
        let mut clock = PlayerClock::holding(0.0);
        clock.run_from(0.0, Pace::Counter, reading(10.0, None));
        assert!((clock.position_ms(reading(10.5, None)) - 500.0).abs() < 1e-6);
        clock.pause(reading(11.0, None));
        assert!(!clock.running());
        assert!((clock.position_ms(reading(99.0, None)) - 1000.0).abs() < 1e-6, "held");
        clock.run_from(1000.0, Pace::Counter, reading(99.0, None));
        assert!((clock.position_ms(reading(99.25, None)) - 1250.0).abs() < 1e-6);
    }

    #[test]
    fn a_new_sound_device_starting_at_zero_does_not_move_the_picture() {
        let mut clock = PlayerClock::holding(0.0);
        clock.run_from(0.0, Pace::Sound, reading(100.0, Some(0.0)));
        assert!((clock.position_ms(reading(103.0, Some(3.0))) - 3000.0).abs() < 1e-6);
        // The device is gone: no sound reading, the counter carries the run.
        let carried = clock.position_ms(reading(103.1, None));
        assert!((carried - 3100.0).abs() < 1e-6, "{carried}");
        // A new device, its clock at zero.
        clock.repace(Pace::Sound, reading(103.2, Some(0.0)));
        assert!((clock.position_ms(reading(103.2, Some(0.0))) - 3200.0).abs() < 1e-6, "no jump back to zero");
        assert!((clock.position_ms(reading(103.7, Some(0.5))) - 3700.0).abs() < 1e-6, "and the new device leads");
    }

    #[test]
    fn muting_moves_the_run_to_the_counter_without_a_jump() {
        let mut clock = PlayerClock::holding(0.0);
        clock.run_from(0.0, Pace::Sound, reading(5.0, Some(0.0)));
        assert!((clock.position_ms(reading(6.0, Some(1.0))) - 1000.0).abs() < 1e-6);
        clock.repace(Pace::Counter, reading(6.01, None));
        assert!((clock.position_ms(reading(6.01, None)) - 1010.0).abs() < 1e-6);
        assert!((clock.position_ms(reading(7.01, None)) - 2010.0).abs() < 1e-6);
    }

    #[test]
    fn a_frame_waits_shows_then_goes_stale() {
        assert_eq!(frame_due(100.0, FRAME, 90.0), Due::Wait(10.0));
        assert_eq!(frame_due(100.0, FRAME, 100.0), Due::Show);
        assert_eq!(frame_due(100.0, FRAME, 100.0 + FRAME), Due::Stale);
    }
}
