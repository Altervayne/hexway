//! One layer as composition objects: a holder visual carrying the layer's
//! place, its rounded clip and its opacity, and either a solid body (an 8 x 8
//! surface of one colour stretched by a scale transform on a child visual, so
//! the clip is never scaled with it) or a painted surface at the layer's
//! physical size. Each animated property keeps its tween, so a change that
//! interrupts a motion starts from where the eye sees it; a pulse that only
//! moves keeps playing.

// -- Std Imports --
use std::time::Instant;

// -- Windows Imports --
use windows::Win32::Graphics::DirectComposition::{
    DCOMPOSITION_BITMAP_INTERPOLATION_MODE_NEAREST_NEIGHBOR, IDCompositionEffectGroup,
    IDCompositionRectangleClip, IDCompositionRotateTransform, IDCompositionVisual,
};

// -- Crate Imports --
use super::animation::animate_property;
use super::bodies::{Body, create_painted, create_solid, fill_solid, physical_size};
use super::motion::{MotionScale, Timing, Tween};
use super::spec::{LayerContent, LayerMotion, LayerSpec};
use crate::render::Error;
use crate::render::color::Color;
use crate::render::device::RenderDevice;
use crate::render::frame::{FrameTarget, draw_frame};
use crate::render::geometry::{DpiScale, LogicalPoint};
use crate::render::opacity::SurfaceOpacity;
use crate::render::render_context::{RenderContext, draw_error};

/// A layer's resting place in physical pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Placement {
    pub(super) x: f32,
    pub(super) y: f32,
    pub(super) width: f32,
    pub(super) height: f32,
    pub(super) radius: f32,
}

impl Placement {
    /// Where `spec` rests at `scale`, on whole device pixels, its window
    /// coordinates moved by the window's content `origin`.
    pub(super) fn of(spec: &LayerSpec, scale: DpiScale, origin: LogicalPoint) -> Placement {
        let pixels = |logical: f32| scale.logical_to_physical(logical) as f32;
        let bounds = spec.bounds;
        let (left, top) = (bounds.left + origin.x, bounds.top + origin.y);
        let (right, bottom) = (bounds.right + origin.x, bounds.bottom + origin.y);
        Placement {
            x: pixels(left),
            y: pixels(top),
            width: pixels(right) - pixels(left),
            height: pixels(bottom) - pixels(top),
            radius: spec.corner_radius * scale.logical_to_physical(100.0) as f32 / 100.0,
        }
    }
}

/// One realized layer.
pub(super) struct RealizedLayer {
    pub(super) spec: LayerSpec,
    pub(super) holder: IDCompositionVisual,
    pub(super) effect: IDCompositionEffectGroup,
    pub(super) clip: IDCompositionRectangleClip,
    pub(super) body: Body,
    pub(super) x: Tween,
    pub(super) y: Tween,
    pub(super) width: Tween,
    pub(super) height: Tween,
    pub(super) opacity: Tween,
    /// The blink, pulse, sweep or spin generation last started.
    pub(super) generation: Option<u64>,
    /// The turn a spinning layer takes about its centre, made on its first
    /// spin.
    pub(super) rotation: Option<IDCompositionRotateTransform>,
    /// When a spinning layer shows, set on its first spin.
    pub(super) shown_at: Option<Instant>,
}

impl RealizedLayer {
    /// Create the layer's objects, invisible until `settle` places it.
    pub(super) fn create(
        render_device: &RenderDevice,
        spec: &LayerSpec,
        placement: Placement,
        now: Instant,
    ) -> Result<RealizedLayer, Error> {
        let device = render_device.composition_device();
        // SAFETY: fresh objects on this thread's composition device, wired
        // into one holder visual.
        let (holder, effect, clip) = unsafe {
            let holder = device.CreateVisual().map_err(draw_error)?;
            let effect = device.CreateEffectGroup().map_err(draw_error)?;
            let clip = device.CreateRectangleClip().map_err(draw_error)?;
            effect.SetOpacity2(0.0).map_err(draw_error)?;
            holder.SetEffect(&effect).map_err(draw_error)?;
            holder.SetClip(&clip).map_err(draw_error)?;
            holder
                .SetBitmapInterpolationMode(DCOMPOSITION_BITMAP_INTERPOLATION_MODE_NEAREST_NEIGHBOR)
                .map_err(draw_error)?;
            (holder, effect, clip)
        };
        let body = match spec.content {
            LayerContent::Solid(color) => create_solid(render_device, &holder, color)?,
            LayerContent::Painted => create_painted(device, &holder, placement)?,
        };
        Ok(RealizedLayer {
            spec: *spec,
            holder,
            effect,
            clip,
            body,
            x: Tween::resting(placement.x, now),
            y: Tween::resting(placement.y, now),
            width: Tween::resting(placement.width, now),
            height: Tween::resting(placement.height, now),
            opacity: Tween::resting(0.0, now),
            generation: None,
            rotation: None,
            shown_at: None,
        })
    }

    /// Whether `spec` can be realized by this layer's objects.
    pub(super) fn holds(&self, spec: &LayerSpec) -> bool {
        matches!(
            (&self.body, spec.content),
            (Body::Solid { .. }, LayerContent::Solid(_))
                | (Body::Painted { .. }, LayerContent::Painted)
        )
    }

