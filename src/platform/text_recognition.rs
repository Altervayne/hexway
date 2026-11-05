//! Text read out of captured pixels by Windows' own recognizer, in the
//! languages the person set for their profile. The pixels go into a WIC
//! bitmap straight from memory and on to a `SoftwareBitmap` through its
//! native factory, with no stream between. Recognition answers later: it is
//! waited for with a limit (`bounded_wait`), so a recognizer that never
//! answers holds its worker for the limit and no longer. No WinRT type
//! leaves this file. Runs on a worker in the multithreaded apartment.

// -- Std Imports --
use std::fmt::{self, Display, Formatter};
use std::time::Duration;

// -- Windows Imports --
use windows::Graphics::Imaging::SoftwareBitmap;
use windows::Media::Ocr::OcrEngine;
use windows::Win32::Graphics::Imaging::GUID_WICPixelFormat32bppPBGRA;
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance};
use windows::Win32::System::WinRT::Graphics::Imaging::{CLSID_SoftwareBitmapNativeFactory, ISoftwareBitmapNativeFactory};

// -- Crate Imports --
use super::bounded_wait::finished_within;
use super::image_codec::imaging_factory;

/// How long one recognition may take before it is given up.
const RECOGNITION_LIMIT: Duration = Duration::from_secs(5);

/// Why no text was read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RecognitionError {
    /// None of the person's languages has a recognizer installed.
    NoLanguage,
    /// The recognizer did not answer within its limit.
    TimedOut,
    /// Windows refused a step, with its error code.
    Failed(i32),
}

impl Display for RecognitionError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            RecognitionError::NoLanguage => formatter.write_str("no text recognition language is installed"),
            RecognitionError::TimedOut => write!(formatter, "the recognizer gave no answer within {RECOGNITION_LIMIT:?}"),
            RecognitionError::Failed(code) => write!(formatter, "the recognizer failed (error 0x{code:08X})"),
        }
    }
}

fn failed(error: windows::core::Error) -> RecognitionError {
    RecognitionError::Failed(error.code().0)
}

/// The recognizer for the person's languages: `NoLanguage` when Windows has
/// none for any of them.
fn engine() -> Result<OcrEngine, RecognitionError> {
    OcrEngine::TryCreateFromUserProfileLanguages().map_err(|error| match error.code().0 {
        // An empty answer: no recognizer for any profile language.
        0 => RecognitionError::NoLanguage,
        _ => failed(error),
    })
}

/// The largest side, in pixels, an image may have to be recognized.
pub fn largest_recognized_side() -> Result<u32, RecognitionError> {
    OcrEngine::MaxImageDimension().map_err(failed)
}

/// The lines of text in `rows`, an image of `width` by `height` premultiplied
/// BGRA pixels, top row first: one string per line read, in reading order.
/// Nothing found is no line at all.
pub fn recognize_text(width: u32, height: u32, rows: &[u8]) -> Result<Vec<String>, RecognitionError> {
    let stride = width.checked_mul(4).ok_or(RecognitionError::Failed(0))?;
    if rows.len() != stride as usize * height as usize {
        return Err(RecognitionError::Failed(0));
    }
    let engine = engine()?;
    let wic = imaging_factory().map_err(|_| RecognitionError::Failed(0))?;
    // SAFETY: WIC copies the rows, which hold exactly stride times height
    // bytes; the native factory is in-process and both live on this thread,
    // which is in a COM apartment.
    let bitmap: SoftwareBitmap = unsafe {
        let pixels = wic
            .CreateBitmapFromMemory(width, height, &GUID_WICPixelFormat32bppPBGRA, stride, rows)
            .map_err(failed)?;
        let native: ISoftwareBitmapNativeFactory =
            CoCreateInstance(&CLSID_SoftwareBitmapNativeFactory, None, CLSCTX_INPROC_SERVER).map_err(failed)?;
        native.CreateFromWICBitmap(&pixels, true).map_err(failed)?
    };
    let operation = engine.RecognizeAsync(&bitmap).map_err(failed)?;
    let mut refused = None;
    let answered = finished_within(RECOGNITION_LIMIT, |done| {
        operation
            .when(move |_| {
                let _ = done.send(());
            })
            .inspect_err(|error| refused = Some(failed(error.clone())))
    });
    if let Some(refused) = refused {
        return Err(refused);
    }
    if !answered {
        let _ = operation.Cancel();
        return Err(RecognitionError::TimedOut);
    }
    let lines = operation.GetResults().and_then(|result| result.Lines()).map_err(failed)?;
    let mut read = Vec::new();
    for index in 0..lines.Size().map_err(failed)? {
        read.push(lines.GetAt(index).and_then(|line| line.Text()).map_err(failed)?.to_string());
    }
    Ok(read)
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{RecognitionError, largest_recognized_side, recognize_text};
    use crate::platform::ComApartment;

    #[test]
    fn rows_that_do_not_fill_the_size_are_refused_before_the_recognizer_is_asked() {
        assert_eq!(recognize_text(4, 4, &[0; 12]), Err(RecognitionError::Failed(0)));
        assert_eq!(recognize_text(u32::MAX, 1, &[]), Err(RecognitionError::Failed(0)));
    }

    #[test]
    #[ignore = "runs Windows' own recognizer; run by hand"]
    fn the_real_recognizer_reads_a_rendered_word() {
        let _apartment = ComApartment::enter_multithreaded();
        let largest = largest_recognized_side().expect("the recognizer's limit");
        assert!(largest >= 1000, "{largest}");
        let (width, height, rows) = rendered_word();
        let lines = recognize_text(width, height, &rows).expect("a profile language has a recognizer");
        let joined = lines.join(" ").to_uppercase();
        assert!(joined.contains("HEXWAY"), "read {lines:?}");
    }

    /// "HEXWAY" drawn in black blocks on white, each stroke 6 pixels thick,
    /// glyphs 30 pixels tall: a 5 by 7 grid per letter.
    fn rendered_word() -> (u32, u32, Vec<u8>) {
        const GLYPHS: [[&str; 7]; 6] = [
            ["X...X", "X...X", "X...X", "XXXXX", "X...X", "X...X", "X...X"],
            ["XXXXX", "X....", "X....", "XXXX.", "X....", "X....", "XXXXX"],
            ["X...X", "X...X", ".X.X.", "..X..", ".X.X.", "X...X", "X...X"],
            ["X...X", "X...X", "X...X", "X.X.X", "X.X.X", "X.X.X", ".X.X."],
            ["..X..", ".X.X.", "X...X", "X...X", "XXXXX", "X...X", "X...X"],
            ["X...X", "X...X", ".X.X.", "..X..", "..X..", "..X..", "..X.."],
        ];
        let (cell, margin, gap) = (6usize, 24usize, 2usize);
        let width = margin * 2 + GLYPHS.len() * (5 + gap) * cell;
        let height = margin * 2 + 7 * cell;
        let mut rows = [255u8; 4].repeat(width * height);
        for (letter, glyph) in GLYPHS.iter().enumerate() {
            for (row, line) in glyph.iter().enumerate() {
                for (column, mark) in line.bytes().enumerate() {
                    if mark != b'X' {
                        continue;
                    }
                    for y in 0..cell {
                        for x in 0..cell {
                            let left = margin + (letter * (5 + gap) + column) * cell + x;
                            let top = margin + row * cell + y;
                            let at = (top * width + left) * 4;
                            rows[at..at + 3].copy_from_slice(&[0, 0, 0]);
                        }
                    }
                }
            }
        }
        (width as u32, height as u32, rows)
    }
}
