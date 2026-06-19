//! Minimal DirectWrite text path — only enough to render the M0 clock string.
//! The formal text core (font management, layout, measurement) is M1. Here we
//! create one shared factory and one centered text format the bar draws with.

// -- Windows Imports --
use windows::Win32::Graphics::DirectWrite::{
    DWRITE_FACTORY_TYPE_SHARED, DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_NORMAL,
    DWRITE_FONT_WEIGHT_NORMAL, DWRITE_PARAGRAPH_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT_CENTER,
    DWriteCreateFactory, IDWriteFactory, IDWriteTextFormat,
};
use windows::core::w;

// -- Crate Imports --
use super::Error;
use super::device::hresult_code;

/// The clock font size, in DIPs. Sized to read comfortably in the 48px bar.
const CLOCK_FONT_SIZE: f32 = 20.0;

/// Shared text resources owned by the render device. The factory is retained so
/// more formats can be created as the text core grows in M1.
pub(super) struct TextResources {
    _factory: IDWriteFactory,
    format: IDWriteTextFormat,
}

impl TextResources {
    pub(super) fn new() -> Result<TextResources, Error> {
        // SAFETY: creates the process-shared DirectWrite factory.
        let factory: IDWriteFactory = unsafe { DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED) }
            .map_err(|error| Error::TextInitializationFailed(hresult_code(&error)))?;

        // SAFETY: a text format with the system UI font; no custom collection.
        let format = unsafe {
            factory.CreateTextFormat(
                w!("Segoe UI"),
                None,
                DWRITE_FONT_WEIGHT_NORMAL,
                DWRITE_FONT_STYLE_NORMAL,
                DWRITE_FONT_STRETCH_NORMAL,
                CLOCK_FONT_SIZE,
                w!("en-us"),
            )
        }
        .map_err(|error| Error::TextInitializationFailed(hresult_code(&error)))?;

        // SAFETY: center the text both ways so it sits in the middle of the bar.
        unsafe {
            format
                .SetTextAlignment(DWRITE_TEXT_ALIGNMENT_CENTER)
                .map_err(|error| Error::TextInitializationFailed(hresult_code(&error)))?;
            format
                .SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)
                .map_err(|error| Error::TextInitializationFailed(hresult_code(&error)))?;
        }

        Ok(TextResources {
            _factory: factory,
            format,
        })
    }

    /// The shared text format used to draw the bar's text.
    pub(super) fn format(&self) -> &IDWriteTextFormat {
        &self.format
    }
}
