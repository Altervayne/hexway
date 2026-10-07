//! A layer's body and the objects behind it: a solid body (an 8 x 8 surface of
//! one colour on a child visual a scale transform stretches, so the holder's
//! clip is never scaled with it) or a painted surface at the layer's physical
//! size, and the holder's rounded clip.

// -- Windows Imports --
use windows::Win32::Graphics::DirectComposition::{
    IDCompositionDevice, IDCompositionRectangleClip, IDCompositionScaleTransform,
    IDCompositionSurface, IDCompositionVisual,
};

// -- Crate Imports --
use super::realized::Placement;
use crate::platform::PhysicalSize;
use crate::render::Error;
use crate::render::color::Color;
use crate::render::composition::create_composition_surface;
use crate::render::device::RenderDevice;
use crate::render::frame::{FrameTarget, draw_frame};
use crate::render::geometry::{LogicalPoint, LogicalRect};
use crate::render::opacity::SurfaceOpacity;
use crate::render::render_context::draw_error;

/// The side of a solid layer's surface, in pixels.
pub(super) const SOLID_SIDE: u32 = 8;

/// What a layer shows.
pub(super) enum Body {
    Solid {
        scale: IDCompositionScaleTransform,
        surface: IDCompositionSurface,
        color: Color,
    },
    Painted {
        surface: IDCompositionSurface,
        size: PhysicalSize,
    },
}

pub(super) fn physical_size(placement: Placement) -> PhysicalSize {
    PhysicalSize {
        width: placement.width.max(1.0) as u32,
        height: placement.height.max(1.0) as u32,
    }
}

/// Round every corner of a clip by `radius` pixels.
pub(super) unsafe fn set_corner_radius(
    clip: &IDCompositionRectangleClip,
    radius: f32,
) -> Result<(), Error> {
    // SAFETY: setters on a live clip of this thread's composition device.
    unsafe {
        clip.SetTopLeftRadiusX2(radius).map_err(draw_error)?;
        clip.SetTopLeftRadiusY2(radius).map_err(draw_error)?;
        clip.SetTopRightRadiusX2(radius).map_err(draw_error)?;
        clip.SetTopRightRadiusY2(radius).map_err(draw_error)?;
        clip.SetBottomLeftRadiusX2(radius).map_err(draw_error)?;
        clip.SetBottomLeftRadiusY2(radius).map_err(draw_error)?;
        clip.SetBottomRightRadiusX2(radius).map_err(draw_error)?;
        clip.SetBottomRightRadiusY2(radius).map_err(draw_error)
    }
}

/// A solid body: an 8 x 8 surface of `color` on a scaled child visual.
pub(super) fn create_solid(
    render_device: &RenderDevice,
    holder: &IDCompositionVisual,
    color: Color,
) -> Result<Body, Error> {
    let device = render_device.composition_device();
    let side = PhysicalSize {
        width: SOLID_SIDE,
        height: SOLID_SIDE,
    };
    let surface = create_composition_surface(device, side, SurfaceOpacity::Translucent)?;
    fill_solid(render_device, &surface, color)?;
    // SAFETY: fresh objects on this thread's composition device; the child is
    // the holder's only child.
    unsafe {
        let child = device.CreateVisual().map_err(draw_error)?;
        let scale = device.CreateScaleTransform().map_err(draw_error)?;
        child.SetContent(&surface).map_err(draw_error)?;
        child.SetTransform(&scale).map_err(draw_error)?;
        holder.AddVisual(&child, false, None).map_err(draw_error)?;
        Ok(Body::Solid {
            scale,
            surface,
            color,
        })
    }
}

/// Fill a solid body's surface with `color`.
pub(super) fn fill_solid(
    render_device: &RenderDevice,
    surface: &IDCompositionSurface,
    color: Color,
) -> Result<(), Error> {
    let target = FrameTarget {
        surface,
        physical_size: PhysicalSize {
            width: SOLID_SIDE,
            height: SOLID_SIDE,
        },
        dpi: 96,
        opacity: SurfaceOpacity::Translucent,
        window_origin: LogicalPoint { x: 0.0, y: 0.0 },
    };
    let side = SOLID_SIDE as f32;
    let rect = LogicalRect {
        left: 0.0,
        top: 0.0,
        right: side,
        bottom: side,
    };
    draw_frame(
        render_device.device_context(),
        render_device,
        target,
        Color::TRANSPARENT,
        |context| context.fill_rect(rect, color),
    )
}

/// A painted body: a surface at the layer's physical size, as the holder's
/// content.
pub(super) fn create_painted(
    device: &IDCompositionDevice,
    holder: &IDCompositionVisual,
    placement: Placement,
) -> Result<Body, Error> {
    let size = physical_size(placement);
    let surface = create_composition_surface(device, size, SurfaceOpacity::Translucent)?;
    // SAFETY: a live visual and a fresh surface of the same device.
    unsafe {
        holder.SetContent(&surface).map_err(draw_error)?;
    }
    Ok(Body::Painted { surface, size })
}
