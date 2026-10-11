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

/// A pulse from `rest` to `peak` and back, `cycles` times, ending at `rest`.
pub(super) fn pulse_animation(
    device: &IDCompositionDevice,
    rest: f32,
    peak: f32,
    period: Duration,
    cycles: u32,
) -> Result<IDCompositionAnimation, Error> {
    build(device, &pulse_curve(rest, peak, period, cycles))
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
