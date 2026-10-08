//! How a realized layer arrives at rest: its place, size and clip, then its
//! opacity, each from where it is now (or from where its motion says it
//! starts) to where the spec rests, with the compositor running the motion. A
//! blink or a sweep runs its own animation.

// -- Std Imports --
use std::time::Instant;

// -- Windows Imports --
use windows::Win32::Graphics::DirectComposition::IDCompositionDevice;

// -- Crate Imports --
use super::animation::{animate_property, animation, blink_animation, pulse_animation};
use super::bodies::{Body, SOLID_SIDE, set_corner_radius};
use super::motion::{Easing, MotionScale, Timing, Tween};
use super::realized::{Placement, RealizedLayer};
use super::spec::{LayerMotion, LayerSpec};
use crate::render::Error;
use crate::render::render_context::draw_error;

impl RealizedLayer {
    /// Place, size and clip the layer.
    pub(super) fn move_to(
        &mut self,
        device: &IDCompositionDevice,
        placement: Placement,
        motion: LayerMotion,
        created: bool,
        motion_scale: MotionScale,
        now: Instant,
    ) -> Result<(), Error> {
        let (start_x, start_y, start_width, start_height, timing) = match motion {
            LayerMotion::From { offset, timing, .. } => {
                let scale = placement.width / self.spec.bounds.width().max(f32::EPSILON);
                (
                    placement.x + offset.x * scale,
                    placement.y + offset.y * scale,
                    placement.width,
                    placement.height,
                    timing,
                )
            }
            LayerMotion::Rise(timing) if created => (
                placement.x,
                placement.y + placement.height,
                placement.width,
                0.0,
                timing,
            ),
            LayerMotion::Glide(timing) if !created => (
                self.x.value_at(now),
                self.y.value_at(now),
                self.width.value_at(now),
                self.height.value_at(now),
                timing,
            ),
            _ => (
                placement.x,
                placement.y,
                placement.width,
                placement.height,
                Timing::new(0, Easing::Linear),
            ),
        };
        let timing = motion_scale.apply(timing);
        let holder = &self.holder;
        let clip = &self.clip;
        // SAFETY: setters on live objects of this thread's composition device.
        unsafe {
            animate_property(
                device,
                start_x,
                placement.x,
                timing,
                |value| holder.SetOffsetX2(value),
                |animation| holder.SetOffsetX(animation),
            )?;
            animate_property(
                device,
                start_y,
                placement.y,
                timing,
                |value| holder.SetOffsetY2(value),
                |animation| holder.SetOffsetY(animation),
            )?;
            animate_property(
                device,
                start_width,
                placement.width,
                timing,
                |value| clip.SetRight2(value),
                |animation| clip.SetRight(animation),
            )?;
            animate_property(
                device,
                start_height,
                placement.height,
                timing,
                |value| clip.SetBottom2(value),
                |animation| clip.SetBottom(animation),
            )?;
            set_corner_radius(clip, placement.radius)?;
            if let Body::Solid { scale, .. } = &self.body {
                let side = SOLID_SIDE as f32;
                scale
                    .SetScaleX2(start_width.max(placement.width) / side)
                    .map_err(draw_error)?;
                scale
                    .SetScaleY2(start_height.max(placement.height) / side)
                    .map_err(draw_error)?;
            }
        }
        self.x = tween(start_x, placement.x, timing, now);
        self.y = tween(start_y, placement.y, timing, now);
        self.width = tween(start_width, placement.width, timing, now);
        self.height = tween(start_height, placement.height, timing, now);
        Ok(())
    }

    /// Bring the opacity to rest, or run the blink or the sweep.
    pub(super) fn fade_to(
        &mut self,
        device: &IDCompositionDevice,
        spec: &LayerSpec,
        created: bool,
        motion_scale: MotionScale,
        now: Instant,
    ) -> Result<(), Error> {
        let effect = &self.effect;
        let off = motion_scale == MotionScale::Off;
        // SAFETY: setters on live objects of this thread's composition device.
        unsafe {
            match spec.motion {
                LayerMotion::Blink {
                    half_period,
                    steady_after,
                    ..
                } if !off => {
                    let blink = blink_animation(device, half_period, steady_after)?;
                    effect.SetOpacity(&blink).map_err(draw_error)?;
                    self.opacity = Tween::resting(1.0, now);
                    return Ok(());
                }
                LayerMotion::Pulse {
                    peak,
                    cycles,
                    period,
                    ..
                } if !off => {
                    let pulse = pulse_animation(device, spec.opacity, peak, period, cycles)?;
                    effect.SetOpacity(&pulse).map_err(draw_error)?;
                    self.opacity = Tween::resting(spec.opacity, now);
                    return Ok(());
                }
                LayerMotion::Sweep { grow, fade, .. } if !off => {
                    if let Body::Solid { scale, .. } = &self.body {
                        let full = self.width.to / SOLID_SIDE as f32;
                        scale
                            .SetScaleX(&animation(device, 0.0, full, grow)?)
                            .map_err(draw_error)?;
                    }
                    let delayed = fade.after(grow.duration.as_millis() as u64);
                    effect
                        .SetOpacity(&animation(device, 1.0, spec.opacity, delayed)?)
                        .map_err(draw_error)?;
                    self.opacity = Tween::resting(spec.opacity, now);
                    return Ok(());
                }
                _ => {}
            }
            let (start, timing) = match spec.motion {
                LayerMotion::From {
                    opacity, timing, ..
                } => (opacity, timing),
                LayerMotion::Glide(timing) if !created => (self.opacity.value_at(now), timing),
                _ => (spec.opacity, Timing::new(0, Easing::Linear)),
            };
            let timing = motion_scale.apply(timing);
            animate_property(
                device,
                start,
                spec.opacity,
                timing,
                |value| effect.SetOpacity2(value),
                |animation| effect.SetOpacity(animation),
            )?;
            self.opacity = tween(start, spec.opacity, timing, now);
        }
        Ok(())
    }
}

fn tween(from: f32, to: f32, timing: Timing, start: Instant) -> Tween {
    Tween {
        from,
        to,
        start,
        timing,
    }
}
