//! Building the text core's formats and rendering parameters: each style's
//! family resolved against the system collection (its optical size of Segoe UI
//! Variable, or Segoe UI where that is missing), its weight, no wrapping, an
//! ellipsis, and a uniform line box; and the grayscale-tuned parameters for
//! translucent surfaces.

// -- Windows Imports --
use windows::Win32::Graphics::DirectWrite::{
    DWRITE_FONT_METRICS, DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_WEIGHT,
    DWRITE_FONT_WEIGHT_NORMAL, DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_LINE_SPACING_METHOD_UNIFORM,
    DWRITE_RENDERING_MODE_NATURAL_SYMMETRIC, DWRITE_TRIMMING,
    DWRITE_TRIMMING_GRANULARITY_CHARACTER, DWRITE_WORD_WRAPPING_NO_WRAP, IDWriteFactory,
    IDWriteFactory1, IDWriteFontCollection, IDWriteRenderingParams, IDWriteTextFormat,
};
use windows::core::{BOOL, Interface, PCWSTR, w};

// -- Crate Imports --
use super::Error;
use super::text::text_error;
use super::text_style::{FALLBACK_FAMILY, FontFamily, TextStyle, uniform_baseline};

/// The grayscale enhanced contrast on translucent surfaces: light stems on a
/// dark, alpha-blended background wash out at the monitor's default.
const GRAYSCALE_ENHANCED_CONTRAST: f32 = 1.0;

// ###########
// # Formats #
// ###########

/// A null-terminated UTF-16 copy of `text`, for a `PCWSTR` argument.
pub(super) fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

/// The family a style draws in: its optical size of the variable font when the
/// system has it, else the fallback family, with that family's metrics at the
/// style's weight.
pub(super) fn resolve_family(
    collection: &IDWriteFontCollection,
    family: FontFamily,
    weight: DWRITE_FONT_WEIGHT,
) -> Result<(&'static str, DWRITE_FONT_METRICS), Error> {
    for name in [family.name(), FALLBACK_FAMILY] {
        let wide_name = wide(name);
        let mut index = 0u32;
        let mut exists = BOOL::default();
        // SAFETY: a null-terminated name and two valid out-params.
        unsafe { collection.FindFamilyName(PCWSTR(wide_name.as_ptr()), &mut index, &mut exists) }
            .map_err(text_error)?;
        if !exists.as_bool() {
            continue;
        }
        // SAFETY: `index` names a family the collection just found.
        let font = unsafe {
            collection.GetFontFamily(index).and_then(|font_family| {
                font_family.GetFirstMatchingFont(
                    weight,
                    DWRITE_FONT_STRETCH_NORMAL,
                    DWRITE_FONT_STYLE_NORMAL,
                )
            })
        }
        .map_err(text_error)?;
        let mut metrics = DWRITE_FONT_METRICS::default();
        // SAFETY: a valid font writes its design metrics.
        unsafe { font.GetMetrics(&mut metrics) };
        return Ok((name, metrics));
    }
    Err(Error::TextInitializationFailed(0))
}

/// Create a style's format: its family and weight, no wrapping, an ellipsis
/// when trimmed, and a uniform line box with the baseline placed as CSS does.
/// Alignment is a per-draw property, so it is not set here.
pub(super) fn create_format(
    factory: &IDWriteFactory,
    collection: &IDWriteFontCollection,
    style: TextStyle,
) -> Result<IDWriteTextFormat, Error> {
    let spec = style.spec();
    let weight = if spec.semibold {
        DWRITE_FONT_WEIGHT_SEMI_BOLD
    } else {
        DWRITE_FONT_WEIGHT_NORMAL
    };
    let (family_name, metrics) = resolve_family(collection, spec.family, weight)?;
    let wide_name = wide(family_name);
    // SAFETY: the system collection (`None`) and a null-terminated family name.
    let format = unsafe {
        factory.CreateTextFormat(
            PCWSTR(wide_name.as_ptr()),
            None,
            weight,
            DWRITE_FONT_STYLE_NORMAL,
            DWRITE_FONT_STRETCH_NORMAL,
            spec.size,
            w!("en-us"),
        )
    }
    .map_err(text_error)?;

    let design_units = f32::from(metrics.designUnitsPerEm.max(1));
    let ascent = f32::from(metrics.ascent) * spec.size / design_units;
    let descent = f32::from(metrics.descent) * spec.size / design_units;
    let trimming = DWRITE_TRIMMING {
        granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER,
        delimiter: 0,
        delimiterCount: 0,
    };
    // SAFETY: configures the format just created; the trimming sign is built
    // from the same format, so it draws in the style it trims.
    unsafe {
        format
            .SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)
            .map_err(text_error)?;
        let ellipsis = factory
            .CreateEllipsisTrimmingSign(&format)
            .map_err(text_error)?;
        format
            .SetTrimming(&trimming, &ellipsis)
            .map_err(text_error)?;
        format
            .SetLineSpacing(
                DWRITE_LINE_SPACING_METHOD_UNIFORM,
                spec.line_box,
                uniform_baseline(spec.line_box, ascent, descent),
            )
            .map_err(text_error)?;
    }
    Ok(format)
}

/// The monitor's default rendering parameters, and a grayscale-tuned copy:
/// the same gamma, contrast and geometry, a raised grayscale contrast, and the
/// natural symmetric mode.
pub(super) fn create_rendering_params(
    factory: &IDWriteFactory,
) -> Result<(IDWriteRenderingParams, IDWriteRenderingParams), Error> {
    let factory1: IDWriteFactory1 = factory.cast().map_err(text_error)?;
    // SAFETY: plain creation and getter calls on live DirectWrite objects.
    unsafe {
        let default = factory.CreateRenderingParams().map_err(text_error)?;
        let grayscale = factory1
            .CreateCustomRenderingParams(
                default.GetGamma(),
                default.GetEnhancedContrast(),
                GRAYSCALE_ENHANCED_CONTRAST,
                default.GetClearTypeLevel(),
                default.GetPixelGeometry(),
                DWRITE_RENDERING_MODE_NATURAL_SYMMETRIC,
            )
            .map_err(text_error)?;
        Ok((default, grayscale.into()))
    }
}
