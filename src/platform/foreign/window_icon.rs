//! A window's own icon, as it gives it: asked with `WM_GETICON` under a short
//! timeout that also gives up on a window that stops answering, else read
//! from its class. Sending waits on the window's thread, so this runs on the
//! imagery worker only. The handle the window hands over may be destroyed by
//! its owner at any time, so a copy at the exact size wanted is made at once
//! and every handle and bitmap made here is freed here. An icon with no alpha
//! takes its shape from its mask.

// -- Windows Imports --
use windows::Win32::Foundation::{HANDLE, LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{
    CopyImage, DestroyIcon, GCLP_HICON, GCLP_HICONSM, GetClassLongPtrW, GetIconInfo, HICON,
    ICON_BIG, ICON_SMALL2, ICONINFO, IMAGE_FLAGS, IMAGE_ICON, IsHungAppWindow, LR_COPYFROMRESOURCE,
    SMTO_ABORTIFHUNG, SMTO_BLOCK, SMTO_ERRORONEXIT, SendMessageTimeoutW, WM_GETICON,
};

// -- Crate Imports --
use super::foreign_window::ForeignWindow;
use crate::platform::image_pixels::{AlphaKind, ImagePixels, classify_alpha, to_premultiplied};
use crate::platform::shell_icon::{IconResult, bitmap_bytes};

/// How long a window may take to hand over its icon.
const ANSWER_WAIT_MILLISECONDS: u32 = 200;
/// Below this many pixels the small icon is asked for first.
const SMALL_ICON_PIXELS: u32 = 24;

/// The icon `window` shows for itself, `pixels` square. Worker only.
pub fn window_icon(window: ForeignWindow, pixels: u32) -> IconResult {
    let handle = window.handle();
    // SAFETY: a read of the window manager's own record of the window.
    if !window.is_alive() || unsafe { IsHungAppWindow(handle) }.as_bool() {
        return IconResult::Unavailable;
    }
    let order = if pixels < SMALL_ICON_PIXELS {
        [ICON_SMALL2, ICON_BIG]
    } else {
        [ICON_BIG, ICON_SMALL2]
    };
    let asked = order.into_iter().find_map(|kind| {
        let mut answer = 0usize;
        // SAFETY: sends one message and waits at most the timeout; a window
        // that stops answering is given up on at once.
        let sent = unsafe {
            SendMessageTimeoutW(
                handle,
                WM_GETICON,
                WPARAM(kind as usize),
                LPARAM(0),
                SMTO_ABORTIFHUNG | SMTO_BLOCK | SMTO_ERRORONEXIT,
                ANSWER_WAIT_MILLISECONDS,
                Some(&mut answer),
            )
        };
        (sent.0 != 0 && answer != 0).then_some(answer)
    });
    // SAFETY: reads the class's icons, which the class keeps.
    let class = || unsafe {
        [GCLP_HICON, GCLP_HICONSM]
            .into_iter()
            .map(|index| GetClassLongPtrW(handle, index))
            .find(|icon| *icon != 0)
    };
    let Some(icon) = asked.or_else(class) else {
        return IconResult::Unavailable;
    };
    icon_pixels(HICON(icon as *mut core::ffi::c_void), pixels)
        .map_or(IconResult::Unavailable, IconResult::Pixels)
}

/// `icon` copied at `pixels` square, as premultiplied BGRA: from its
/// resource when it has one, else scaled from the image it holds. The copy
/// and its bitmaps are freed; the original is left to its owner.
pub(in crate::platform) fn icon_pixels(icon: HICON, pixels: u32) -> Option<ImagePixels> {
    let side = pixels.clamp(1, 256) as i32;
    // SAFETY: copies the icon at the size wanted; the copy is ours to free.
    let copy = unsafe {
        CopyImage(HANDLE(icon.0), IMAGE_ICON, side, side, LR_COPYFROMRESOURCE)
            .or_else(|_| CopyImage(HANDLE(icon.0), IMAGE_ICON, side, side, IMAGE_FLAGS(0)))
    }
    .ok()?;
    let copy = HICON(copy.0);
    let mut information = ICONINFO::default();
    // SAFETY: reads the copy's bitmaps, which become ours to delete, and
    // destroys the copy.
    let read = unsafe {
        let read = GetIconInfo(copy, &mut information);
        let _ = DestroyIcon(copy);
        read
    };
    read.ok()?;
    let mask = bitmap_bytes(information.hbmMask);
    if information.hbmColor.is_invalid() {
        return None;
    }
    let (width, height, mut bytes) = bitmap_bytes(information.hbmColor)?;
    if classify_alpha(&bytes) == AlphaKind::Absent {
        if let Some((_, _, mask)) = mask
            .filter(|(mask_width, mask_height, _)| (*mask_width, *mask_height) == (width, height))
        {
            apply_mask(&mut bytes, &mask);
        }
    }
    to_premultiplied(&mut bytes);
    ImagePixels::new(width, height, bytes)
}

/// Give an icon with no alpha its shape: a black mask pixel is opaque, a
/// white one clear.
fn apply_mask(bytes: &mut [u8], mask: &[u8]) {
    for (pixel, masked) in bytes.chunks_exact_mut(4).zip(mask.chunks_exact(4)) {
        if masked[0] == 0 {
            pixel[3] = 255;
        } else {
            pixel.copy_from_slice(&[0, 0, 0, 0]);
        }
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{apply_mask, icon_pixels};
    use windows::Win32::Graphics::Gdi::{CreateBitmap, DeleteObject, HGDIOBJ};
    use windows::Win32::UI::WindowsAndMessaging::{CreateIconIndirect, DestroyIcon, ICONINFO};
    use windows::core::BOOL;

    #[test]
    fn a_mask_makes_its_black_pixels_opaque_and_its_white_ones_clear() {
        let mut bytes = vec![10, 20, 30, 0, 40, 50, 60, 0];
        apply_mask(&mut bytes, &[0, 0, 0, 0, 255, 255, 255, 0]);
        assert_eq!(bytes, [10, 20, 30, 255, 0, 0, 0, 0]);
    }

    #[test]
    fn a_32_bit_icon_with_no_alpha_reads_its_shape_from_its_mask() {
        const SIDE: i32 = 16;
        // Every pixel a colour with zero alpha; the mask black over the top
        // half and white under it, each row one 16-bit word.
        let colour_bits: Vec<u8> = [10, 20, 200, 0].repeat((SIDE * SIDE) as usize);
        let mask_bits: Vec<u8> = (0..SIDE).flat_map(|row| [if row < SIDE / 2 { 0x00 } else { 0xFF }; 2]).collect();
        // SAFETY: a colour bitmap and a mask from bytes of exactly their
        // sizes, deleted once the icon has copied them; the icon is
        // destroyed after it is read.
        let pixels = unsafe {
            let colour = CreateBitmap(SIDE, SIDE, 1, 32, Some(colour_bits.as_ptr().cast()));
            let mask = CreateBitmap(SIDE, SIDE, 1, 1, Some(mask_bits.as_ptr().cast()));
            let information = ICONINFO { fIcon: BOOL(1), xHotspot: 0, yHotspot: 0, hbmMask: mask, hbmColor: colour };
            let icon = CreateIconIndirect(&information);
            let _ = DeleteObject(HGDIOBJ(colour.0));
            let _ = DeleteObject(HGDIOBJ(mask.0));
            let icon = icon.expect("an icon");
            let pixels = icon_pixels(icon, SIDE as u32);
            let _ = DestroyIcon(icon);
            pixels.expect("read")
        };
        assert_eq!((pixels.width(), pixels.height()), (SIDE as u32, SIDE as u32));
        for (index, pixel) in pixels.bytes().chunks_exact(4).enumerate() {
            let row = index as i32 / SIDE;
            let expected: [u8; 4] = if row < SIDE / 2 { [10, 20, 200, 255] } else { [0, 0, 0, 0] };
            assert_eq!(pixel, expected, "pixel {index}, row {row}");
        }
    }
}
