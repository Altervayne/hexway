//! One screen's pixels as the desktop shows them now, copied through GDI from
//! the screen's drawing context into a 32-bit top-down DIB section. GDI needs
//! no device and runs on any thread, so a grab belongs on a worker. Layered
//! windows are included (`CAPTUREBLT`); a window left out of captures, such as
//! a screen tool's overlay, is not. GDI leaves the alpha byte undefined, zero
//! in practice, so every pixel is forced opaque before it becomes
//! `ImagePixels`: an image with zero alpha would upload invisible.

// -- Std Imports --
use std::fmt::{self, Display, Formatter};

// -- Windows Imports --
use windows::Win32::Graphics::Gdi::{
    BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BitBlt, CAPTUREBLT, CreateCompatibleDC, CreateDIBSection,
    DIB_RGB_COLORS, DeleteDC, DeleteObject, GdiFlush, GetDC, HDC, ReleaseDC, SRCCOPY, SelectObject,
};

// -- Crate Imports --
use super::super::image_pixels::ImagePixels;
use super::super::monitor::ScreenRectangle;

/// Why a screen could not be grabbed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GrabFailure {
    /// The area holds no pixel.
    EmptyArea,
    /// Windows gave no drawing context or no bitmap, with its error code.
    NoBitmap(u32),
    /// The copy itself failed, with its error code: the secure desktop or a
    /// session switch is in front.
    CopyRefused(u32),
}

impl Display for GrabFailure {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            GrabFailure::EmptyArea => formatter.write_str("the area is empty"),
            GrabFailure::NoBitmap(code) => write!(formatter, "no bitmap to copy into (hresult 0x{code:08X})"),
            GrabFailure::CopyRefused(code) => write!(formatter, "the copy was refused (hresult 0x{code:08X})"),
        }
    }
}

// ###############
// # Screen grab #
// ###############

/// The pixels of `area` (physical desktop pixels, one screen's bounds),
/// opaque, top row first.
#[cfg_attr(not(test), expect(dead_code, reason = "no screen tool grabs a screen yet"))]
pub fn grab_screen(area: ScreenRectangle) -> Result<ImagePixels, GrabFailure> {
    let width = area.right - area.left;
    let height = area.bottom - area.top;
    if width <= 0 || height <= 0 {
        return Err(GrabFailure::EmptyArea);
    }
    let mut bytes = copy_screen(area, width, height)?;
    force_opaque(&mut bytes);
    ImagePixels::new(width as u32, height as u32, bytes).ok_or(GrabFailure::EmptyArea)
}

/// Every pixel's alpha set to opaque, its colour untouched. Opaque BGRA is
/// premultiplied as it stands.
fn force_opaque(bytes: &mut [u8]) {
    for pixel in bytes.chunks_exact_mut(4) {
        pixel[3] = u8::MAX;
    }
}

/// Copy `width` by `height` pixels from the screen at `area`'s top-left.
fn copy_screen(area: ScreenRectangle, width: i32, height: i32) -> Result<Vec<u8>, GrabFailure> {
    // SAFETY: the screen's context, released below on every path.
    let screen = unsafe { GetDC(None) };
    if screen.is_invalid() {
        return Err(GrabFailure::NoBitmap(0));
    }
    // SAFETY: a memory context like the screen's, deleted below on every path.
    let memory = unsafe { CreateCompatibleDC(Some(screen)) };
    let copied = if memory.is_invalid() {
        Err(GrabFailure::NoBitmap(0))
    } else {
        let copied = copy_through(screen, memory, area, width, height);
        // SAFETY: the memory context made above, its own bitmap selected back.
        unsafe {
            let _ = DeleteDC(memory);
        }
        copied
    };
    // SAFETY: the screen context taken above, released once.
    unsafe {
        ReleaseDC(None, screen);
    }
    copied
}

/// Copy through a DIB section selected into `memory`, and read its bytes.
fn copy_through(screen: HDC, memory: HDC, area: ScreenRectangle, width: i32, height: i32) -> Result<Vec<u8>, GrabFailure> {
    let info = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: width,
            // Negative: rows top-down.
            biHeight: -height,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        },
        ..Default::default()
    };
    let mut bits = std::ptr::null_mut();
    // SAFETY: `info` describes a 32-bit top-down section; `bits` receives
    // its memory, which lives until the bitmap is deleted.
    let bitmap = unsafe { CreateDIBSection(Some(memory), &info, DIB_RGB_COLORS, &mut bits, None, 0) }
        .map_err(|error| GrabFailure::NoBitmap(error.code().0 as u32))?;
    let length = width as usize * height as usize * 4;
    // SAFETY: the section goes into the memory context for the copy and out
    // again after; its memory holds `length` bytes, every row a multiple of
    // four, and is read only once GDI has finished the copy. The section is
    // deleted once, after it is selected out.
    unsafe {
        let previous = SelectObject(memory, bitmap.into());
        let copied = BitBlt(memory, 0, 0, width, height, Some(screen), area.left, area.top, SRCCOPY | CAPTUREBLT);
        let _ = GdiFlush();
        let bytes = match copied {
            Ok(()) if !bits.is_null() => Ok(std::slice::from_raw_parts(bits as *const u8, length).to_vec()),
            Ok(()) => Err(GrabFailure::NoBitmap(0)),
            Err(error) => Err(GrabFailure::CopyRefused(error.code().0 as u32)),
        };
        SelectObject(memory, previous);
        let _ = DeleteObject(bitmap.into());
        bytes
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{GrabFailure, force_opaque, grab_screen};
    use crate::platform::ScreenRectangle;

    #[test]
    fn every_pixel_is_forced_opaque_and_keeps_its_colour() {
        let mut bytes = vec![10, 20, 30, 0, 200, 100, 50, 0, 1, 2, 3, 128, 0, 0, 0, 255];
        force_opaque(&mut bytes);
        assert_eq!(bytes, [10, 20, 30, 255, 200, 100, 50, 255, 1, 2, 3, 255, 0, 0, 0, 255]);
        let mut empty: Vec<u8> = Vec::new();
        force_opaque(&mut empty);
        assert!(empty.is_empty());
    }

    #[test]
    fn an_empty_area_is_refused_before_the_screen_is_touched() {
        let flat = ScreenRectangle { left: 0, top: 0, right: 1920, bottom: 0 };
        assert_eq!(grab_screen(flat), Err(GrabFailure::EmptyArea));
        let inverted = ScreenRectangle { left: 100, top: 0, right: 0, bottom: 1080 };
        assert_eq!(grab_screen(inverted), Err(GrabFailure::EmptyArea));
    }
}
