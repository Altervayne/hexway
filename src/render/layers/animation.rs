//! Turning curves into compositor animations and setting them on a property.
//! An instant change sets the value; a timed one builds an animation that ends
//! holding its target, so the compositor stops composing once it is done.

// -- Std Imports --
use std::time::Duration;

// -- Windows Imports --
use windows::Win32::Graphics::DirectComposition::{IDCompositionAnimation, IDCompositionDevice};

// -- Crate Imports --
use super::motion::{Curve, Timing, constant_segment, curve, pulse_curve};
use crate::render::Error;
use crate::render::render_context::draw_error;

/// The compositor animation from `from` to `to` with `timing`.
pub(super) fn animation(
    device: &IDCompositionDevice,
    from: f32,
    to: f32,
    timing: Timing,
) -> Result<IDCompositionAnimation, Error> {
    build(device, &curve(from, to, timing))
}

/// Build the compositor animation that plays `curve`.
fn build(device: &IDCompositionDevice, curve: &Curve) -> Result<IDCompositionAnimation, Error> {
    // SAFETY: a fresh animation on the composition device of this thread; the
    // segments are added in increasing begin order, then closed by `End`.
    unsafe {
        let animation = device.CreateAnimation().map_err(draw_error)?;
        for segment in &curve.segments {
            animation
                .AddCubic(
                    segment.begin,
                    segment.constant,
                    segment.linear,
                    segment.quadratic,
                    segment.cubic,
                )
                .map_err(draw_error)?;
        }
        animation
            .End(curve.end, curve.end_value)
            .map_err(draw_error)?;
        Ok(animation)
    }
}

/// Move a property from `from` to `to` with `timing`: set at once when the
/// timing is instant or nothing changes, animated otherwise.
pub(in crate::render) fn animate_property(
    device: &IDCompositionDevice,
    from: f32,
    to: f32,
    timing: Timing,
    set_value: impl FnOnce(f32) -> windows::core::Result<()>,
    set_animation: impl FnOnce(&IDCompositionAnimation) -> windows::core::Result<()>,
) -> Result<(), Error> {
    if timing.is_instant() || (from - to).abs() < f32::EPSILON {
        return set_value(to).map_err(draw_error);
    }
    let animation = build(device, &curve(from, to, timing))?;
    set_animation(&animation).map_err(draw_error)
}

/// A pulse from `rest` to `peak` and back, `cycles` times, ending at `rest`:
/// one breath, repeated, so its size does not grow with its cycles.
pub(super) fn pulse_animation(
    device: &IDCompositionDevice,
    rest: f32,
    peak: f32,
    period: Duration,
    cycles: u32,
) -> Result<IDCompositionAnimation, Error> {
    let plan = pulse_plan(rest, peak, period, cycles);
    // SAFETY: as in `build`; the repeat covers the one breath before it, and
    // `End` stops it.
    unsafe {
        let animation = device.CreateAnimation().map_err(draw_error)?;
        for segment in &plan.breath.segments {
            animation
                .AddCubic(segment.begin, segment.constant, segment.linear, segment.quadratic, segment.cubic)
                .map_err(draw_error)?;
        }
        if let Some((begin, length)) = plan.repeat {
            animation.AddRepeat(begin, length).map_err(draw_error)?;
        }
        animation.End(plan.end, rest).map_err(draw_error)?;
        Ok(animation)
    }
}

/// A pulse as the compositor plays it: one breath, the repeat of it that
/// follows (where it begins, and how much before that it plays again), and
/// when it ends at rest.
#[derive(Debug, PartialEq)]
struct PulsePlan {
    breath: Curve,
    repeat: Option<(f64, f64)>,
    end: f64,
}

/// The plan of `cycles` breaths from `rest` to `peak` and back, each
/// `period` long: none ends at once, one plays alone, more repeat the first.
fn pulse_plan(rest: f32, peak: f32, period: Duration, cycles: u32) -> PulsePlan {
    let breath = pulse_curve(rest, peak, period, cycles.min(1));
    let repeat = (cycles > 1).then_some((breath.end, breath.end));
    let end = breath.end * f64::from(cycles.max(1));
    PulsePlan { breath, repeat, end }
}

