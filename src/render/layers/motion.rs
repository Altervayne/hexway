//! Motion as the compositor runs it. Every curve is one cubic polynomial in
//! time, which is what `IDCompositionAnimation` plays, and every animation
//! ends holding its final value, so nothing moves at idle. The compositor
//! cannot report an animated value back, so each animated property keeps its
//! start, target and timing, and `value_at` says where it is now: a motion
//! that interrupts another starts where the eye sees it, never from a jump.

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Crate Imports --
use crate::render::LogicalPoint;

// ##########
// # Timing #
// ##########

/// The shape of a motion's progress.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Easing {
    /// Fast, then settling: `1 - (1 - u)^3`.
    Decelerate,
    /// Slow, then leaving: `u^2`.
    Accelerate,
    Linear,
}

impl Easing {
    /// Progress at `u` from 0 to 1.
    pub fn progress(self, u: f32) -> f32 {
        let u = u.clamp(0.0, 1.0);
        match self {
            Easing::Decelerate => 1.0 - (1.0 - u).powi(3),
            Easing::Accelerate => u * u,
            Easing::Linear => u,
        }
    }
}

/// How long a motion takes, after how long a wait, and its easing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Timing {
    pub duration: Duration,
    pub delay: Duration,
    pub easing: Easing,
}

impl Timing {
    pub const fn new(milliseconds: u64, easing: Easing) -> Timing {
        Timing {
            duration: Duration::from_millis(milliseconds),
            delay: Duration::ZERO,
            easing,
        }
    }

    /// The same motion, after `milliseconds`.
    pub const fn after(self, milliseconds: u64) -> Timing {
        Timing {
            delay: Duration::from_millis(milliseconds),
            ..self
        }
    }

    /// The same motion, lasting `seconds`.
    pub(super) fn with_duration(self, seconds: f32) -> Timing {
        Timing {
            duration: Duration::from_secs_f32(seconds),
            ..self
        }
    }

    /// Whether the motion is instant.
    pub(in crate::render) fn is_instant(self) -> bool {
        self.duration.is_zero() && self.delay.is_zero()
    }
}

/// How much Hexway animates: fully; fades only, at their full length, with
/// nothing travelling, slides and glides landing at once; or not at all.
/// With animations off every timed motion lands at once, the caret holds
/// still, and the sweep is skipped.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MotionScale {
    Full,
    Reduced,
    Off,
}

impl MotionScale {
    /// The timing a motion actually runs with.
    pub fn apply(self, timing: Timing) -> Timing {
        match self {
            MotionScale::Full | MotionScale::Reduced => timing,
            MotionScale::Off => Timing {
                duration: Duration::ZERO,
                delay: Duration::ZERO,
                easing: timing.easing,
            },
        }
    }

    /// Whether things move from place to place: only at full motion.
    pub fn travels(self) -> bool {
        self == MotionScale::Full
    }

    /// How far a motion travels: as asked, or nowhere when nothing moves.
    pub fn travel(self, offset: LogicalPoint) -> LogicalPoint {
        match self {
            MotionScale::Full => offset,
            MotionScale::Reduced | MotionScale::Off => LogicalPoint { x: 0.0, y: 0.0 },
        }
    }
}

// ##########
// # Curves #
// ##########

/// One cubic segment of a compositor animation: from `begin` seconds, the value
/// is `constant + linear t + quadratic t^2 + cubic t^3`, `t` measured from
/// `begin`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct CubicSegment {
    pub(super) begin: f64,
    pub(super) constant: f32,
    pub(super) linear: f32,
    pub(super) quadratic: f32,
    pub(super) cubic: f32,
}

/// A compositor animation: its segments, then the time it ends and the value
/// it holds from then on.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Curve {
    pub(super) segments: Vec<CubicSegment>,
    pub(super) end: f64,
    pub(super) end_value: f32,
}

