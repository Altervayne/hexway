//! The DirectWrite text core: a shared factory, one pre-created format per
//! `TextStyle`, the tabular-figures typography, and the two rendering
//! parameter sets a surface picks between. Single-string runs only: no rich
//! text, never wrapped, trimmed with an ellipsis when too long for its rect.

// -- Windows Imports --
use windows::Win32::Graphics::DirectWrite::{
    DWRITE_FACTORY_TYPE_SHARED, DWRITE_FONT_FEATURE, DWRITE_FONT_FEATURE_TAG_TABULAR_FIGURES,
    DWRITE_HIT_TEST_METRICS, DWRITE_PARAGRAPH_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT, DWRITE_TEXT_ALIGNMENT_CENTER,
    DWRITE_TEXT_ALIGNMENT_LEADING, DWRITE_TEXT_ALIGNMENT_TRAILING, DWRITE_TEXT_METRICS,
    DWRITE_TEXT_RANGE, DWriteCreateFactory, IDWriteFactory, IDWriteFontCollection,
    IDWriteRenderingParams, IDWriteTextFormat, IDWriteTextLayout, IDWriteTextLayout1,
    IDWriteTypography,
};
use windows::core::Interface;

// -- Crate Imports --
use super::Error;
use super::device::hresult_code;
use super::geometry::LogicalSize;
use super::text_format::{create_format, create_rendering_params};
use super::text_style::{TextAlignment, TextStyle};

fn to_dwrite_alignment(alignment: TextAlignment) -> DWRITE_TEXT_ALIGNMENT {
    match alignment {
        TextAlignment::Leading => DWRITE_TEXT_ALIGNMENT_LEADING,
        TextAlignment::Center => DWRITE_TEXT_ALIGNMENT_CENTER,
        TextAlignment::Trailing => DWRITE_TEXT_ALIGNMENT_TRAILING,
    }
}

pub(super) fn text_error(error: windows::core::Error) -> Error {
    Error::TextInitializationFailed(hresult_code(&error))
}

// #############
// # Text core #
// #############

/// The shared text resources, pre-created and immutable. Owned by
/// `RenderDevice`, shared by every bar and Start.
pub struct TextCore {
    factory: IDWriteFactory,
    /// One per style, in `TextStyle::ALL` order.
    formats: Vec<IDWriteTextFormat>,
    tabular_figures: IDWriteTypography,
    /// The monitor's defaults, for ClearType on opaque surfaces.
    default_rendering: IDWriteRenderingParams,
    /// The same with a raised grayscale contrast, for translucent surfaces.
    grayscale_rendering: IDWriteRenderingParams,
}

impl TextCore {
    pub(super) fn new() -> Result<TextCore, Error> {
        // SAFETY: creates the process-shared DirectWrite factory.
        let factory: IDWriteFactory =
            unsafe { DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED) }.map_err(text_error)?;
        let mut collection: Option<IDWriteFontCollection> = None;
        // SAFETY: the out-param is a valid `Option` slot.
        unsafe { factory.GetSystemFontCollection(&mut collection, false) }.map_err(text_error)?;
        let collection = collection.ok_or(Error::TextInitializationFailed(0))?;

        let mut formats = Vec::with_capacity(TextStyle::ALL.len());
        for style in TextStyle::ALL {
            formats.push(create_format(&factory, &collection, style)?);
        }

        // SAFETY: a typography object with one feature, set once.
        let tabular_figures = unsafe { factory.CreateTypography() }.map_err(text_error)?;
        unsafe {
            tabular_figures.AddFontFeature(DWRITE_FONT_FEATURE {
                nameTag: DWRITE_FONT_FEATURE_TAG_TABULAR_FIGURES,
                parameter: 1,
            })
        }
        .map_err(text_error)?;

