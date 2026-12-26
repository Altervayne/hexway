//! An image on the clipboard, in the three ways programs take one: a 32-bit
//! bottom-up DIB with an alpha mask (`CF_DIBV5`), the registered `PNG` format,
//! and the flag that keeps it out of the cloud clipboard; an image the editor
//! may still change is kept out of the clipboard history too, and taken off
//! the clipboard again when it cannot be marked so. All three are
//! rendered up front, never on request, since a request would send a message
//! back into the program that is copying. Opening the clipboard can send
//! messages to the program that owns it, so the copy runs from
//! `run_outside_handler`. Another program holding the clipboard open is
//! retried a few times and then reported as busy.

// -- Std Imports --
use std::fmt::{self, Display, Formatter};
use std::time::Duration;

// -- Windows Imports --
use windows::Win32::System::DataExchange::{CloseClipboard, EmptyClipboard, OpenClipboard, RegisterClipboardFormatW};
use windows::core::w;

// -- Crate Imports --
use super::super::clipboard::put_bytes;
use super::super::clipboard::reach::{keep_local, keep_out_of_history};
use super::super::image_pixels::ImagePixels;
use super::super::window::WindowHandle;
use super::super::{Error, most_recent_error_code};

/// `CF_DIBV5`, defined locally: its binding lives behind the OLE feature.
const DIB_V5_FORMAT: u32 = 17;
/// `ERROR_ACCESS_DENIED`: what opening the clipboard reports while another
/// program holds it open.
pub(in crate::platform) const CLIPBOARD_HELD: u32 = 5;
/// How many times opening the clipboard is tried, and the pause between.
const OPEN_ATTEMPTS: u32 = 5;
const OPEN_PAUSE: Duration = Duration::from_millis(30);

const HEADER_BYTES: usize = 124;
const BI_BITFIELDS: u32 = 3;
/// `LCS_sRGB`: the colour space tag, 'sRGB' as a number.
const COLOUR_SPACE_SRGB: u32 = 0x7352_4742;
/// `LCS_GM_IMAGES`: the rendering intent for photographs.
const INTENT_IMAGES: u32 = 4;

/// Why an image was not put on the clipboard.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CopyFailure {
    /// Another program held the clipboard open through every try.
    Busy,
    /// Windows refused, with its error code.
    Failed(u32),
}

impl Display for CopyFailure {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            CopyFailure::Busy => formatter.write_str("another program is using the clipboard"),
            CopyFailure::Failed(code) => write!(formatter, "the clipboard refused (error 0x{code:08X})"),
        }
    }
}

/// Put the image on the clipboard, replacing what it held: as a DIB, as the
/// finished `png` bytes, and marked to stay on this PC.
pub fn copy_image(owner: WindowHandle, pixels: &ImagePixels, png: &[u8]) -> Result<(), CopyFailure> {
    copy_marked(owner, (pixels, png), false)
}

/// As `copy_image`, also kept out of the clipboard history: an image the
/// editor may still change, which the clipboard then follows.
pub fn copy_image_unlisted(owner: WindowHandle, pixels: &ImagePixels, png: &[u8]) -> Result<(), CopyFailure> {
    copy_marked(owner, (pixels, png), true)
}

fn copy_marked(owner: WindowHandle, (pixels, png): (&ImagePixels, &[u8]), unlisted: bool) -> Result<(), CopyFailure> {
    let dib = dib_v5(pixels);
    open_with_retries(
        || {
            // SAFETY: opens the clipboard for this thread's window; closed below.
            unsafe { OpenClipboard(Some(owner.hwnd())) }.map_err(|_| most_recent_error_code())
        },
        std::thread::sleep,
    )?;
    let failed = |error: Error| match error {
        Error::ClipboardFailed(code) => CopyFailure::Failed(code),
        _ => CopyFailure::Failed(0),
    };
    // SAFETY: registers a format by a null-terminated name that outlives the
    // call.
    let png_format = unsafe { RegisterClipboardFormatW(w!("PNG")) };
    let result = fill_marked(unlisted, |fill| match fill {
        // SAFETY: empties the clipboard opened above, which is closed below.
        Fill::Empty => unsafe { EmptyClipboard() }.map_err(|_| CopyFailure::Failed(most_recent_error_code())),
        Fill::Dib => put_bytes(DIB_V5_FORMAT, &dib).map_err(failed),
        Fill::Png => put_bytes(png_format, png).map_err(failed),
        Fill::KeepLocal => keep_local().map_err(failed),
        Fill::KeepOutOfHistory => keep_out_of_history().map_err(failed),
    });
    // SAFETY: closes the clipboard opened above.
    let _ = unsafe { CloseClipboard() };
    result
}

/// One step of filling the open clipboard with an image.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Fill {
    Empty,
    Dib,
    Png,
    KeepLocal,
    KeepOutOfHistory,
}

