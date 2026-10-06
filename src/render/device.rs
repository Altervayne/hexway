//! The D3D11 + Direct2D + DirectComposition device, created once and owned by
//! the UI thread. Cloned COM references flow into each `WindowSurface`, so the
//! underlying device stays alive as long as any surface does. A lost device (a
//! driver reset, a removed adapter, a restarted compositor) is detected by asking
//! the devices themselves, and replaced by a new `RenderDevice` that every
//! surface rebinds to.

// -- Windows Imports --
use windows::Win32::Foundation::HMODULE;
use windows::Win32::Graphics::Direct2D::{
    D2D1CreateFactory, D2D1_DEVICE_CONTEXT_OPTIONS_NONE, D2D1_FACTORY_TYPE_SINGLE_THREADED,
    ID2D1DeviceContext, ID2D1Factory1,
};
use windows::Win32::Graphics::Direct3D::{
    D3D_DRIVER_TYPE, D3D_DRIVER_TYPE_HARDWARE, D3D_DRIVER_TYPE_WARP, D3D_FEATURE_LEVEL_11_0,
    D3D_FEATURE_LEVEL_11_1,
};
use windows::Win32::Graphics::Direct3D11::{
    D3D11CreateDevice, D3D11_CREATE_DEVICE_BGRA_SUPPORT, D3D11_SDK_VERSION, ID3D11Device,
};
use windows::Win32::Graphics::DirectComposition::{DCompositionCreateDevice, IDCompositionDevice};
use windows::Win32::Graphics::Dxgi::IDXGIDevice;
use windows::core::Interface;

// -- Crate Imports --
use super::Error;
use super::opacity::SurfaceOpacity;
use super::surface::WindowSurface;
use super::text::TextCore;
use crate::platform::{PhysicalSize, WindowHandle};

// ##########
// # Device #
// ##########

/// The shared GPU device stack. One instance is created at startup and owned by
/// the UI thread; `create_window_surface` produces a composition target per bar.
pub struct RenderDevice {
    d2d_context: ID2D1DeviceContext,
    composition_device: IDCompositionDevice,
    text_core: TextCore,
    /// Kept so `is_lost` can ask whether the GPU device was removed.
    d3d_device: ID3D11Device,
    uses_software_renderer: bool,
}

impl RenderDevice {
    pub fn new() -> Result<RenderDevice, Error> {
        let (d3d_device, driver_type) = create_d3d_device()?;
        let dxgi_device: IDXGIDevice = d3d_device
            .cast()
            .map_err(|error| Error::Direct2DInitializationFailed(hresult_code(&error)))?;

        // SAFETY: a single-threaded D2D factory bound to the D3D device's DXGI side.
        let d2d_factory: ID2D1Factory1 =
            unsafe { D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None) }
                .map_err(|error| Error::Direct2DInitializationFailed(hresult_code(&error)))?;
        // SAFETY: `dxgi_device` is the valid DXGI view of the D3D device.
        let d2d_device = unsafe { d2d_factory.CreateDevice(&dxgi_device) }
            .map_err(|error| Error::Direct2DInitializationFailed(hresult_code(&error)))?;
        // SAFETY: a device context on a freshly created D2D device.
        let d2d_context =
            unsafe { d2d_device.CreateDeviceContext(D2D1_DEVICE_CONTEXT_OPTIONS_NONE) }
                .map_err(|error| Error::Direct2DInitializationFailed(hresult_code(&error)))?;

        // SAFETY: a composition device bound to the same DXGI device.
        let composition_device: IDCompositionDevice =
            unsafe { DCompositionCreateDevice(&dxgi_device) }
                .map_err(|error| Error::CompositionInitializationFailed(hresult_code(&error)))?;

        let text_core = TextCore::new()?;

        Ok(RenderDevice {
            d2d_context,
            composition_device,
            text_core,
            d3d_device,
            uses_software_renderer: driver_type == D3D_DRIVER_TYPE_WARP,
        })
    }

    /// Whether the device is lost and must be replaced: the GPU device reports a
    /// removal reason, or the composition device is no longer valid. Asking the
    /// devices also catches a lost composition device, which no draw error names.
    pub fn is_lost(&self) -> bool {
        // SAFETY: two state queries on live devices owned by this thread.
        let removed = unsafe { self.d3d_device.GetDeviceRemovedReason() }.is_err();
        let composition_valid = unsafe { self.composition_device.CheckDeviceState() }
            .is_ok_and(|valid| valid.as_bool());
        removed || !composition_valid
    }

    /// Whether the device fell back to the WARP software renderer.
    pub fn uses_software_renderer(&self) -> bool {
        self.uses_software_renderer
    }

    pub(super) fn device_context(&self) -> &ID2D1DeviceContext {
        &self.d2d_context
    }

    pub(super) fn composition_device(&self) -> &IDCompositionDevice {
        &self.composition_device
    }

    /// The shared text core, threaded into each frame's `RenderContext`.
    pub fn text_core(&self) -> &TextCore {
        &self.text_core
    }

    /// Create the composition target and a staged surface for a window. The
    /// window shows nothing until the surface's first frame.
    pub fn create_window_surface(
        &self,
        window: WindowHandle,
        physical_size: PhysicalSize,
        dpi: u32,
        opacity: SurfaceOpacity,
    ) -> Result<WindowSurface, Error> {
        WindowSurface::new(
            &self.d2d_context,
            &self.composition_device,
            window,
            physical_size,
            dpi,
            opacity,
        )
    }
}

// ###########
// # Helpers #
// ###########

/// Create a hardware D3D11 device, falling back to the WARP software renderer,
/// and say which one it is.
fn create_d3d_device() -> Result<(ID3D11Device, D3D_DRIVER_TYPE), Error> {
    create_d3d_device_of_type(D3D_DRIVER_TYPE_HARDWARE)
        .map(|device| (device, D3D_DRIVER_TYPE_HARDWARE))
        .or_else(|_| {
            create_d3d_device_of_type(D3D_DRIVER_TYPE_WARP)
                .map(|device| (device, D3D_DRIVER_TYPE_WARP))
        })
}

fn create_d3d_device_of_type(driver_type: D3D_DRIVER_TYPE) -> Result<ID3D11Device, Error> {
    let feature_levels = [D3D_FEATURE_LEVEL_11_1, D3D_FEATURE_LEVEL_11_0];
    let mut device: Option<ID3D11Device> = None;
    // SAFETY: out-params are valid; BGRA support is required for D2D interop.
    unsafe {
        D3D11CreateDevice(
            None,
            driver_type,
            HMODULE::default(),
            D3D11_CREATE_DEVICE_BGRA_SUPPORT,
            Some(&feature_levels),
            D3D11_SDK_VERSION,
            Some(&mut device),
            None,
            None,
        )
    }
    .map_err(|error| Error::DeviceCreationFailed(hresult_code(&error)))?;
    device.ok_or(Error::DeviceCreationFailed(0))
}

/// Extract the raw `HRESULT` code from a windows-rs error for our error variants.
pub(super) fn hresult_code(error: &windows::core::Error) -> u32 {
    error.code().0 as u32
}
