//! Rendering: Direct2D drawing composited and presented through
//! DirectComposition on a D3D11 device, owned by the UI thread and driven by
//! event-driven redraw. Together with `platform`, one of the two boundaries that
//! import the `windows` crate and write `unsafe`.

// -- Std Imports --
use std::error::Error as StandardError;
use std::fmt::{self, Display, Formatter};

// Submodules.
mod big_image;
mod canvas;
mod canvas_path;
mod canvas_text;
mod capitals;
mod color;
mod composition;
mod context_text;
mod crossfade;
mod cutout;
mod device;
mod dot_grid;
mod fill;
mod frame;
mod frame_image;
mod geometry;
mod glass;
mod glyph;
mod hanging;
mod icon_plate;
#[cfg(test)]
mod ink_box;
#[cfg(test)]
mod ink_centre_tests;
mod image;
mod image_cache;
mod kept_picture;
mod laid_lines;
mod layers;
mod offscreen;
mod offscreen_tiles;
mod opacity;
mod presence;
mod render_context;
mod shadow;
mod shape;
mod shape_cache;
mod shape_clip;
mod sized_formats;
mod stops;
mod stretch;
mod surface;
mod surface_origin;
mod text;
#[cfg(test)]
mod text_coverage;
mod text_format;
mod text_style;
mod viewport;
#[cfg(test)]
mod written_text;
pub mod theme;

// Re-exported render API consumed by `app` and the bar drawing in `ui`.

pub use device::RenderDevice;
pub use glass::{GlassFacts, GlassSignal, GlassState, GlassStudio, SolidReason};
pub use glass::{GlassBlur, GlassCorners, GlassMotion, GlassPlate};
pub use hanging::Hanging;
pub use stops::Stop;
pub use glyph::{Glyph, GlyphFinish, GlyphPart, GlyphStep};
#[cfg(test)]
pub use layers::LayerContent;
pub use layers::{
    Easing, LayerKey, LayerMotion, LayerPainter, LayerScene, LayerSpec, MotionScale, RevealEdge,
    Timing,
};
pub use big_image::Sampling;
pub use canvas::DocumentView;
pub use canvas_path::{OwnedPath, PathCap, PathFinish, PathJoin};
pub use canvas_text::{SizedLayout, SizedText};
pub use color::Color;
pub use opacity::SurfaceOpacity;
pub use presence::Presence;
pub use render_context::RenderContext;
pub use shape::{Fill, Shadow, Shape, ShapeAxis};
pub use surface::WindowSurface;
pub use text::MeasureContext;
pub use text_style::{TextAlignment, TextStyle};
#[cfg(test)]
pub use ink_box::ink_middle;
#[cfg(test)]
pub use written_text::{WrittenText, texts_of, without_text};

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
    GlassFailed(u32),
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
            Error::GlassFailed(code) => {
                write!(formatter, "glass could not be made (hresult 0x{code:08X})")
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