        let (default_rendering, grayscale_rendering) = create_rendering_params(&factory)?;
        Ok(TextCore {
            factory,
            formats,
            tabular_figures,
            default_rendering,
            grayscale_rendering,
        })
    }

    /// The rendering parameters for a surface: tuned grayscale for a
    /// translucent one, the monitor's defaults otherwise.
    pub(super) fn rendering_params(&self, grayscale: bool) -> &IDWriteRenderingParams {
        if grayscale {
            &self.grayscale_rendering
        } else {
            &self.default_rendering
        }
    }

    /// Build a transient text layout for a single string in a style, bounded to
    /// `max_size` (DIPs), with the style's figures and tracking applied.
    fn create_layout(
        &self,
        text: &str,
        style: TextStyle,
        max_size: LogicalSize,
    ) -> Result<IDWriteTextLayout, Error> {
        let encoded: Vec<u16> = text.encode_utf16().collect();
        // SAFETY: a valid format; `encoded` outlives the call.
        let layout = unsafe {
            self.factory.CreateTextLayout(
                &encoded,
                &self.formats[style.index()],
                max_size.width,
                max_size.height,
            )
        }
        .map_err(text_error)?;
        let range = DWRITE_TEXT_RANGE {
            startPosition: 0,
            length: encoded.len() as u32,
        };
        let spec = style.spec();
        if spec.tabular {
            // SAFETY: a fresh layout; the typography is applied over every character.
            unsafe { layout.SetTypography(&self.tabular_figures, range) }.map_err(text_error)?;
        }
        if spec.tracking > 0.0 {
            let tracked: IDWriteTextLayout1 = layout.cast().map_err(text_error)?;
            // SAFETY: the same layout, seen through its newer interface.
            unsafe { tracked.SetCharacterSpacing(0.0, spec.tracking, 0.0, range) }
                .map_err(text_error)?;
        }
        Ok(layout)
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
                .map_err(text_error)?;
            layout
                .SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)
                .map_err(text_error)?;
        }
        Ok(layout)
    }

    /// Measure a single string in a style, returning its natural size in DIPs.
    pub(super) fn measure_text(&self, text: &str, style: TextStyle) -> Result<LogicalSize, Error> {
        // Effectively unbounded so the single line is neither trimmed nor
        // clipped; the layout reports the text's natural extent.
        let unbounded = LogicalSize {
            width: f32::MAX,
            height: f32::MAX,
        };
        let layout = self.create_layout(text, style, unbounded)?;
        let mut metrics = DWRITE_TEXT_METRICS::default();
        // SAFETY: a valid layout writes its metrics into `metrics`.
        unsafe { layout.GetMetrics(&mut metrics) }.map_err(text_error)?;
        Ok(LogicalSize {
            width: metrics.widthIncludingTrailingWhitespace,
            height: metrics.height,
        })
    }

    /// The x of each caret stop of `text` in `style`, one per character
    /// boundary from before the first to after the last. A boundary inside a
    /// cluster drawn as one (an emoji of several characters, a letter and its
    /// mark) stands at the cluster's leading edge.
    pub(super) fn caret_stops(&self, text: &str, style: TextStyle) -> Result<Vec<f32>, Error> {
        let unbounded = LogicalSize {
            width: f32::MAX,
            height: f32::MAX,
        };
        let layout = self.create_layout(text, style, unbounded)?;
        let mut stops = Vec::with_capacity(text.chars().count() + 1);
        let mut position = 0u32;
        for character in text.chars() {
            let (mut x, mut y) = (0.0f32, 0.0f32);
            let mut metrics = DWRITE_HIT_TEST_METRICS::default();
            // SAFETY: a valid layout writes the leading edge of the cluster
            // holding `position`, a UTF-16 offset inside its own text.
            unsafe { layout.HitTestTextPosition(position, false, &mut x, &mut y, &mut metrics) }
                .map_err(text_error)?;
            stops.push(x);
            position += character.len_utf16() as u32;
        }
        let mut metrics = DWRITE_TEXT_METRICS::default();
        // SAFETY: a valid layout writes its metrics into `metrics`.
        unsafe { layout.GetMetrics(&mut metrics) }.map_err(text_error)?;
        stops.push(metrics.widthIncludingTrailingWhitespace);
        Ok(stops)
    }

    /// A measurement handle over this core, for code that measures outside a
    /// frame.
    pub fn measure_context(&self) -> MeasureContext<'_> {
        MeasureContext { text_core: self }
    }

    /// The characters of `text` with no glyph in the font a style draws in,
    /// each with its style: the tests' check that a language draws in
    /// Hexway's own fonts.
    #[cfg(test)]
    pub fn missing_characters(&self, text: &str) -> Vec<(TextStyle, char)> {
        let mut collection: Option<IDWriteFontCollection> = None;
        // SAFETY: the out-param is a valid `Option` slot.
        unsafe { self.factory.GetSystemFontCollection(&mut collection, false) }
            .expect("the system fonts");
        let collection = collection.expect("the system fonts");
        let mut missing = Vec::new();
        for style in TextStyle::ALL {
            let format = &self.formats[style.index()];
            let mut index = 0u32;
            let mut exists = windows::core::BOOL::default();
            // SAFETY: a valid format reports its family name into a buffer of
            // the length it gave, its terminator included; the name then
            // finds its family, whose first matching font is the one drawn.
            let font = unsafe {
                let mut name = vec![0u16; format.GetFontFamilyNameLength() as usize + 1];
                format.GetFontFamilyName(&mut name).expect("a family name");
                collection
                    .FindFamilyName(
                        windows::core::PCWSTR(name.as_ptr()),
                        &mut index,
                        &mut exists,
                    )
                    .expect("a family lookup");
                collection.GetFontFamily(index).and_then(|family| {
                    family.GetFirstMatchingFont(
                        format.GetFontWeight(),
                        format.GetFontStretch(),
                        format.GetFontStyle(),
                    )
                })
            }
            .expect("the format's font");
            for character in text.chars() {
                // SAFETY: a valid font answers for one code point.
                let has = unsafe { font.HasCharacter(u32::from(character)) };
                if !has.is_ok_and(|has| has.as_bool()) {
                    missing.push((style, character));
                }
            }
        }
        missing
    }
}

// ######################
// # Measurement handle #
// ######################

/// Safe text measurement over the shared `TextCore`, so `ui` never names a
/// DirectWrite type.
pub struct MeasureContext<'a> {
    text_core: &'a TextCore,
}

impl MeasureContext<'_> {
    /// Measure `text` in `style`, in DIPs. A measurement failure (rare) yields a
    /// zero size rather than propagating an error into a layout pass.
    pub fn measure_text(&self, text: &str, style: TextStyle) -> LogicalSize {
        self.text_core
            .measure_text(text, style)
            .unwrap_or(LogicalSize {
                width: 0.0,
                height: 0.0,
            })
    }

    /// The caret stops of `text` in `style`, as `RenderContext::caret_stops`
    /// measures them.
    pub fn caret_stops(&self, text: &str, style: TextStyle) -> Vec<f32> {
        self.text_core
            .caret_stops(text, style)
            .unwrap_or_else(|_| vec![0.0; text.chars().count() + 1])
    }
}
