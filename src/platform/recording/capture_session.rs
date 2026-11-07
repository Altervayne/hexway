//! One screen captured through Windows.Graphics.Capture: the capture item
//! for the monitor, a free-threaded frame pool of two buffers on the
//! recorder's device, and its session. Free-threaded, the pool needs no
//! dispatcher queue, and no frame handler is set: the recording thread takes
//! the newest frame itself at each tick, so nothing runs on a pool thread and
//! no object crosses threads. The cursor is drawn into the frames when asked.
//! The capture border is asked off; Windows may refuse, which costs nothing
//! but the yellow outline. The item's `Closed` event, which comes when the
//! screen goes, only sets a flag the thread reads; its handler is removed on
//! this thread before the item is released, whichever way the capture ends.

// -- Std Imports --
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

// -- Windows Imports --
use windows::Foundation::TypedEventHandler;
use windows::Graphics::Capture::{
    Direct3D11CaptureFrame, Direct3D11CaptureFramePool, GraphicsCaptureItem, GraphicsCaptureSession,
};
use windows::Graphics::DirectX::Direct3D11::IDirect3DDevice;
use windows::Graphics::DirectX::DirectXPixelFormat;
use windows::Graphics::SizeInt32;
use windows::Win32::Graphics::Direct3D11::ID3D11Texture2D;
use windows::Win32::Graphics::Dxgi::IDXGIDevice;
use windows::Win32::Graphics::Gdi::HMONITOR;
use windows::Win32::System::WinRT::Direct3D11::{CreateDirect3D11DeviceFromDXGIDevice, IDirect3DDxgiInterfaceAccess};
use windows::Win32::System::WinRT::Graphics::Capture::IGraphicsCaptureItemInterop;
use windows::core::{IInspectable, Interface, factory};

// -- Crate Imports --
use super::recording_device::RecordingDevice;
use super::{RecordingFailure, RecordingStep, failed_at};

/// The buffers the pool holds: one the thread reads while the next arrives.
const POOL_BUFFERS: i32 = 2;

/// A running capture of one screen. Field order is drop order: the watch,
/// and with it the item, goes last.
pub(super) struct CaptureSession {
    session: GraphicsCaptureSession,
    pool: Direct3D11CaptureFramePool,
    size: SizeInt32,
    watch: ClosedWatch,
}

/// The capture item and the handler on its `Closed` event, removed before
/// the item is released.
struct ClosedWatch {
    item: GraphicsCaptureItem,
    token: i64,
    closed: Arc<AtomicBool>,
}

impl ClosedWatch {
    fn on(item: GraphicsCaptureItem) -> Result<ClosedWatch, RecordingFailure> {
        let closed = Arc::new(AtomicBool::new(false));
        let raised = Arc::clone(&closed);
        let handler = TypedEventHandler::<GraphicsCaptureItem, IInspectable>::new(move |_, _| {
            raised.store(true, Ordering::SeqCst);
            Ok(())
        });
        let token = item.Closed(&handler).map_err(failed_at(RecordingStep::Capture))?;
        Ok(ClosedWatch { item, token, closed })
    }
}

impl Drop for ClosedWatch {
    fn drop(&mut self) {
        if let Err(error) = self.item.RemoveClosed(self.token) {
            eprintln!("hexway: the recorded screen's watch could not be removed (hresult 0x{:08X})", error.code().0 as u32);
        }
    }
}

/// A frame taken from the pool, returned to it when dropped.
pub(super) struct CapturedFrame {
    frame: Direct3D11CaptureFrame,
    pub(super) texture: ID3D11Texture2D,
    /// The screen's size changed since the capture began: it was rescaled,
    /// rotated or given another resolution.
    pub(super) resized: bool,
    /// When the frame was composed, on the performance counter in
    /// 100-nanosecond units, when Windows says.
    pub(super) composed: Option<i64>,
}

impl Drop for CapturedFrame {
    fn drop(&mut self) {
        // Closing hands the buffer back to the pool at once.
        let _ = self.frame.Close();
    }
}

