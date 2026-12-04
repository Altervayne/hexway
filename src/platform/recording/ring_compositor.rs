//! The click rings drawn into a recording's frames. Direct2D draws on the
//! recorder's own device, so the frames never leave it, into textures of
//! its own: the clean frame is copied into the next of them and the rings
//! drawn over the copy, never over a texture the encoder may still be
//! reading. Its textures are taken in turn, as the clean ones are, so one
//! held is drawn over again only after as many more frames. Media
//! Foundation's threads use the device too, so the copy and the drawing run
//! inside the device's multithread lock. A ring and its halo fade as one, in
//! a layer of the ring's opacity, so the halo never shows through the ring.
//! A dashed ring's stroke is made once for each dash it is drawn with, kept
//! by its dash and gap to a sixteenth of a line, and drawn again from there.

// -- Std Imports --
use std::mem::ManuallyDrop;

// -- Windows Imports --
use windows::Win32::Graphics::Direct2D::Common::{D2D_RECT_F, D2D1_ALPHA_MODE_IGNORE, D2D1_COLOR_F, D2D1_PIXEL_FORMAT};
use windows::Win32::Graphics::Direct2D::{
    D2D1_ANTIALIAS_MODE_PER_PRIMITIVE, D2D1_BITMAP_OPTIONS_CANNOT_DRAW, D2D1_BITMAP_OPTIONS_TARGET,
    D2D1_BITMAP_PROPERTIES1, D2D1_CAP_STYLE_FLAT, D2D1_DASH_STYLE_CUSTOM, D2D1_DASH_STYLE_SOLID,
    D2D1_DEVICE_CONTEXT_OPTIONS_NONE, D2D1_ELLIPSE, D2D1_FACTORY_TYPE_MULTI_THREADED, D2D1_LAYER_OPTIONS1_NONE,
    D2D1_LAYER_PARAMETERS1, D2D1_LINE_JOIN_MITER, D2D1_STROKE_STYLE_PROPERTIES1, D2D1_STROKE_TRANSFORM_TYPE_NORMAL,
    D2D1CreateFactory, ID2D1Bitmap1, ID2D1DeviceContext, ID2D1Factory1, ID2D1Layer, ID2D1SolidColorBrush,
    ID2D1StrokeStyle1,
};
use windows::Win32::Graphics::Direct3D11::{ID3D11DeviceContext, ID3D11Multithread, ID3D11Texture2D};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::Graphics::Dxgi::{IDXGIDevice, IDXGISurface};
use windows::core::Interface;
use windows_numerics::{Matrix3x2, Vector2};

// -- Crate Imports --
use super::recording_device::RecordingDevice;
use super::{RecordingFailure, RecordingStep, failed_at};

/// The colours of the rings, straight red, green, blue and alpha from 0 to 1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RingInk {
    pub ring: [f32; 4],
    /// The wider line beneath each ring.
    pub halo: [f32; 4],
}

/// One ring to draw, in the frame's pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RingMark {
    pub centre: (f32, f32),
    /// The radius of its line's middle.
    pub radius: f32,
    /// The ring's line width, and its halo's.
    pub line: f32,
    pub halo: f32,
    /// How opaque the ring and its halo are, from 0 to 1.
    pub opacity: f32,
    /// A dashed ring's dash and gap along its line, in pixels.
    pub dash: Option<(f32, f32)>,
}

/// The rings' own textures and what draws on them.
pub(super) struct RingCompositor {
    factory: ID2D1Factory1,
    context: ID2D1DeviceContext,
    ring_brush: ID2D1SolidColorBrush,
    halo_brush: ID2D1SolidColorBrush,
    solid: ID2D1StrokeStyle1,
    /// The dashed strokes made so far, by their dash and gap in sixteenths
    /// of a line.
    dashed: Vec<((u32, u32), ID2D1StrokeStyle1)>,
    /// Each texture, with the bitmap Direct2D draws on it through.
    outputs: Vec<(ID3D11Texture2D, ID2D1Bitmap1)>,
    /// The output the next frame is drawn into.
    next: usize,
    lock: ID3D11Multithread,
}

/// A device's multithread lock, held until dropped, so Direct2D's run of
/// calls on the device's context is not interleaved with Media Foundation's.
pub(in crate::platform) struct DeviceLock<'lock>(&'lock ID3D11Multithread);

