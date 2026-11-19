//! Rendering: Direct2D drawing composited and presented through
//! DirectComposition on a D3D11 device, owned by the UI thread and driven by
//! event-driven redraw. Together with `platform`, one of the two boundaries that
//! import the `windows` crate and write `unsafe`.

// -- Std Imports --
use std::error::Error as StandardError;
use std::fmt::{self, Display, Formatter};

// Submodules.
#[cfg_attr(not(test), expect(dead_code, reason = "no editor window draws a document's base yet"))]
mod big_image;
#[cfg_attr(not(test), expect(dead_code, reason = "no editor window draws a document yet"))]
mod canvas;
#[cfg_attr(not(test), expect(dead_code, reason = "no editor window draws a document's marks yet"))]
mod canvas_path;
mod color;
mod composition;
mod context_text;
mod device;
mod fill;
mod frame;
mod frame_image;
mod geometry;
mod glyph;
mod image;
mod image_cache;
mod layers;
mod offscreen;
#[cfg_attr(not(test), expect(dead_code, reason = "no editor flattens a document yet"))]
mod offscreen_tiles;
mod opacity;
mod presence;
mod render_context;
mod shadow;
mod shape;
mod shape_cache;
mod shape_clip;
mod surface;
mod text;
#[cfg(test)]
mod text_coverage;
mod text_format;
mod text_style;
mod viewport;
pub mod theme;

// Re-exported render API consumed by `app` and the bar drawing in `ui`.

pub use device::RenderDevice;
pub use glyph::{Glyph, GlyphFinish, GlyphPart, GlyphStep};
pub use layers::{
    Easing, LayerKey, LayerMotion, LayerPainter, LayerScene, LayerSpec, MotionScale, RevealEdge,
    Timing,
};
pub use color::Color;
pub use opacity::SurfaceOpacity;
pub use presence::Presence;
pub use render_context::RenderContext;
pub use shape::{Fill, Shadow, Shape, ShapeAxis};
pub use surface::WindowSurface;
pub use text::MeasureContext;
pub use text_style::{TextAlignment, TextStyle};

// Logical geometry the layers above lay out and draw in.
pub use geometry::{DpiScale, LogicalPoint, LogicalRect, LogicalSize};

// #########
// # Error #
// #########
//
// The render boundary's error enum. Each fallible GPU call surfaces here with
// the originating `HRESULT`, without exposing any windows-rs type upward.
// Composes into `crate::Error`.

#[derive(Debug)]
#[expect(
    clippy::enum_variant_names,
    reason = "each variant names the render operation that failed, so the shared \
              suffix carries meaning"
)]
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

// ##############
// # Line guard #
// ##############

#[cfg(test)]
mod tests {
    // Each file holds one concern of the renderer; the cap counts the lines
    // above a file's test module, for every `.rs` file under this directory.
    const MAXIMUM_CODE_LINES_PER_FILE: usize = 300;

    #[test]
    fn every_render_file_stays_within_the_line_cap() {
        crate::line_cap::assert_code_lines_within("src/render", MAXIMUM_CODE_LINES_PER_FILE);
    }
}