impl CaptureSession {
    /// Start capturing `monitor` onto `device`, with the cursor when
    /// `pointer` is set.
    pub(super) fn start(device: &RecordingDevice, monitor: HMONITOR, pointer: bool) -> Result<CaptureSession, RecordingFailure> {
        let interop =
            factory::<GraphicsCaptureItem, IGraphicsCaptureItemInterop>().map_err(failed_at(RecordingStep::Capture))?;
        // SAFETY: a monitor handle just looked up; the item holds no pointer
        // to it.
        let item: GraphicsCaptureItem =
            unsafe { interop.CreateForMonitor(monitor) }.map_err(failed_at(RecordingStep::Capture))?;
        let size = item.Size().map_err(failed_at(RecordingStep::Capture))?;
        let watch = ClosedWatch::on(item)?;
        let item = &watch.item;
        let dxgi_device: IDXGIDevice = device.device.cast().map_err(failed_at(RecordingStep::Capture))?;
        // SAFETY: the DXGI view of the recorder's live device.
        let inspectable =
            unsafe { CreateDirect3D11DeviceFromDXGIDevice(&dxgi_device) }.map_err(failed_at(RecordingStep::Capture))?;
        let capture_device: IDirect3DDevice = inspectable.cast().map_err(failed_at(RecordingStep::Capture))?;
        let pool = Direct3D11CaptureFramePool::CreateFreeThreaded(
            &capture_device,
            DirectXPixelFormat::B8G8R8A8UIntNormalized,
            POOL_BUFFERS,
            size,
        )
        .map_err(failed_at(RecordingStep::Capture))?;
        let session = pool.CreateCaptureSession(item).map_err(failed_at(RecordingStep::Capture))?;
        if let Err(error) = session.SetIsCursorCaptureEnabled(pointer) {
            eprintln!(
                "hexway: the recording cannot choose whether the pointer shows (hresult 0x{:08X})",
                error.code().0 as u32
            );
        }
        // Refused before Windows 11 and for some unpackaged programs: the
        // border then shows, and nothing else changes.
        let _ = session.SetIsBorderRequired(false);
        session.StartCapture().map_err(failed_at(RecordingStep::Capture))?;
        Ok(CaptureSession { session, pool, size, watch })
    }

    /// Whether the captured screen is gone: unplugged, or turned off.
    pub(super) fn is_closed(&self) -> bool {
        self.watch.closed.load(Ordering::SeqCst)
    }

    /// The captured screen's width and height in physical pixels.
    pub(super) fn size(&self) -> (u32, u32) {
        (self.size.Width.max(0) as u32, self.size.Height.max(0) as u32)
    }

    /// The newest frame that arrived since the last call, when one did; the
    /// older ones go back to the pool unread.
    pub(super) fn newest_frame(&self) -> Result<Option<CapturedFrame>, RecordingFailure> {
        let mut newest: Option<Direct3D11CaptureFrame> = None;
        loop {
            match self.pool.TryGetNextFrame() {
                Ok(frame) => {
                    if let Some(older) = newest.replace(frame) {
                        let _ = older.Close();
                    }
                }
                // An empty pool answers with no frame and no error code.
                Err(error) if error.code().is_ok() => break,
                Err(error) => return Err(failed_at(RecordingStep::Frame)(error)),
            }
        }
        let Some(frame) = newest else {
            return Ok(None);
        };
        let content = frame.ContentSize().map_err(failed_at(RecordingStep::Frame))?;
        let resized = content.Width != self.size.Width || content.Height != self.size.Height;
        let composed = frame.SystemRelativeTime().ok().map(|time| time.Duration);
        let surface = frame.Surface().map_err(failed_at(RecordingStep::Frame))?;
        let access: IDirect3DDxgiInterfaceAccess = surface.cast().map_err(failed_at(RecordingStep::Frame))?;
        // SAFETY: the frame's own surface, read while the frame is held.
        let texture = unsafe { access.GetInterface::<ID3D11Texture2D>() }.map_err(failed_at(RecordingStep::Frame))?;
        Ok(Some(CapturedFrame { frame, texture, resized, composed }))
    }
}

impl Drop for CaptureSession {
    fn drop(&mut self) {
        // The session stops before its pool goes, on this thread.
        let _ = self.session.Close();
        let _ = self.pool.Close();
    }
}