impl<'lock> DeviceLock<'lock> {
    pub(in crate::platform) fn enter(lock: &'lock ID3D11Multithread) -> DeviceLock<'lock> {
        // SAFETY: the lock of the live device, left in `drop` on every path.
        unsafe { lock.Enter() };
        DeviceLock(lock)
    }
}

impl Drop for DeviceLock<'_> {
    fn drop(&mut self) {
        // SAFETY: left once, after the one `enter`.
        unsafe { self.0.Leave() };
    }
}

impl RingCompositor {
    /// Draw rings in `ink` over frames of `width` by `height` on `device`,
    /// in `slots` textures taken in turn.
    pub(super) fn new(device: &RecordingDevice, (width, height): (u32, u32), ink: RingInk, slots: usize) -> Result<RingCompositor, RecordingFailure> {
        // SAFETY: a factory made and owned here.
        let factory: ID2D1Factory1 =
            unsafe { D2D1CreateFactory(D2D1_FACTORY_TYPE_MULTI_THREADED, None) }.map_err(failed_at(RecordingStep::Rings))?;
        let dxgi_device: IDXGIDevice = device.device.cast().map_err(failed_at(RecordingStep::Rings))?;
        // SAFETY: the DXGI view of the recorder's live device.
        let d2d_device = unsafe { factory.CreateDevice(&dxgi_device) }.map_err(failed_at(RecordingStep::Rings))?;
        // SAFETY: a context on the device just made.
        let context = unsafe { d2d_device.CreateDeviceContext(D2D1_DEVICE_CONTEXT_OPTIONS_NONE) }.map_err(failed_at(RecordingStep::Rings))?;
        // SAFETY: one pixel to a unit, set on the context before any drawing.
        unsafe { context.SetDpi(96.0, 96.0) };
        let brush = |[r, g, b, a]: [f32; 4]| {
            // SAFETY: a plain brush on the live context.
            unsafe { context.CreateSolidColorBrush(&D2D1_COLOR_F { r, g, b, a }, None) }.map_err(failed_at(RecordingStep::Rings))
        };
        let (ring_brush, halo_brush) = (brush(ink.ring)?, brush(ink.halo)?);
        let solid = stroke_style(&factory, None)?;
        let lock: ID3D11Multithread = device.device.cast().map_err(failed_at(RecordingStep::Rings))?;
        let outputs = (0..slots)
            .map(|_| {
                let texture = device.frame_texture(width, height)?;
                let bitmap = target_bitmap(&context, &texture)?;
                Ok((texture, bitmap))
            })
            .collect::<Result<Vec<_>, RecordingFailure>>()?;
        Ok(RingCompositor { factory, context, ring_brush, halo_brush, solid, dashed: Vec::new(), outputs, next: 0, lock })
    }

    /// `clean` copied into the next output with `marks` drawn over it, a
    /// halo beneath each ring; the output drawn.
    pub(super) fn compose(
        &mut self,
        device_context: &ID3D11DeviceContext,
        clean: &ID3D11Texture2D,
        marks: &[RingMark],
    ) -> Result<&ID3D11Texture2D, RecordingFailure> {
        let slot = self.next;
        self.next = (slot + 1) % self.outputs.len();
        let (texture, bitmap) = self.outputs[slot].clone();
        let lock = self.lock.clone();
        let _held = DeviceLock::enter(&lock);
        // SAFETY: two textures of one size and format on the recorder's
        // device, under its lock.
        unsafe { device_context.CopyResource(&texture, clean) };
        // SAFETY: a bitmap made on this context, drawn between BeginDraw and
        // EndDraw and let go as the target after, under the device's lock.
        unsafe {
            self.context.SetTarget(&bitmap);
            self.context.BeginDraw();
        }
        let drawn = marks.iter().try_for_each(|mark| self.draw(mark));
        // SAFETY: closes the drawing begun above, whatever was drawn.
        let ended = unsafe { self.context.EndDraw(None, None) }.map_err(failed_at(RecordingStep::Rings));
        // SAFETY: lets go of the target, so the bitmap is not held between frames.
        unsafe { self.context.SetTarget(None) };
        drawn.and(ended)?;
        Ok(&self.outputs[slot].0)
    }

