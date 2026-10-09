//! The settings window's own icon, made at runtime: Hexway's executable
//! carries no icon resource, so Alt+Tab and Explorer's taskbar would show the
//! generic one. The pixels come drawn by the render device; here they become
//! a small and a big `HICON`, handed to the window with a posted
//! `WM_SETICON`. An icon must outlive the window that shows it, so the owner
//! drops it after the window.

// -- Windows Imports --
use windows::Win32::Foundation::{LPARAM, WPARAM};
use windows::Win32::Graphics::Gdi::{CreateBitmap, DeleteObject, HGDIOBJ};
use windows::Win32::UI::HiDpi::GetSystemMetricsForDpi;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateIconIndirect, DestroyIcon, HICON, ICON_BIG, ICON_SMALL, ICONINFO, PostMessageW,
    SM_CXICON, SM_CXSMICON, WM_SETICON,
};
use windows::core::BOOL;

// -- Crate Imports --
use super::image_pixels::ImagePixels;
use super::window::WindowHandle;

/// The pixel sides of the small and the big icon at `dpi`.
pub fn icon_sides(dpi: u32) -> (u32, u32) {
    // SAFETY: two system metric queries.
    unsafe {
        (
            GetSystemMetricsForDpi(SM_CXSMICON, dpi).max(1) as u32,
            GetSystemMetricsForDpi(SM_CXICON, dpi).max(1) as u32,
        )
    }
}

/// A window's small and big icon, destroyed on drop.
pub struct OwnIcon {
    small: HICON,
    big: HICON,
}

impl OwnIcon {
    /// The icons from premultiplied pixels, or `None` when Windows refuses
    /// either.
    pub fn new(small: &ImagePixels, big: &ImagePixels) -> Option<OwnIcon> {
        let small = icon_from(small)?;
        let Some(big) = icon_from(big) else {
            // SAFETY: the icon made just above, not yet handed to anything.
            unsafe {
                let _ = DestroyIcon(small);
            }
            return None;
        };
        Some(OwnIcon { small, big })
    }

    /// Show the icons on `window`, through its default processing.
    pub fn set_on(&self, window: WindowHandle) {
        for (kind, icon) in [(ICON_SMALL, self.small), (ICON_BIG, self.big)] {
            // SAFETY: posts to one of this thread's own windows; the icon
            // lives as long as this value, which outlives the window.
            unsafe {
                let _ = PostMessageW(
                    Some(window.hwnd()),
                    WM_SETICON,
                    WPARAM(kind as usize),
                    LPARAM(icon.0 as isize),
                );
            }
        }
    }
}

impl Drop for OwnIcon {
    fn drop(&mut self) {
        // SAFETY: the icons made in `new`, destroyed once.
        unsafe {
            let _ = DestroyIcon(self.small);
            let _ = DestroyIcon(self.big);
        }
    }
}

/// An icon from premultiplied BGRA pixels. An icon's colour bitmap holds
/// straight alpha, so the colours are divided back out first.
fn icon_from(pixels: &ImagePixels) -> Option<HICON> {
    let mut bytes = pixels.bytes().to_vec();
    for pixel in bytes.chunks_exact_mut(4) {
        let alpha = u32::from(pixel[3]);
        if alpha > 0 && alpha < 255 {
            for channel in &mut pixel[..3] {
                *channel = ((u32::from(*channel) * 255 + alpha / 2) / alpha).min(255) as u8;
            }
        }
    }
    let (width, height) = (pixels.width() as i32, pixels.height() as i32);
    // The colour's alpha decides; the one-bit mask is all zero bits, its rows
    // padded to whole 16-bit words as a monochrome bitmap's are.
    let mask_bits = vec![0u8; (width as usize).div_ceil(16) * 2 * height as usize];
    // SAFETY: a colour bitmap and a mask from bytes of exactly their sizes;
    // both are deleted once the icon has copied them.
    unsafe {
        let colour = CreateBitmap(width, height, 1, 32, Some(bytes.as_ptr().cast()));
        let mask = CreateBitmap(width, height, 1, 1, Some(mask_bits.as_ptr().cast()));
        let information = ICONINFO {
            fIcon: BOOL(1),
            xHotspot: 0,
            yHotspot: 0,
            hbmMask: mask,
            hbmColor: colour,
        };
        let icon = CreateIconIndirect(&information);
        let _ = DeleteObject(HGDIOBJ(colour.0));
        let _ = DeleteObject(HGDIOBJ(mask.0));
        icon.ok()
    }
}