/// The curve from `from` to `to` with `timing`: a leading constant segment for
/// a delay, then the easing as one cubic.
pub(super) fn curve(from: f32, to: f32, timing: Timing) -> Curve {
    let delay = timing.delay.as_secs_f64();
    let duration = timing.duration.as_secs_f32().max(f32::EPSILON);
    let change = to - from;
    let mut segments = Vec::with_capacity(2);
    if delay > 0.0 {
        segments.push(constant_segment(0.0, from));
    }
    let (linear, quadratic, cubic) = match timing.easing {
        Easing::Decelerate => (
            3.0 * change / duration,
            -3.0 * change / duration.powi(2),
            change / duration.powi(3),
        ),
        Easing::Accelerate => (0.0, change / duration.powi(2), 0.0),
        Easing::Linear => (change / duration, 0.0, 0.0),
    };
    segments.push(CubicSegment {
        begin: delay,
        constant: from,
        linear,
        quadratic,
        cubic,
    });
    Curve {
        segments,
        end: delay + f64::from(duration),
        end_value: to,
    }
}

/// A pulse: `cycles` breaths from `rest` up to `peak` (decelerating) and back
/// (accelerating), each `period` long, ending held at `rest`.
pub(super) fn pulse_curve(rest: f32, peak: f32, period: Duration, cycles: u32) -> Curve {
    let half = (period.as_secs_f32() / 2.0).max(f32::EPSILON);
    let mut segments = Vec::with_capacity(cycles as usize * 2);
    for cycle in 0..cycles {
        let begin = f64::from(cycle) * f64::from(half) * 2.0;
        let up = curve(
            rest,
            peak,
            Timing::new(0, Easing::Decelerate).with_duration(half),
        );
        let down = curve(
            peak,
            rest,
            Timing::new(0, Easing::Accelerate).with_duration(half),
        );
        for (offset, part) in [(0.0, up), (f64::from(half), down)] {
            segments.extend(part.segments.into_iter().map(|segment| CubicSegment {
                begin: begin + offset + segment.begin,
                ..segment
            }));
        }
    }
    Curve {
        segments,
        end: f64::from(cycles) * f64::from(half) * 2.0,
        end_value: rest,
    }
}

/// A segment that holds `value` from `begin`.
pub(super) fn constant_segment(begin: f64, value: f32) -> CubicSegment {
    CubicSegment {
        begin,
        constant: value,
        linear: 0.0,
        quadratic: 0.0,
        cubic: 0.0,
    }
}

/// The value a curve has at `seconds`.
#[cfg(test)]
pub(super) fn curve_value(curve: &Curve, seconds: f64) -> f32 {
    if seconds >= curve.end {
        return curve.end_value;
    }
    let segment = curve
        .segments
        .iter()
        .rev()
        .find(|segment| seconds >= segment.begin)
        .unwrap_or(&curve.segments[0]);
    let t = (seconds - segment.begin) as f32;
    segment.constant + segment.linear * t + segment.quadratic * t * t + segment.cubic * t * t * t
}

// #########
// # Tween #
// #########

/// One property's motion: where it started, where it goes, when, and how.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::render) struct Tween {
    pub(in crate::render) from: f32,
    pub(in crate::render) to: f32,
    pub(in crate::render) start: Instant,
    pub(in crate::render) timing: Timing,
}

impl Tween {
    /// A property at rest at `value`.
    pub(in crate::render) fn resting(value: f32, now: Instant) -> Tween {
        Tween {
            from: value,
            to: value,
            start: now,
            timing: Timing::new(0, Easing::Linear),
        }
    }

    /// How long the property still moves after `now`.
    pub(in crate::render) fn remaining(&self, now: Instant) -> Duration {
        let end = self.start + self.timing.delay + self.timing.duration;
        end.saturating_duration_since(now)
    }

