//! The DirectWrite text core: a shared factory and one pre-created text format
//! per `TextStyle`, plus text measurement and aligned-layout creation. Scoped to
//! single-string styled runs — no rich text, no wrapping or layout engine.

// -- Windows Imports --
use windows::Win32::Graphics::DirectWrite::{
    DWRITE_FACTORY_TYPE_SHARED, DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_NORMAL,
    DWRITE_FONT_WEIGHT_NORMAL, DWRITE_PARAGRAPH_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT,
    DWRITE_TEXT_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT_LEADING, DWRITE_TEXT_ALIGNMENT_TRAILING,
    DWRITE_TEXT_METRICS, DWriteCreateFactory, IDWriteFactory, IDWriteTextFormat, IDWriteTextLayout,
};
use windows::core::w;

// -- Crate Imports --
use super::Error;
use super::device::hresult_code;
use super::geometry::LogicalSize;

/// The standard bar text size, in DIPs. Sized to read comfortably in the bar.
const BAR_PRIMARY_FONT_SIZE: f32 = 20.0;

// ##############
// # Text style #
// ##############

/// A closed set of role-named text styles. Each resolves to a pre-created text
/// format. New styles are added as later phases need them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextStyle {
    /// The standard bar text (the clock uses this): the system UI font, regular.
    BarPrimary,
}

// ##################
// # Text alignment #
// ##################

/// Horizontal alignment of text within its bounds, along the reading direction.
/// Vertical alignment is always centered (the bar convention).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[expect(
    dead_code,
    reason = "Leading/Trailing are used by positioned widgets in later phases; \
              M1's clock uses Center"
)]
pub enum TextAlignment {
    Leading,
    Center,
    Trailing,
}

fn to_dwrite_alignment(alignment: TextAlignment) -> DWRITE_TEXT_ALIGNMENT {
    match alignment {
        TextAlignment::Leading => DWRITE_TEXT_ALIGNMENT_LEADING,
        TextAlignment::Center => DWRITE_TEXT_ALIGNMENT_CENTER,
        TextAlignment::Trailing => DWRITE_TEXT_ALIGNMENT_TRAILING,
    }
}

// #############
// # Text core #
// #############

/// The shared text resources: one factory and one format per `TextStyle`,
/// pre-created and immutable. Owned by `RenderDevice`, shared by every bar.
pub struct TextCore {
    factory: IDWriteFactory,
    bar_primary_format: IDWriteTextFormat,
}

impl TextCore {
    pub(super) fn new() -> Result<TextCore, Error> {
        // SAFETY: creates the process-shared DirectWrite factory.
        let factory: IDWriteFactory = unsafe { DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED) }
            .map_err(|error| Error::TextInitializationFailed(hresult_code(&error)))?;
        let bar_primary_format = create_format(&factory, BAR_PRIMARY_FONT_SIZE)?;
        Ok(TextCore {
            factory,
            bar_primary_format,
        })
    }

    fn format_for(&self, style: TextStyle) -> &IDWriteTextFormat {
        match style {
            TextStyle::BarPrimary => &self.bar_primary_format,
        }
    }

    /// Build a transient text layout for a single string in a style, bounded to
    /// `max_size` (DIPs). Used for both measurement and drawing.
    fn create_layout(
        &self,
        text: &str,
        style: TextStyle,
        max_size: LogicalSize,
    ) -> Result<IDWriteTextLayout, Error> {
        let encoded: Vec<u16> = text.encode_utf16().collect();
        // SAFETY: a valid format; `encoded` outlives the call.
        unsafe {
            self.factory.CreateTextLayout(
                &encoded,
                self.format_for(style),
                max_size.width,
                max_size.height,
            )
        }
        .map_err(|error| Error::TextInitializationFailed(hresult_code(&error)))
    }

    /// Build a layout configured for drawing: bounded to `bounds_size`, with the
    /// requested horizontal alignment and vertical centering.
    pub(super) fn create_draw_layout(
        &self,
        text: &str,
        style: TextStyle,
        bounds_size: LogicalSize,
        alignment: TextAlignment,
    ) -> Result<IDWriteTextLayout, Error> {
        let layout = self.create_layout(text, style, bounds_size)?;
        // SAFETY: a freshly created layout; set its alignment for this draw.
        unsafe {
            layout
                .SetTextAlignment(to_dwrite_alignment(alignment))
                .map_err(|error| Error::TextInitializationFailed(hresult_code(&error)))?;
            layout
                .SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)
                .map_err(|error| Error::TextInitializationFailed(hresult_code(&error)))?;
        }
        Ok(layout)
    }

    /// Measure a single string in a style, returning its natural size in DIPs.
    fn measure_text(&self, text: &str, style: TextStyle) -> Result<LogicalSize, Error> {
        // Effectively unbounded so the single line is neither wrapped nor
        // clipped; the layout reports the text's natural extent.
        let unbounded = LogicalSize {
            width: f32::MAX,
            height: f32::MAX,
        };
        let layout = self.create_layout(text, style, unbounded)?;
        let mut metrics = DWRITE_TEXT_METRICS::default();
        // SAFETY: a valid layout writes its metrics into `metrics`.
        unsafe {
            layout
                .GetMetrics(&mut metrics)
                .map_err(|error| Error::TextInitializationFailed(hresult_code(&error)))?;
        }
        Ok(LogicalSize {
            width: metrics.width,
            height: metrics.height,
        })
    }

    /// A measurement handle over this core, for a widget's `measure` pass.
    pub fn measure_context(&self) -> MeasureContext<'_> {
        MeasureContext { text_core: self }
    }
}

// #####################
// # Measurement handle #
// #####################

/// The handle a widget's `measure` receives. Offers safe text measurement over
/// the shared `TextCore`, so `ui` never names a DirectWrite type.
pub struct MeasureContext<'a> {
    text_core: &'a TextCore,
}

impl MeasureContext<'_> {
    /// Measure `text` in `style`, in DIPs. A measurement failure (rare) yields a
    /// zero size rather than propagating an error into the layout pass.
    pub fn measure_text(&self, text: &str, style: TextStyle) -> LogicalSize {
        self.text_core
            .measure_text(text, style)
            .unwrap_or(LogicalSize {
                width: 0.0,
                height: 0.0,
            })
    }
}

/// Create a text format for the system UI font at `size_dips`, regular weight.
/// Alignment is intentionally not set here — it is a per-draw property.
fn create_format(factory: &IDWriteFactory, size_dips: f32) -> Result<IDWriteTextFormat, Error> {
    // SAFETY: the system UI font with no custom collection.
    unsafe {
        factory.CreateTextFormat(
            w!("Segoe UI"),
            None,
            DWRITE_FONT_WEIGHT_NORMAL,
            DWRITE_FONT_STYLE_NORMAL,
            DWRITE_FONT_STRETCH_NORMAL,
            size_dips,
            w!("en-us"),
        )
    }
    .map_err(|error| Error::TextInitializationFailed(hresult_code(&error)))
}
