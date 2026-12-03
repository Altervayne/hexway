//! The trials' D3D11 device: hardware, on the default adapter, made with
//! video support and multithread protected as the recorder's is, since
//! Media Foundation's own threads use it too. One DXGI device manager on it
//! is shared by the source reader and the sink writer, so a frame stays on
//! the GPU from the decoder to the encoder: each decoded texture is copied,
//! cropped, into a texture of its own the encoder reads.

// -- Windows Imports --
use windows::Win32::Foundation::HMODULE;
use windows::Win32::Graphics::Direct3D::{D3D_DRIVER_TYPE_HARDWARE, D3D_FEATURE_LEVEL_11_0, D3D_FEATURE_LEVEL_11_1};
use windows::Win32::Graphics::Direct3D11::{
    D3D11_BIND_RENDER_TARGET, D3D11_BIND_SHADER_RESOURCE, D3D11_BOX, D3D11_CREATE_DEVICE_BGRA_SUPPORT,
    D3D11_CREATE_DEVICE_VIDEO_SUPPORT, D3D11_SDK_VERSION, D3D11_TEXTURE2D_DESC, D3D11_USAGE_DEFAULT, D3D11CreateDevice,
    ID3D11Device, ID3D11DeviceContext, ID3D11Multithread, ID3D11Texture2D,
};
use windows::Win32::Graphics::Dxgi::Common::DXGI_SAMPLE_DESC;
use windows::Win32::Media::MediaFoundation::{
    IMF2DBuffer, IMFDXGIBuffer, IMFDXGIDeviceManager, IMFSample, MFCreateDXGIDeviceManager, MFCreateDXGISurfaceBuffer,
    MFCreateSample,
};
use windows::core::Interface;

// -- Crate Imports --
use super::Area;

/// The device, its immediate context and the manager the reader and the
/// writer share.
pub(super) struct TrialDevice {
    pub(super) device: ID3D11Device,
    pub(super) context: ID3D11DeviceContext,
    pub(super) manager: IMFDXGIDeviceManager,
}

impl TrialDevice {
    pub(super) fn new() -> windows::core::Result<TrialDevice> {
        let feature_levels = [D3D_FEATURE_LEVEL_11_1, D3D_FEATURE_LEVEL_11_0];
        let flags = D3D11_CREATE_DEVICE_BGRA_SUPPORT | D3D11_CREATE_DEVICE_VIDEO_SUPPORT;
        let (mut device, mut context) = (None, None);
        // SAFETY: valid out-params; the default adapter.
        unsafe {
            D3D11CreateDevice(
                None,
                D3D_DRIVER_TYPE_HARDWARE,
                HMODULE::default(),
                flags,
                Some(&feature_levels),
                D3D11_SDK_VERSION,
                Some(&mut device),
                None,
                Some(&mut context),
            )
        }?;
        let (Some(device), Some(context)) = (device, context) else {
            return Err(windows::core::Error::empty());
        };
        let multithread: ID3D11Multithread = device.cast()?;
        // SAFETY: a flag on the live device; the previous state is not needed.
        let _ = unsafe { multithread.SetMultithreadProtected(true) };
        let (mut token, mut manager) = (0u32, None);
        // SAFETY: valid out-params, then the live device and the token the
        // manager was made with.
        let manager: IMFDXGIDeviceManager = unsafe {
            MFCreateDXGIDeviceManager(&mut token, &mut manager)?;
            let manager = manager.ok_or_else(windows::core::Error::empty)?;
            manager.ResetDevice(&device, token)?;
            manager
        };
        Ok(TrialDevice { device, context, manager })
    }
}

/// The texture a decoded GPU sample lies in, and its index there.
pub(super) fn sample_texture(sample: &IMFSample) -> windows::core::Result<(ID3D11Texture2D, u32)> {
    // SAFETY: the sample's first buffer, a DXGI buffer from a reader on the
    // device manager; the texture is returned owned.
    unsafe {
        let buffer: IMFDXGIBuffer = sample.GetBufferByIndex(0)?.cast()?;
        let mut raw = std::ptr::null_mut();
        buffer.GetResource(&ID3D11Texture2D::IID, &mut raw)?;
        Ok((ID3D11Texture2D::from_raw(raw), buffer.GetSubresourceIndex()?))
    }
}

/// Crops of decoded frames, each into a texture of its own, of the
/// decoder's format. A texture is never reused: the sink writer and the
/// encoder hold a sample for as long as they need it (B-frames and
/// look-ahead hold several), and a texture rewritten while held would put a
/// later frame's picture under an earlier frame's time.
pub(super) struct Cropper {
    description: D3D11_TEXTURE2D_DESC,
    area: Area,
}

impl Cropper {
    /// A cropper for `area` of frames like `source`.
    pub(super) fn new(source: &ID3D11Texture2D, area: Area) -> Cropper {
        let mut found = D3D11_TEXTURE2D_DESC::default();
        // SAFETY: fills a local description of a live texture.
        unsafe { source.GetDesc(&mut found) };
        let description = D3D11_TEXTURE2D_DESC {
            Width: area.width,
            Height: area.height,
            MipLevels: 1,
            ArraySize: 1,
            Format: found.Format,
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            Usage: D3D11_USAGE_DEFAULT,
            BindFlags: (D3D11_BIND_RENDER_TARGET.0 | D3D11_BIND_SHADER_RESOURCE.0) as u32,
            CPUAccessFlags: 0,
            MiscFlags: 0,
        };
        Cropper { description, area }
    }

    /// Copy the cropper's area of `source`'s `index` into a new texture.
    pub(super) fn crop(
        &self,
        (device, context): (&ID3D11Device, &ID3D11DeviceContext),
        (source, index): (&ID3D11Texture2D, u32),
    ) -> windows::core::Result<ID3D11Texture2D> {
        let mut target = None;
        // SAFETY: a valid description and out-param; no initial data.
        unsafe { device.CreateTexture2D(&self.description, None, Some(&mut target)) }?;
        let target = target.ok_or_else(windows::core::Error::empty)?;
        let Area { left, top, width, height } = self.area;
        let region = D3D11_BOX { left, top, front: 0, right: left + width, bottom: top + height, back: 1 };
        // SAFETY: two live textures of one format on the context's device;
        // the region lies inside the source (the picture, or a part of it).
        unsafe { context.CopySubresourceRegion(&target, 0, 0, 0, 0, source, index, Some(&region)) };
        Ok(target)
    }
}

/// A sample wrapping `texture`, at `time` and lasting `duration`, in
/// 100-nanosecond units.
pub(super) fn surface_sample(texture: &ID3D11Texture2D, time: i64, duration: i64) -> windows::core::Result<IMFSample> {
    // SAFETY: a texture on the managed device, kept alive by the buffer
    // while the encoder reads it; calls on the buffer and the sample made
    // here.
    unsafe {
        let buffer = MFCreateDXGISurfaceBuffer(&ID3D11Texture2D::IID, texture, 0, false)?;
        let planes: IMF2DBuffer = buffer.cast()?;
        buffer.SetCurrentLength(planes.GetContiguousLength()?)?;
        let sample = MFCreateSample()?;
        sample.AddBuffer(&buffer)?;
        sample.SetSampleTime(time)?;
        sample.SetSampleDuration(duration)?;
        Ok(sample)
    }
}