/// Fill the open clipboard through `fill`: emptied, the image's formats,
/// then its marks, kept out of the history when `unlisted`. An unlisted copy
/// that fails once emptied is emptied again, so no part of it is left on
/// the clipboard unmarked; the failure is reported all the same.
fn fill_marked(unlisted: bool, mut fill: impl FnMut(Fill) -> Result<(), CopyFailure>) -> Result<(), CopyFailure> {
    fill(Fill::Empty)?;
    let marks: &[Fill] = if unlisted { &[Fill::KeepLocal, Fill::KeepOutOfHistory] } else { &[Fill::KeepLocal] };
    let result = [Fill::Dib, Fill::Png].iter().chain(marks).try_for_each(|step| fill(*step));
    if let (Err(_), true) = (result, unlisted) {
        if let Err(failure) = fill(Fill::Empty) {
            eprintln!("hexway: an image the clipboard history was to skip could not be taken off the clipboard: {failure}");
        }
    }
    result
}

/// `open_with_schedule` as a copy the person waits for tries it.
pub(in crate::platform) fn open_with_retries(open: impl FnMut() -> Result<(), u32>, pause: impl FnMut(Duration)) -> Result<(), CopyFailure> {
    open_with_schedule(&[OPEN_PAUSE; OPEN_ATTEMPTS as usize - 1], open, pause)
}

/// Open the clipboard with `open`, which gives the Windows error code of a
/// refusal. A held clipboard is tried again after each of `pauses`, handed to
/// `pause` in turn, then reported as busy; any other refusal ends it at once.
pub(in crate::platform) fn open_with_schedule(
    pauses: &[Duration],
    mut open: impl FnMut() -> Result<(), u32>,
    mut pause: impl FnMut(Duration),
) -> Result<(), CopyFailure> {
    let mut pauses = pauses.iter();
    loop {
        match (open(), pauses.next()) {
            (Ok(()), _) => return Ok(()),
            (Err(CLIPBOARD_HELD), Some(next)) => pause(*next),
            (Err(CLIPBOARD_HELD), None) => return Err(CopyFailure::Busy),
            (Err(code), _) => return Err(CopyFailure::Failed(code)),
        }
    }
}

