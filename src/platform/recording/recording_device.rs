//! The recorder's own D3D11 device, on the graphics adapter that shows the
//! recorded screen, so its frames never cross adapters and the encoder on a
//! two-GPU laptop is the one beside them. Never Hexway's render device: that
//! one and its context belong to the UI thread. The device is made with
//! video support for the encoder, and multithread protected, since Media
//! Foundation's own threads use it too.

// -- Windows Imports --
use windows::Win32::Foundation::{HMODULE, POINT};
use windows::Win32::Graphics::Direct3D::{D3D_DRIVER_TYPE_UNKNOWN, D3D_FEATURE_LEVEL_11_0, D3D_FEATURE_LEVEL_11_1};
use windows::Win32::Graphics::Direct3D11::{
    D3D11_BIND_RENDER_TARGET, D3D11_BIND_SHADER_RESOURCE, D3D11_CREATE_DEVICE_BGRA_SUPPORT,
    D3D11_CREATE_DEVICE_VIDEO_SUPPORT, D3D11_SDK_VERSION, D3D11_TEXTURE2D_DESC, D3D11_USAGE_DEFAULT,
    D3D11CreateDevice, ID3D11Device, ID3D11DeviceContext, ID3D11Multithread, ID3D11Texture2D,
};
use windows::Win32::Graphics::Dxgi::Common::{DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_SAMPLE_DESC};
use windows::Win32::Graphics::Dxgi::{CreateDXGIFactory1, IDXGIAdapter1, IDXGIFactory1};
use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, HMONITOR, MONITOR_DEFAULTTONULL, MONITORINFO, MonitorFromPoint};
use windows::core::Interface;

// -- Crate Imports --
use super::super::monitor::ScreenRectangle;
use super::{RecordingFailure, RecordingStep, failed_at, refused_at};

/// The monitor whose bounds are exactly `screen`; a screen that is gone, or
/// no longer at those bounds, is refused.
pub(super) fn monitor_of(screen: ScreenRectangle) -> Result<HMONITOR, RecordingFailure> {
    let centre = POINT { x: screen.left + screen.width() / 2, y: screen.top + screen.height() / 2 };
    // SAFETY: a lookup by point; no handle is owned.
    let monitor = unsafe { MonitorFromPoint(centre, MONITOR_DEFAULTTONULL) };
    if monitor.is_invalid() {
        return Err(refused_at(RecordingStep::Screen));
    }
    let mut information = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    // SAFETY: a valid monitor and a sized structure for the answer.
    let read = unsafe { GetMonitorInfoW(monitor, &mut information) }.as_bool();
    let bounds = information.rcMonitor;
    let same = (bounds.left, bounds.top, bounds.right, bounds.bottom) == (screen.left, screen.top, screen.right, screen.bottom);
    if read && same { Ok(monitor) } else { Err(refused_at(RecordingStep::Screen)) }
}

/// Whether a screen is still attached at exactly the bounds `screen`.
pub fn screen_present(screen: ScreenRectangle) -> bool {
    monitor_of(screen).is_ok()
}

/// The recorder's device and its immediate context, used only on the
/// recording thread.
pub(super) struct RecordingDevice {
    pub(super) device: ID3D11Device,
    pub(super) context: ID3D11DeviceContext,
}

impl RecordingDevice {
    /// A device on the adapter that shows `monitor`.
    pub(super) fn for_monitor(monitor: HMONITOR) -> Result<RecordingDevice, RecordingFailure> {
        let adapter = adapter_showing(monitor)?;
        let feature_levels = [D3D_FEATURE_LEVEL_11_1, D3D_FEATURE_LEVEL_11_0];
        let flags = D3D11_CREATE_DEVICE_BGRA_SUPPORT | D3D11_CREATE_DEVICE_VIDEO_SUPPORT;
        let mut device: Option<ID3D11Device> = None;
        let mut context: Option<ID3D11DeviceContext> = None;
        // SAFETY: an adapter this function holds and valid out-params; an
        // explicit adapter takes the unknown driver type.
        unsafe {
            D3D11CreateDevice(
                &adapter,
                D3D_DRIVER_TYPE_UNKNOWN,
                HMODULE::default(),
                flags,
                Some(&feature_levels),
                D3D11_SDK_VERSION,
                Some(&mut device),
                None,
                Some(&mut context),
            )
        }
        .map_err(failed_at(RecordingStep::Device))?;
        let (Some(device), Some(context)) = (device, context) else {
            return Err(refused_at(RecordingStep::Device));
        };
        let multithread: ID3D11Multithread = device.cast().map_err(failed_at(RecordingStep::Device))?;
        // SAFETY: a flag on the live device; the previous state it returns
        // is not needed.
        let _ = unsafe { multithread.SetMultithreadProtected(true) };
        Ok(RecordingDevice { device, context })
    }

    /// A texture of `width` by `height` that a frame's crop is copied into
    /// and the encoder reads.
    pub(super) fn frame_texture(&self, width: u32, height: u32) -> Result<ID3D11Texture2D, RecordingFailure> {
        let description = D3D11_TEXTURE2D_DESC {
            Width: width,
            Height: height,
            MipLevels: 1,
            ArraySize: 1,
            Format: DXGI_FORMAT_B8G8R8A8_UNORM,
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            Usage: D3D11_USAGE_DEFAULT,
            BindFlags: (D3D11_BIND_RENDER_TARGET.0 | D3D11_BIND_SHADER_RESOURCE.0) as u32,
            CPUAccessFlags: 0,
            MiscFlags: 0,
        };
        let mut texture: Option<ID3D11Texture2D> = None;
        // SAFETY: a valid description and out-param; no initial data.
        unsafe { self.device.CreateTexture2D(&description, None, Some(&mut texture)) }
            .map_err(failed_at(RecordingStep::Textures))?;
        texture.ok_or(refused_at(RecordingStep::Textures))
    }

    /// Windows' code for why the device was lost; none while it works.
    pub(super) fn lost_reason(&self) -> Option<u32> {
        // SAFETY: a state query on the live device.
        unsafe { self.device.GetDeviceRemovedReason() }.err().map(|error| error.code().0 as u32)
    }
}

/// The adapter one of whose outputs is `monitor`.
fn adapter_showing(monitor: HMONITOR) -> Result<IDXGIAdapter1, RecordingFailure> {
    // SAFETY: a factory created and dropped here.
    let factory = unsafe { CreateDXGIFactory1::<IDXGIFactory1>() }.map_err(failed_at(RecordingStep::Adapter))?;
    let mut adapter_index = 0;
    // SAFETY: an enumeration that ends with an error when the index runs out.
    while let Ok(adapter) = unsafe { factory.EnumAdapters1(adapter_index) } {
        let mut output_index = 0;
        // SAFETY: as above, for the adapter's outputs.
        while let Ok(output) = unsafe { adapter.EnumOutputs(output_index) } {
            // SAFETY: reads the output's description.
            if unsafe { output.GetDesc() }.is_ok_and(|description| description.Monitor == monitor) {
                return Ok(adapter);
            }
            output_index += 1;
        }
        adapter_index += 1;
    }
    Err(refused_at(RecordingStep::Adapter))
}
