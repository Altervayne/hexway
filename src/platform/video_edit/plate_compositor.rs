//! The marks an export lays over its frames. Each plate is a picture of the
//! marks that show over one stretch of the output, painted elsewhere and
//! handed in as premultiplied pixels with its place on the frame; it goes
//! to the export's device once, as a Direct2D bitmap, and is drawn over
//! every frame of its stretch. Direct2D draws on the device the frames lie
//! on, into the frame's own texture, which nothing else reads until it is
//! written. Media Foundation's threads use the device too, so each drawing
//! runs inside the device's multithread lock, as the click rings' do.

// -- Windows Imports --
use windows::Win32::Graphics::Direct2D::Common::{D2D_RECT_F, D2D_SIZE_U, D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_PIXEL_FORMAT};
use windows::Win32::Graphics::Direct2D::{
    D2D1_BITMAP_OPTIONS_NONE, D2D1_BITMAP_PROPERTIES1, D2D1_DEVICE_CONTEXT_OPTIONS_NONE, D2D1_FACTORY_TYPE_MULTI_THREADED,
    D2D1_INTERPOLATION_MODE_NEAREST_NEIGHBOR, D2D1CreateFactory, ID2D1Bitmap1, ID2D1DeviceContext, ID2D1Factory1,
};
use windows::Win32::Graphics::Direct3D11::{ID3D11Multithread, ID3D11Texture2D};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::Graphics::Dxgi::IDXGIDevice;
use windows::core::Interface;

// -- Crate Imports --
use super::transcode::ExportPlate;
use super::{VideoEditFailure, VideoEditStep, failed_at, refused_at};
use crate::platform::recording::{DeviceLock, RecordingDevice, target_bitmap};

/// One plate on the device: the output stretch it covers, from and up to,
/// in 100-nanosecond units, where it lies on the frame, and its bitmap.
struct DevicePlate {
    start: i64,
    end: i64,
    place: D2D_RECT_F,
    bitmap: ID2D1Bitmap1,
}

/// The plates of an export and what draws them.
pub(super) struct PlateCompositor {
    context: ID2D1DeviceContext,
    plates: Vec<DevicePlate>,
    lock: ID3D11Multithread,
}

impl PlateCompositor {
    /// The `plates` on `device`, ready to draw over its frames.
    pub(super) fn new(device: &RecordingDevice, plates: &[ExportPlate]) -> Result<PlateCompositor, VideoEditFailure> {
        let failed = || failed_at(VideoEditStep::Plates);
        // SAFETY: a factory made here, kept alive by the device made on it.
        let factory: ID2D1Factory1 = unsafe { D2D1CreateFactory(D2D1_FACTORY_TYPE_MULTI_THREADED, None) }.map_err(failed())?;
        let dxgi_device: IDXGIDevice = device.device.cast().map_err(failed())?;
        // SAFETY: the DXGI view of the export's live device.
        let d2d_device = unsafe { factory.CreateDevice(&dxgi_device) }.map_err(failed())?;
        // SAFETY: a context on the device just made.
        let context = unsafe { d2d_device.CreateDeviceContext(D2D1_DEVICE_CONTEXT_OPTIONS_NONE) }.map_err(failed())?;
        // SAFETY: one pixel to a unit, set on the context before any drawing.
        unsafe { context.SetDpi(96.0, 96.0) };
        let lock: ID3D11Multithread = device.device.cast().map_err(failed())?;
        let plates = plates.iter().map(|plate| device_plate(&context, plate)).collect::<Result<Vec<_>, _>>()?;
        Ok(PlateCompositor { context, plates, lock })
    }

    /// Draw the plate covering output `time` over `frame`; nothing when
    /// none does.
    pub(super) fn compose(&self, frame: &ID3D11Texture2D, time: i64) -> Result<(), VideoEditFailure> {
        let Some(plate) = self.plates.iter().find(|plate| plate.start <= time && time < plate.end) else {
            return Ok(());
        };
        let target = target_bitmap(&self.context, frame).map_err(|failure| VideoEditFailure { step: VideoEditStep::Plates, code: failure.code })?;
        let _held = DeviceLock::enter(&self.lock);
        // SAFETY: a bitmap on this context's device drawn between BeginDraw
        // and EndDraw at its own size, under the device's lock; the target
        // is let go after.
        let ended = unsafe {
            self.context.SetTarget(&target);
            self.context.BeginDraw();
            self.context.DrawBitmap(&plate.bitmap, Some(&plate.place), 1.0, D2D1_INTERPOLATION_MODE_NEAREST_NEIGHBOR, None, None);
            let ended = self.context.EndDraw(None, None);
            self.context.SetTarget(None);
            ended
        };
        ended.map_err(failed_at(VideoEditStep::Plates))
    }
}

/// `plate` copied to the device behind `context`.
fn device_plate(context: &ID2D1DeviceContext, plate: &ExportPlate) -> Result<DevicePlate, VideoEditFailure> {
    let (width, height) = (plate.pixels.width(), plate.pixels.height());
    if width == 0 || height == 0 {
        return Err(refused_at(VideoEditStep::Plates));
    }
    let properties = D2D1_BITMAP_PROPERTIES1 {
        pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED },
        dpiX: 96.0,
        dpiY: 96.0,
        bitmapOptions: D2D1_BITMAP_OPTIONS_NONE,
        ..Default::default()
    };
    // SAFETY: `height` rows of `width` premultiplied BGRA pixels, a pitch
    // of `width` pixels apart, which Direct2D copies.
    let bitmap = unsafe {
        context.CreateBitmap(
            D2D_SIZE_U { width, height },
            Some(plate.pixels.bytes().as_ptr() as *const core::ffi::c_void),
            width * 4,
            &properties,
        )
    }
    .map_err(failed_at(VideoEditStep::Plates))?;
    let (left, top) = (plate.left as f32, plate.top as f32);
    let place = D2D_RECT_F { left, top, right: left + width as f32, bottom: top + height as f32 };
    Ok(DevicePlate { start: plate.start, end: plate.end, place, bitmap })
}