/// The image as a `CF_DIBV5` block: the 124-byte header, then the rows
/// bottom first. The masks describe the pixels as they are, blue in the low
/// byte and alpha in the high one. A captured pixel is opaque, or empty with
/// no colour, so premultiplied and straight alpha agree.
pub(super) fn dib_v5(pixels: &ImagePixels) -> Vec<u8> {
    let (width, height) = (pixels.width(), pixels.height());
    let image_bytes = pixels.bytes().len();
    let mut block = Vec::with_capacity(HEADER_BYTES + image_bytes);
    let mut put = |value: u32| block.extend_from_slice(&value.to_le_bytes());
    put(HEADER_BYTES as u32);
    put(width);
    put(height);
    // Planes 1 and 32 bits to a pixel share a word.
    put(1 | (32 << 16));
    put(BI_BITFIELDS);
    put(image_bytes as u32);
    put(0);
    put(0);
    put(0);
    put(0);
    for mask in [0x00FF_0000, 0x0000_FF00, 0x0000_00FF, 0xFF00_0000] {
        put(mask);
    }
    put(COLOUR_SPACE_SRGB);
    // The colour endpoints and the three gammas, which sRGB makes unused.
    for _ in 0..12 {
        put(0);
    }
    put(INTENT_IMAGES);
    // The embedded profile's place and size, and a reserved word.
    for _ in 0..3 {
        put(0);
    }
    debug_assert_eq!(block.len(), HEADER_BYTES);
    for row in pixels.bytes().chunks_exact(width as usize * 4).rev() {
        block.extend_from_slice(row);
    }
    block
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{CopyFailure, Fill, HEADER_BYTES, OPEN_ATTEMPTS, dib_v5, fill_marked, open_with_retries, open_with_schedule};
    use crate::platform::ImagePixels;
    use std::cell::{Cell, RefCell};
    use std::time::Duration;

    /// The steps a fill took on a fake clipboard that refuses `refused`.
    fn filled(unlisted: bool, refused: Option<Fill>) -> (Result<(), CopyFailure>, Vec<Fill>) {
        let steps = RefCell::new(Vec::new());
        let result = fill_marked(unlisted, |step| {
            steps.borrow_mut().push(step);
            if Some(step) == refused { Err(CopyFailure::Failed(87)) } else { Ok(()) }
        });
        (result, steps.into_inner())
    }

    #[test]
    fn an_unlisted_image_that_cannot_be_marked_is_taken_off_the_clipboard_and_the_copy_fails() {
        use Fill::{Dib, Empty, KeepLocal, KeepOutOfHistory, Png};
        assert_eq!(filled(true, None), (Ok(()), vec![Empty, Dib, Png, KeepLocal, KeepOutOfHistory]));
        assert_eq!(filled(false, None), (Ok(()), vec![Empty, Dib, Png, KeepLocal]), "a listed copy is never kept out");
        let failed = Err(CopyFailure::Failed(87));
        assert_eq!(filled(true, Some(KeepOutOfHistory)), (failed, vec![Empty, Dib, Png, KeepLocal, KeepOutOfHistory, Empty]));
        assert_eq!(filled(true, Some(KeepLocal)), (failed, vec![Empty, Dib, Png, KeepLocal, Empty]));
        assert_eq!(filled(false, Some(KeepLocal)), (failed, vec![Empty, Dib, Png, KeepLocal]), "as before for a listed copy");
    }

    fn word(block: &[u8], offset: usize) -> u32 {
        u32::from_le_bytes(block[offset..offset + 4].try_into().unwrap())
    }

    #[test]
    fn the_dib_header_describes_a_32_bit_bottom_up_image_with_an_alpha_mask() {
        let top = [1, 2, 3, 255];
        let bottom = [4, 5, 6, 255];
        let pixels = ImagePixels::new(2, 2, [top, top, bottom, bottom].concat()).unwrap();
        let block = dib_v5(&pixels);
        assert_eq!(block.len(), HEADER_BYTES + 16);
        assert_eq!(word(&block, 0), 124, "bV5Size");
        assert_eq!((word(&block, 4), word(&block, 8)), (2, 2), "a positive height is bottom-up");
        assert_eq!(u16::from_le_bytes([block[12], block[13]]), 1, "planes");
        assert_eq!(u16::from_le_bytes([block[14], block[15]]), 32, "bits to a pixel");
        assert_eq!(word(&block, 16), 3, "BI_BITFIELDS");
        assert_eq!(word(&block, 20), 16, "size of the image");
        assert_eq!(word(&block, 32), 0, "no palette");
        assert_eq!(
            [word(&block, 40), word(&block, 44), word(&block, 48), word(&block, 52)],
            [0x00FF_0000, 0x0000_FF00, 0x0000_00FF, 0xFF00_0000],
            "red, green, blue, alpha masks"
        );
        assert_eq!(&block[56..60], b"BGRs", "LCS_sRGB, 'sRGB' little-endian");
        assert_eq!(word(&block, 108), 4, "the intent");
        assert_eq!((word(&block, 112), word(&block, 116)), (0, 0), "no embedded profile");
    }

    #[test]
    fn the_dib_rows_run_bottom_first() {
        let top = [1, 2, 3, 255];
        let bottom = [4, 5, 6, 255];
        let pixels = ImagePixels::new(2, 2, [top, top, bottom, bottom].concat()).unwrap();
        let block = dib_v5(&pixels);
        assert_eq!(&block[HEADER_BYTES..HEADER_BYTES + 4], &bottom);
        assert_eq!(&block[HEADER_BYTES + 8..HEADER_BYTES + 12], &top);
    }

    #[test]
    fn a_clipboard_another_program_holds_is_retried_and_then_busy() {
        let tries = Cell::new(0);
        let pauses = Cell::new(0);
        let held = open_with_retries(
            || {
                tries.set(tries.get() + 1);
                Err(5)
            },
            |_| pauses.set(pauses.get() + 1),
        );
        assert_eq!(held, Err(CopyFailure::Busy));
        assert_eq!((tries.get(), pauses.get()), (OPEN_ATTEMPTS, OPEN_ATTEMPTS - 1));
    }

    #[test]
    fn a_clipboard_that_frees_up_is_opened_and_any_other_refusal_is_not_retried() {
        let tries = Cell::new(0);
        let freed = open_with_retries(
            || {
                tries.set(tries.get() + 1);
                if tries.get() < 3 { Err(5) } else { Ok(()) }
            },
            |_| {},
        );
        assert_eq!((freed, tries.get()), (Ok(()), 3));
        let tries = Cell::new(0);
        let refused = open_with_retries(
            || {
                tries.set(tries.get() + 1);
                Err(1400)
            },
            |_| {},
        );
        assert_eq!((refused, tries.get()), (Err(CopyFailure::Failed(1400)), 1));
    }

    #[test]
    fn a_held_clipboard_is_tried_once_more_than_its_schedule_has_pauses() {
        let schedule = [15, 30, 60].map(Duration::from_millis);
        for (refusals, expected, tries) in [(0, Ok(()), 1), (3, Ok(()), 4), (9, Err(CopyFailure::Busy), 4)] {
            let (tried, paused) = (Cell::new(0), RefCell::new(Vec::new()));
            let opened = open_with_schedule(
                &schedule,
                || {
                    tried.set(tried.get() + 1);
                    if tried.get() > refusals { Ok(()) } else { Err(5) }
                },
                |pause| paused.borrow_mut().push(pause),
            );
            assert_eq!((opened, tried.get()), (expected, tries));
            assert_eq!(paused.into_inner(), schedule[..tries - 1]);
        }
        let shipped = RefCell::new(Vec::new());
        let _ = open_with_retries(|| Err(5), |pause| shipped.borrow_mut().push(pause));
        assert_eq!(shipped.into_inner(), [Duration::from_millis(30); 4]);
    }
}