/// A spin: still until `delay`, then a full turn in degrees every `period`,
/// `turns` times, ending unturned.
pub(super) fn spin_animation(
    device: &IDCompositionDevice,
    period: Duration,
    turns: u32,
    delay: Duration,
) -> Result<IDCompositionAnimation, Error> {
    let period = period.as_secs_f64().max(f64::EPSILON);
    let delay = delay.as_secs_f64();
    let degrees_per_second = (360.0 / period) as f32;
    // SAFETY: as in `build`; the repeat covers the one turn before it, and
    // `End` stops it.
    unsafe {
        let animation = device.CreateAnimation().map_err(draw_error)?;
        if delay > 0.0 {
            animation
                .AddCubic(0.0, 0.0, 0.0, 0.0, 0.0)
                .map_err(draw_error)?;
        }
        animation
            .AddCubic(delay, 0.0, degrees_per_second, 0.0, 0.0)
            .map_err(draw_error)?;
        animation
            .AddRepeat(delay + period, period)
            .map_err(draw_error)?;
        animation
            .End(delay + period * f64::from(turns.max(1)), 0.0)
            .map_err(draw_error)?;
        Ok(animation)
    }
}

/// A blink: on for `half_period`, off for the next, repeating, then steady on
/// from `steady_after`. The repeat is bounded by its end.
pub(super) fn blink_animation(
    device: &IDCompositionDevice,
    half_period: Duration,
    steady_after: Duration,
) -> Result<IDCompositionAnimation, Error> {
    let half = half_period.as_secs_f64();
    // SAFETY: as in `build`; the repeat covers the two segments before it, and
    // `End` stops it.
    unsafe {
        let animation = device.CreateAnimation().map_err(draw_error)?;
        for segment in [constant_segment(0.0, 1.0), constant_segment(half, 0.0)] {
            animation
                .AddCubic(segment.begin, segment.constant, 0.0, 0.0, 0.0)
                .map_err(draw_error)?;
        }
        animation
            .AddRepeat(2.0 * half, 2.0 * half)
            .map_err(draw_error)?;
        animation
            .End(steady_after.as_secs_f64(), 1.0)
            .map_err(draw_error)?;
        Ok(animation)
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::super::motion::{curve_value, pulse_curve};
    use super::{PulsePlan, pulse_plan};
    use std::time::Duration;

    const PERIOD: Duration = Duration::from_millis(900);

    /// The value the compositor plays at `seconds`: the breath, its repeat
    /// folded back onto it, then rest from the end.
    fn played(plan: &PulsePlan, seconds: f64) -> f32 {
        if seconds >= plan.end {
            return plan.breath.end_value;
        }
        let at = match plan.repeat {
            Some((begin, length)) if seconds >= begin => begin - length + (seconds - begin) % length,
            _ => seconds,
        };
        curve_value(&plan.breath, at)
    }

    #[test]
    fn a_repeated_breath_plays_as_the_breaths_written_out() {
        let plan = pulse_plan(0.0, 0.12, PERIOD, 3);
        let written = pulse_curve(0.0, 0.12, PERIOD, 3);
        assert_eq!(plan.breath, pulse_curve(0.0, 0.12, PERIOD, 1), "one breath");
        let (begin, length) = plan.repeat.expect("a repeat");
        assert!((begin - 0.9).abs() < 1e-6 && (length - 0.9).abs() < 1e-6, "repeating the breath before it");
        assert!((plan.end - written.end).abs() < 1e-6);
        for step in 0..=300 {
            let seconds = f64::from(step) / 100.0;
            let (repeated, expected) = (played(&plan, seconds), curve_value(&written, seconds));
            assert!((repeated - expected).abs() < 1e-4, "at {seconds}: {repeated} for {expected}");
        }
    }

    #[test]
    fn one_breath_plays_alone_none_ends_at_once_and_the_most_end_after_a_year() {
        let once = pulse_plan(1.0, 0.55, PERIOD, 1);
        assert_eq!((once.breath.clone(), once.repeat), (pulse_curve(1.0, 0.55, PERIOD, 1), None));
        assert!((once.end - 0.9).abs() < 1e-6);
        let none = pulse_plan(1.0, 0.55, PERIOD, 0);
        assert!(none.breath.segments.is_empty() && none.repeat.is_none() && none.end == 0.0);
        assert_eq!(played(&none, 0.0), 1.0, "at rest");
        let endless = pulse_plan(1.0, 0.55, Duration::from_millis(1600), u32::MAX);
        assert!(endless.end.is_finite() && endless.end > 365.0 * 24.0 * 3600.0);
        assert_eq!(endless.breath.segments.len(), pulse_curve(1.0, 0.55, PERIOD, 1).segments.len(), "its size stays one breath");
    }
}
