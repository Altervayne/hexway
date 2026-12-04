//! The trials' D3D11 device: the recorder's kind, on the default adapter.
//! One DXGI device manager on it is shared by the source reader and the
//! sink writer, so a frame stays on the GPU from the decoder to the
//! encoder: each decoded texture is copied, cropped, into a texture of its
//! own the encoder reads.

// -- Windows Imports --
use windows::Win32::Graphics::Direct3D11::{
    D3D11_BIND_RENDER_TARGET, D3D11_BIND_SHADER_RESOURCE, D3D11_BOX, D3D11_TEXTURE2D_DESC, D3D11_USAGE_DEFAULT,
    ID3D11Device, ID3D11DeviceContext, ID3D11Texture2D,
};
use windows::Win32::Graphics::Dxgi::Common::DXGI_SAMPLE_DESC;
use windows::Win32::Media::MediaFoundation::{IMF2DBuffer, IMFDXGIDeviceManager, IMFSample, MFCreateDXGISurfaceBuffer, MFCreateSample};
use windows::core::{HRESULT, Interface};

// -- Crate Imports --
use super::Area;
use crate::platform::recording::RecordingDevice;
pub(super) use crate::platform::video_edit::source::sample_texture;

/// The device, its immediate context and the manager the reader and the
/// writer share.
pub(super) struct TrialDevice {
    pub(super) device: ID3D11Device,
    pub(super) context: ID3D11DeviceContext,
    pub(super) manager: IMFDXGIDeviceManager,
}

impl TrialDevice {
    pub(super) fn new() -> windows::core::Result<TrialDevice> {
        let made = RecordingDevice::default_adapter().map_err(|failure| windows::core::Error::from(HRESULT(failure.code as i32)))?;
        let manager = made.manager()?;
        Ok(TrialDevice { device: made.device, context: made.context, manager })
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