    /// Where the property is at `now`.
    pub(in crate::render) fn value_at(&self, now: Instant) -> f32 {
        let elapsed = now.saturating_duration_since(self.start);
        if elapsed < self.timing.delay {
            return self.from;
        }
        let running = elapsed - self.timing.delay;
        if running >= self.timing.duration || self.timing.duration.is_zero() {
            return self.to;
        }
        let u = running.as_secs_f32() / self.timing.duration.as_secs_f32();
        self.from + (self.to - self.from) * self.timing.easing.progress(u)
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{Easing, MotionScale, Timing, Tween, curve, curve_value};
    use std::time::{Duration, Instant};

    #[test]
    fn each_cubic_reproduces_its_easing() {
        for easing in [Easing::Decelerate, Easing::Accelerate, Easing::Linear] {
            let timing = Timing::new(200, easing);
            let drawn = curve(0.0, 10.0, timing);
            for step in 0..=10 {
                let u = step as f32 / 10.0;
                let expected = 10.0 * easing.progress(u);
                let actual = curve_value(&drawn, f64::from(u) * 0.2);
                assert!(
                    (expected - actual).abs() < 1e-3,
                    "{easing:?} at {u}: {actual}"
                );
            }
            assert_eq!(drawn.end_value, 10.0);
        }
    }

    #[test]
    fn a_delay_holds_the_start_value() {
        let drawn = curve(1.0, 0.0, Timing::new(300, Easing::Accelerate).after(200));
        assert_eq!(drawn.segments.len(), 2);
        assert_eq!(curve_value(&drawn, 0.1), 1.0);
        assert!((curve_value(&drawn, 0.35) - 0.75).abs() < 1e-3);
        assert!((drawn.end - 0.5).abs() < 1e-6);
    }

    #[test]
    fn a_tween_reports_where_it_is_mid_flight_so_a_retarget_starts_there() {
        let start = Instant::now();
        let tween = Tween {
            from: 0.0,
            to: 1.0,
            start,
            timing: Timing::new(100, Easing::Linear),
        };
        let midway = tween.value_at(start + Duration::from_millis(50));
        assert!((midway - 0.5).abs() < 1e-3);
        let retarget = Tween {
            from: midway,
            to: 0.0,
            start: start + Duration::from_millis(50),
            timing: Timing::new(150, Easing::Accelerate),
        };
        assert!((retarget.value_at(start + Duration::from_millis(50)) - 0.5).abs() < 1e-3);
        assert_eq!(tween.value_at(start + Duration::from_secs(1)), 1.0);
    }

    #[test]
    fn reduced_keeps_every_fade_s_length_and_moves_nothing() {
        let timing = Timing::new(200, Easing::Decelerate).after(50);
        assert_eq!(MotionScale::Reduced.apply(timing), timing, "fades keep their length");
        let offset = crate::render::LogicalPoint { x: 0.0, y: 8.0 };
        assert_eq!(MotionScale::Full.travel(offset), offset);
        assert_eq!(MotionScale::Reduced.travel(offset), crate::render::LogicalPoint { x: 0.0, y: 0.0 });
        assert!(MotionScale::Full.travels() && !MotionScale::Reduced.travels() && !MotionScale::Off.travels());
    }

    #[test]
    fn a_tween_says_how_long_it_still_moves() {
        let start = Instant::now();
        let tween = Tween { from: 0.0, to: 1.0, start, timing: Timing::new(100, Easing::Linear).after(20) };
        assert_eq!(tween.remaining(start), Duration::from_millis(120));
        assert_eq!(tween.remaining(start + Duration::from_millis(70)), Duration::from_millis(50));
        assert_eq!(tween.remaining(start + Duration::from_secs(1)), Duration::ZERO);
    }

    #[test]
    fn animations_off_makes_every_motion_instant() {
        let timing = MotionScale::Off.apply(Timing::new(200, Easing::Decelerate).after(50));
        assert!(timing.is_instant());
        assert_eq!(
            MotionScale::Full
                .apply(Timing::new(83, Easing::Linear))
                .duration
                .as_millis(),
            83
        );
    }

    #[test]
    fn a_pulse_breathes_three_times_and_ends_at_rest() {
        let curve = super::pulse_curve(0.0, 0.12, Duration::from_millis(900), 3);
        assert_eq!(curve.end_value, 0.0);
        assert!((curve.end - 2.7).abs() < 1e-6);
        let samples: Vec<f32> = (0..=270)
            .map(|step| super::curve_value(&curve, f64::from(step) / 100.0))
            .collect();
        let peaks = samples
            .windows(3)
            .filter(|window| window[1] > window[0] && window[1] >= window[2] && window[1] > 0.1)
            .count();
        assert_eq!(peaks, 3);
        assert!(samples.iter().all(|value| (-1e-4..=0.1201).contains(value)));
        assert!(samples.last().is_some_and(|value| value.abs() < 1e-4));
    }
}
