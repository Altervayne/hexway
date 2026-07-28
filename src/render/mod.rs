//! Rendering: Direct2D drawing composited and presented through
//! DirectComposition on a D3D11 device, owned by the UI thread and driven by
//! event-driven redraw. Together with `platform`, one of the two boundaries that
//! import the `windows` crate and write `unsafe`.

// -- Std Imports --
use std::error::Error as StandardError;
use std::fmt::{self, Display, Formatter};

// Submodules.
mod device;
mod geometry;
mod surface;
mod text;

// Re-exported render API consumed by `app` and the bar drawing in `ui`.
pub use device::RenderDevice;
pub use surface::{Color, RenderContext, WindowSurface};
pub use text::{MeasureContext, TextAlignment, TextCore, TextStyle};

// Logical geometry the layers above lay out and draw in. First consumed by the
// DPI-aware surface in Task 3; the rest of the types land with the layout core.
#[expect(
    unused_imports,
    reason = "logical geometry is exposed here in M1 Task 1; first imported by \
              the DPI-aware surface in Task 3 and the layout in Task 5/6"
)]
pub use geometry::{DpiScale, LogicalPoint, LogicalRect, LogicalSize};

// #########
// # Error #
// #########
//
// The render boundary's error enum. Each fallible GPU call surfaces here with
// the originating `HRESULT`, without exposing any windows-rs type upward.
// Composes into `crate::Error`.

#[derive(Debug)]
pub enum Error {
    DeviceCreationFailed(u32),
    Direct2DInitializationFailed(u32),
    CompositionInitializationFailed(u32),
    TextInitializationFailed(u32),
    SurfaceCreationFailed(u32),
    DrawFailed(u32),
}

impl Display for Error {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Error::DeviceCreationFailed(code) => {
                write!(formatter, "d3d11 device creation failed (hresult 0x{code:08X})")
            }
            Error::Direct2DInitializationFailed(code) => {
                write!(formatter, "direct2d initialization failed (hresult 0x{code:08X})")
            }
            Error::TextInitializationFailed(code) => {
                write!(formatter, "directwrite initialization failed (hresult 0x{code:08X})")
            }
            Error::CompositionInitializationFailed(code) => write!(
                formatter,
                "directcomposition initialization failed (hresult 0x{code:08X})"
            ),
            Error::SurfaceCreationFailed(code) => {
                write!(formatter, "composition surface creation failed (hresult 0x{code:08X})")
            }
            Error::DrawFailed(code) => {
                write!(formatter, "frame draw failed (hresult 0x{code:08X})")
            }
        }
    }
}

impl StandardError for Error {}