    /// Bring the layer to `spec`, arriving the way its motion says. Returns
    /// whether a painted layer needs painting.
    pub(super) fn settle(
        &mut self,
        render_device: &RenderDevice,
        spec: &LayerSpec,
        placement: Placement,
        created: bool,
        motion_scale: MotionScale,
        now: Instant,
    ) -> Result<bool, Error> {
        let device = render_device.composition_device();
        let generation = match spec.motion {
            LayerMotion::Blink { generation, .. }
            | LayerMotion::Sweep { generation, .. }
            | LayerMotion::Pulse { generation, .. }
            | LayerMotion::Spin { generation, .. } => Some(generation),
            _ => None,
        };
        let changed = created
            || spec.bounds != self.spec.bounds
            || spec.opacity != self.spec.opacity
            || spec.corner_radius != self.spec.corner_radius
            || spec.content != self.spec.content
            || generation != self.generation;
        let breath_kept = !created && moves_only(&self.spec, spec);
        let mut needs_paint = created || spec.dirty;
        if let (Body::Solid { surface, color, .. }, LayerContent::Solid(new_color)) =
            (&mut self.body, spec.content)
        {
            if *color != new_color {
                fill_solid(render_device, surface, new_color)?;
                *color = new_color;
            }
        }
        if let Body::Painted { size, .. } = &self.body {
            let wanted = physical_size(placement);
            if *size != wanted {
                self.body = create_painted(device, &self.holder, placement)?;
                needs_paint = true;
            }
        }
        self.spec = *spec;
        if !changed {
            return Ok(needs_paint);
        }
        self.generation = generation;
        self.move_to(device, placement, spec.motion, created, motion_scale, now)?;
        if !breath_kept {
            self.fade_to(device, spec, created, motion_scale, now)?;
        }
        Ok(needs_paint)
    }

    /// Fade out over `timing` from the opacity it has now, as it leaves its
    /// scene; returns when the fade is done.
    pub(super) fn fade_out(
        &mut self,
        render_device: &RenderDevice,
        timing: Timing,
        now: Instant,
    ) -> Result<Instant, Error> {
        let from = self.opacity.value_at(now);
        let effect = &self.effect;
        // SAFETY: setters on live objects of this thread's composition device.
        unsafe {
            animate_property(
                render_device.composition_device(),
                from,
                0.0,
                timing,
                |value| effect.SetOpacity2(value),
                |animation| effect.SetOpacity(animation),
            )?;
        }
        self.opacity = Tween { from, to: 0.0, start: now, timing };
        Ok(now + self.opacity.remaining(now))
    }

    /// Paint a painted layer through `paint`, in window coordinates.
    pub(super) fn paint(
        &self,
        render_device: &RenderDevice,
        dpi: u32,
        paint: &mut dyn FnMut(&mut RenderContext<'_>) -> Result<(), Error>,
    ) -> Result<(), Error> {
        let Body::Painted { surface, size } = &self.body else {
            return Ok(());
        };
        let target = FrameTarget {
            surface,
            physical_size: *size,
            dpi,
            opacity: SurfaceOpacity::Translucent,
            window_origin: LogicalPoint {
                x: self.spec.bounds.left,
                y: self.spec.bounds.top,
            },
        };
        draw_frame(
            render_device.device_context(),
            render_device,
            target,
            Color::TRANSPARENT,
            paint,
        )
    }
}

/// Whether `spec` only moves a pulse that `previous` already plays: the
/// same breath, strength, corners and content. The compositor keeps its
/// phase, so it moves without starting over.
fn moves_only(previous: &LayerSpec, spec: &LayerSpec) -> bool {
    matches!(spec.motion, LayerMotion::Pulse { .. })
        && spec.motion == previous.motion
        && spec.opacity == previous.opacity
        && spec.corner_radius == previous.corner_radius
        && spec.content == previous.content
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::moves_only;
    use crate::render::{LayerKey, LayerMotion, LayerSpec, LogicalRect};
    use std::time::Duration;

    fn breathing(left: f32, generation: u64) -> LayerSpec {
        let bounds = LogicalRect { left, top: 4.0, right: left + 12.0, bottom: 16.0 };
        let motion = LayerMotion::Pulse { peak: 0.55, cycles: u32::MAX, period: Duration::from_millis(1600), generation };
        LayerSpec::painted(LayerKey(27), bounds, false).with_motion(motion)
    }

    #[test]
    fn a_pulse_that_only_moves_keeps_its_phase_and_any_other_change_starts_it_over() {
        assert!(moves_only(&breathing(100.0, 1), &breathing(140.0, 1)), "moved: kept");
        assert!(!moves_only(&breathing(100.0, 1), &breathing(140.0, 2)), "a new breath starts over");
        assert!(!moves_only(&breathing(100.0, 1), &breathing(100.0, 1).with_opacity(0.0)), "a new strength");
        let still = breathing(100.0, 1).with_motion(LayerMotion::None);
        assert!(!moves_only(&breathing(100.0, 1), &still), "no longer breathing");
        assert!(!moves_only(&still, &breathing(140.0, 1)), "starting to breathe");
        let slower = breathing(140.0, 1).with_motion(LayerMotion::Pulse { peak: 0.55, cycles: 3, period: Duration::from_millis(900), generation: 1 });
        assert!(!moves_only(&breathing(100.0, 1), &slower), "another rhythm");
    }
}
