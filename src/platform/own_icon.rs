//! The settings window's own icon, and the installer's: the program's icon
//! resource at the window's scale, so Alt+Tab and Explorer's taskbar show the
//! icon its file carries. A program built without one gets pixels the render
//! device drew instead. Either way they become a small and a big `HICON`,
//! handed to the window with a sent `WM_SETICON`. An icon must outlive the
//! window that shows it, so the owner drops it after the window. The same
//! resource gives the captions their logo as pixels.

// -- Windows Imports --
use windows::Win32::Foundation::{HINSTANCE, LPARAM, WPARAM};
use windows::Win32::Graphics::Gdi::{CreateBitmap, DeleteObject, HGDIOBJ};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::GetSystemMetricsForDpi;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateIconIndirect, DestroyIcon, HICON, ICON_BIG, ICON_SMALL, ICONINFO, IMAGE_ICON, LR_DEFAULTCOLOR,
    LoadImageW, SM_CXICON, SM_CXSMICON, SendMessageW, WM_SETICON,
};
use windows::core::{BOOL, PCWSTR};

// -- Crate Imports --
use super::foreign::icon_pixels;
use super::image_pixels::ImagePixels;
use super::window::WindowHandle;

/// The program's icon group, as its build writes it.
const ICON_RESOURCE: u16 = 1;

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

    /// The program's own icon at the sides `dpi` asks for, from its first
    /// icon resource; `None` when the program carries none.
    pub fn from_resource(dpi: u32) -> Option<OwnIcon> {
        let (small_side, big_side) = icon_sides(dpi);
        let small = load_resource_icon(small_side)?;
        let Some(big) = load_resource_icon(big_side) else {
            // SAFETY: the icon loaded just above, not yet handed to anything.
            unsafe {
                let _ = DestroyIcon(small);
            }
            return None;
        };
        Some(OwnIcon { small, big })
    }

    /// Show the icons on `window` now, through its default processing: sent,
    /// not posted, so a window shown next never shows the generic icon first.
    /// The window is this thread's own, so the call runs at once and the
    /// window procedure leaves the message to the default processing.
    pub fn set_on(&self, window: WindowHandle) {
        for (kind, icon) in [(ICON_SMALL, self.small), (ICON_BIG, self.big)] {
            // SAFETY: sends to one of this thread's own windows, which runs
            // the call on this thread; the icon lives as long as this value,
            // which outlives the window.
            unsafe {
                let _ = SendMessageW(
                    window.hwnd(),
                    WM_SETICON,
                    Some(WPARAM(kind as usize)),
                    Some(LPARAM(icon.0 as isize)),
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

/// The program's own icon `side` pixels square, as premultiplied BGRA, from
/// the resource's image of that side; `None` when the program carries none.
pub fn own_icon_pixels(side: u32) -> Option<ImagePixels> {
    let icon = load_resource_icon(side)?;
    let pixels = icon_pixels(icon, side);
    // SAFETY: the icon loaded just above, its pixels copied out.
    unsafe {
        let _ = DestroyIcon(icon);
    }
    pixels
}

/// The program's first icon resource at `side` pixels square, an icon the
/// caller destroys; `None` when the program carries none.
fn load_resource_icon(side: u32) -> Option<HICON> {
    // SAFETY: this program's own module, never freed while it runs.
    let module = unsafe { GetModuleHandleW(None) }.ok()?;
    // SAFETY: the resource's number as a name; a copy of the icon that the
    // caller destroys.
    let image = unsafe {
        LoadImageW(
            Some(HINSTANCE(module.0)),
            PCWSTR(ICON_RESOURCE as usize as *const u16),
            IMAGE_ICON,
            side as i32,
            side as i32,
            LR_DEFAULTCOLOR,
        )
    };
    image.ok().map(|image| HICON(image.0))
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