    /// Draw `mark`: its halo, then its ring, faded together in a layer of
    /// its opacity.
    fn draw(&mut self, mark: &RingMark) -> Result<(), RecordingFailure> {
        let ellipse = D2D1_ELLIPSE { point: Vector2 { X: mark.centre.0, Y: mark.centre.1 }, radiusX: mark.radius, radiusY: mark.radius };
        let reach = mark.radius + mark.halo.max(mark.line) / 2.0 + 1.0;
        let (x, y) = mark.centre;
        let parameters = D2D1_LAYER_PARAMETERS1 {
            contentBounds: D2D_RECT_F { left: x - reach, top: y - reach, right: x + reach, bottom: y + reach },
            geometricMask: ManuallyDrop::new(None),
            maskAntialiasMode: D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
            maskTransform: Matrix3x2::identity(),
            opacity: mark.opacity.clamp(0.0, 1.0),
            opacityBrush: ManuallyDrop::new(None),
            layerOptions: D2D1_LAYER_OPTIONS1_NONE,
        };
        let strokes = [(self.halo_brush.clone(), mark.halo), (self.ring_brush.clone(), mark.line)]
            .map(|(brush, width)| self.stroke_for(mark.dash, width).map(|style| (brush, width, style)));
        // SAFETY: a layer on the context whose drawing `compose` began, with
        // Direct2D managing its resources; no mask or brush is held by the
        // parameters, and the layer is popped below on every path.
        unsafe { self.context.PushLayer(&parameters, None::<&ID2D1Layer>) };
        let drawn = strokes.into_iter().try_for_each(|stroke| {
            let (brush, width, style) = stroke?;
            // SAFETY: the brushes and styles were made on this context's
            // factory, inside the layer pushed above.
            unsafe { self.context.DrawEllipse(&ellipse, &brush, width, &style) };
            Ok(())
        });
        // SAFETY: pops the layer pushed above.
        unsafe { self.context.PopLayer() };
        drawn
    }

    /// The stroke for a line `width` wide with `dash`, made the first time
    /// it is asked for; the solid one without.
    fn stroke_for(&mut self, dash: Option<(f32, f32)>, width: f32) -> Result<ID2D1StrokeStyle1, RecordingFailure> {
        let Some((dash, gap)) = dash.filter(|_| width > 0.0) else {
            return Ok(self.solid.clone());
        };
        // A dash pattern is measured in line widths, so each line has its own.
        let sixteenths = |length: f32| (length / width * 16.0).round().max(1.0) as u32;
        let key = (sixteenths(dash), sixteenths(gap));
        if let Some((_, style)) = self.dashed.iter().find(|(made, _)| *made == key) {
            return Ok(style.clone());
        }
        let style = stroke_style(&self.factory, Some(&[key.0 as f32 / 16.0, key.1 as f32 / 16.0]))?;
        self.dashed.push((key, style.clone()));
        Ok(style)
    }
}

/// A stroke with flat caps, solid or with `dashes` in line widths.
fn stroke_style(factory: &ID2D1Factory1, dashes: Option<&[f32]>) -> Result<ID2D1StrokeStyle1, RecordingFailure> {
    let properties = D2D1_STROKE_STYLE_PROPERTIES1 {
        startCap: D2D1_CAP_STYLE_FLAT,
        endCap: D2D1_CAP_STYLE_FLAT,
        dashCap: D2D1_CAP_STYLE_FLAT,
        lineJoin: D2D1_LINE_JOIN_MITER,
        miterLimit: 10.0,
        dashStyle: if dashes.is_some() { D2D1_DASH_STYLE_CUSTOM } else { D2D1_DASH_STYLE_SOLID },
        dashOffset: 0.0,
        transformType: D2D1_STROKE_TRANSFORM_TYPE_NORMAL,
    };
    // SAFETY: a plain resource from a valid factory; the dashes outlive the call.
    unsafe { factory.CreateStrokeStyle(&properties, dashes) }.map_err(failed_at(RecordingStep::Rings))
}

/// A bitmap Direct2D draws into `texture` through, a pixel to a unit.
pub(in crate::platform) fn target_bitmap(context: &ID2D1DeviceContext, texture: &ID3D11Texture2D) -> Result<ID2D1Bitmap1, RecordingFailure> {
    let surface: IDXGISurface = texture.cast().map_err(failed_at(RecordingStep::Rings))?;
    let properties = D2D1_BITMAP_PROPERTIES1 {
        pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_IGNORE },
        dpiX: 96.0,
        dpiY: 96.0,
        bitmapOptions: D2D1_BITMAP_OPTIONS_TARGET | D2D1_BITMAP_OPTIONS_CANNOT_DRAW,
        ..Default::default()
    };
    // SAFETY: the surface of a render-target texture on the context's device.
    unsafe { context.CreateBitmapFromDxgiSurface(&surface, Some(&properties as *const _)) }.map_err(failed_at(RecordingStep::Rings))
}
