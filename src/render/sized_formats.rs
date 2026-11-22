//! The formats of text at a size of its own (`canvas_text`): one per size and
//! weight, made on first use and kept, never wrapped themselves, with a
//! uniform line box so every line of a mark's text is as tall.

// -- Std Imports --
use std::cell::RefCell;

// -- Windows Imports --
use windows::Win32::Graphics::DirectWrite::{
    DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_WEIGHT_NORMAL, DWRITE_FONT_WEIGHT_SEMI_BOLD,
    DWRITE_LINE_SPACING_METHOD_UNIFORM, DWRITE_WORD_WRAPPING_NO_WRAP, IDWriteFactory, IDWriteFontCollection, IDWriteTextFormat,
};
use windows::core::{PCWSTR, w};

// -- Crate Imports --
use super::Error;
use super::canvas_text::{LARGEST, LINE_BOX, SMALLEST};
use super::text::text_error;
use super::text_format::{resolve_family, wide};
use super::text_style::{FontFamily, uniform_baseline};

/// The size from which text takes the display optical size.
const DISPLAY_FROM: f32 = 28.0;
/// How many formats are kept before the store starts over.
const KEPT_FORMATS: usize = 16;

/// The formats sized text has asked for, by size and weight, and the system
/// collection their families resolve against.
pub(super) struct SizedFormats {
    collection: IDWriteFontCollection,
    kept: RefCell<Vec<(u32, bool, IDWriteTextFormat)>>,
}

impl SizedFormats {
    pub(super) fn new(collection: IDWriteFontCollection) -> SizedFormats {
        SizedFormats { collection, kept: RefCell::new(Vec::new()) }
    }

    /// The format of `size` and weight, made the first time it is asked for.
    pub(super) fn format(&self, factory: &IDWriteFactory, size: f32, semibold: bool) -> Result<IDWriteTextFormat, Error> {
        let size = size.clamp(SMALLEST, LARGEST);
        let key = (size.to_bits(), semibold);
        if let Some((.., format)) = self.kept.borrow().iter().find(|(bits, weight, _)| (*bits, *weight) == key) {
            return Ok(format.clone());
        }
        let format = create_sized_format(factory, &self.collection, size, semibold)?;
        let mut kept = self.kept.borrow_mut();
        if kept.len() >= KEPT_FORMATS {
            kept.clear();
        }
        kept.push((key.0, key.1, format.clone()));
        Ok(format)
    }
}

/// A format of `size`: the text optical size, the display one from
/// `DISPLAY_FROM`, never wrapped, and a uniform line box of `LINE_BOX` sizes
/// with the baseline placed as CSS does.
fn create_sized_format(
    factory: &IDWriteFactory,
    collection: &IDWriteFontCollection,
    size: f32,
    semibold: bool,
) -> Result<IDWriteTextFormat, Error> {
    let weight = if semibold { DWRITE_FONT_WEIGHT_SEMI_BOLD } else { DWRITE_FONT_WEIGHT_NORMAL };
    let family = if size >= DISPLAY_FROM { FontFamily::Display } else { FontFamily::Text };
    let (family_name, metrics) = resolve_family(collection, family, weight)?;
    let wide_name = wide(family_name);
    // SAFETY: the system collection (`None`) and a null-terminated family name.
    let format = unsafe {
        factory.CreateTextFormat(
            PCWSTR(wide_name.as_ptr()),
            None,
            weight,
            DWRITE_FONT_STYLE_NORMAL,
            DWRITE_FONT_STRETCH_NORMAL,
            size,
            w!("en-us"),
        )
    }
    .map_err(text_error)?;
    let design_units = f32::from(metrics.designUnitsPerEm.max(1));
    let ascent = f32::from(metrics.ascent) * size / design_units;
    let descent = f32::from(metrics.descent) * size / design_units;
    let line_box = size * LINE_BOX;
    // SAFETY: configures the format just created.
    unsafe {
        format.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP).map_err(text_error)?;
        format
            .SetLineSpacing(DWRITE_LINE_SPACING_METHOD_UNIFORM, line_box, uniform_baseline(line_box, ascent, descent))
            .map_err(text_error)?;
    }
    Ok(format)
}
