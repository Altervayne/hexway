//! An app's or a file's icon at an exact pixel size, from the shell's image
//! factory, as premultiplied BGRA. Its framed answer above 48 px is
//! replaced, as `framed_icon` tells it. Two passes: the first answers only from the
//! shell's own icon cache, which is quick, and the second extracts what the
//! first missed. A jump list item's own icon is made in `jump_lists`. A
//! network path is never touched: one dead share would hold every icon
//! behind it for tens of seconds. Called on the imagery worker in its own
//! apartment; the bitmap the shell hands over is freed here.

// -- Windows Imports --
use windows::Win32::Foundation::SIZE;
use windows::Win32::Graphics::Gdi::{
    BI_RGB, BITMAP, BITMAPINFO, BITMAPINFOHEADER, CreateCompatibleDC, DIB_RGB_COLORS, DeleteDC,
    DeleteObject, GetDIBits, GetObjectW, HBITMAP, HGDIOBJ,
};
use windows::Win32::UI::Shell::{
    IShellItemImageFactory, SHCreateItemFromParsingName, SIIGBF, SIIGBF_ICONONLY, SIIGBF_INCACHEONLY,
};
use windows::core::PCWSTR;

// -- Crate Imports --
use super::framed_icon::{UNFRAMED_SIDE, is_framed, looks_framed};
use super::image_pixels::{ImagePixels, to_premultiplied};
use super::jump_lists::jump_icon;
use super::path_probe::is_network_path;
use crate::config::expand_environment_variables;
use crate::jump::JumpIcon;

/// What an icon is of.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum IconSource {
    /// An AppsFolder app, by its parsing name.
    App(String),
    /// A file, folder or program; `%VAR%` expands here.
    Path(String),
    /// A path as well, an icon smaller than asked given at its own size.
    File(String),
    /// A jump list item's own icon.
    Jump(JumpIcon),
}

/// Which pass an extraction is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IconPass {
    /// From the shell's icon cache only.
    Cached,
    /// Extracted, however long it takes.
    Full,
}

/// What an extraction found.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum IconResult {
    Pixels(ImagePixels),
    /// Not in the shell's cache: the full pass may find it.
    NotCached,
    /// No icon: the source is gone, unreadable, or on a network share.
    Unavailable,
}

/// The icon of `source`, `pixels` square.
pub fn shell_icon(source: &IconSource, pixels: u32, pass: IconPass) -> IconResult {
    let parsing = match source {
        IconSource::App(parsing_name) => {
            format!("shell:AppsFolder\\{}", expand_environment_variables(parsing_name))
        }
        IconSource::Path(path) | IconSource::File(path) => {
            let expanded = expand_environment_variables(path.trim());
            if is_network_path(&expanded) {
                return IconResult::Unavailable;
            }
            expanded
        }
        IconSource::Jump(icon) => return jump_icon(icon, pixels, pass),
    };
    let wide: Vec<u16> = parsing.encode_utf16().chain(std::iter::once(0)).collect();
    // SAFETY: a COM call on this thread's apartment with a NUL-terminated
    // name that outlives it.
    let factory = unsafe { SHCreateItemFromParsingName::<_, _, IShellItemImageFactory>(PCWSTR(wide.as_ptr()), None) };
    let Ok(factory) = factory else {
        return IconResult::Unavailable;
    };
    match source {
        IconSource::File(_) => unframed_icon(&factory, pixels, pass, |small, _| Some(small)),
        _ => factory_icon(&factory, pixels, pass),
    }
}

/// The icon `factory` makes, `pixels` square, in the pass `pass`.
pub(in crate::platform) fn factory_icon(factory: &IShellItemImageFactory, pixels: u32, pass: IconPass) -> IconResult {
    unframed_icon(factory, pixels, pass, |small, side| small.stretched(side))
}

/// The icon `factory` makes at `pixels`, or, for one that holds nothing so
/// large, what `fill` makes of its small one for that side.
fn unframed_icon(factory: &IShellItemImageFactory, pixels: u32, pass: IconPass, fill: fn(ImagePixels, u32) -> Option<ImagePixels>) -> IconResult {
    let flags = match pass {
        IconPass::Cached => SIIGBF_ICONONLY | SIIGBF_INCACHEONLY,
        IconPass::Full => SIIGBF_ICONONLY,
    };
    let side = pixels.clamp(1, 512);
    let answer = factory_image(factory, side, flags, pass);
    match answer {
        IconResult::Pixels(image) if looks_framed(&image) => match factory_image(factory, UNFRAMED_SIDE, flags, pass) {
            IconResult::Pixels(small) if is_framed(&image, &small) => {
                fill(small, side).map_or(IconResult::Unavailable, IconResult::Pixels)
            }
            // The full pass settles what the cache cannot.
            IconResult::NotCached => IconResult::NotCached,
            _ => IconResult::Pixels(image),
        },
        other => other,
    }
}

/// What `factory` hands over for `side` pixels, as it is.
fn factory_image(factory: &IShellItemImageFactory, side: u32, flags: SIIGBF, pass: IconPass) -> IconResult {
    let side = side as i32;
    // SAFETY: a COM call on this thread's apartment; the bitmap it hands over
    // is freed below.
    let bitmap = unsafe { factory.GetImage(SIZE { cx: side, cy: side }, flags) };
    match bitmap {
        Ok(bitmap) => bitmap_pixels(bitmap).map_or(IconResult::Unavailable, IconResult::Pixels),
        Err(_) if pass == IconPass::Cached => IconResult::NotCached,
        Err(_) => IconResult::Unavailable,
    }
}

/// A bitmap's pixels as premultiplied BGRA, top row first. The bitmap is
/// deleted, whatever happens.
fn bitmap_pixels(bitmap: HBITMAP) -> Option<ImagePixels> {
    let (width, height, mut bytes) = bitmap_bytes(bitmap)?;
    to_premultiplied(&mut bytes);
    ImagePixels::new(width, height, bytes)
}

/// A bitmap's width, height and BGRA bytes at 32 bits a pixel, top row first,
/// as the bitmap holds them. The bitmap is deleted, whatever happens.
pub(in crate::platform) fn bitmap_bytes(bitmap: HBITMAP) -> Option<(u32, u32, Vec<u8>)> {
    let object = HGDIOBJ(bitmap.0);
    let mut header = BITMAP::default();
    // SAFETY: reads the bitmap's description into a value of its size.
    let described = unsafe {
        GetObjectW(
            object,
            size_of::<BITMAP>() as i32,
            Some(&mut header as *mut BITMAP as *mut core::ffi::c_void),
        )
    };
    let (width, height) = (header.bmWidth, header.bmHeight.abs());
    let pixels = (described != 0 && width > 0 && height > 0).then(|| {
        let mut info = BITMAPINFO {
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
        let mut bytes = vec![0u8; width as usize * height as usize * 4];
        // SAFETY: a memory DC for the copy, the buffer sized for every row at
        // 32 bits a pixel, and the DC deleted after.
        let copied = unsafe {
            let context = CreateCompatibleDC(None);
            let rows = GetDIBits(
                context,
                bitmap,
                0,
                height as u32,
                Some(bytes.as_mut_ptr() as *mut core::ffi::c_void),
                &mut info,
                DIB_RGB_COLORS,
            );
            let _ = DeleteDC(context);
            rows
        };
        (copied == height).then_some(bytes)
    });
    // SAFETY: the bitmap the shell handed over is ours to delete, once.
    unsafe {
        let _ = DeleteObject(object);
    }
    let bytes = pixels.flatten()?;
    Some((width as u32, height as u32, bytes))
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{IconPass, IconResult, IconSource, shell_icon};
    use crate::platform::ComApartment;
    use crate::platform::framed_icon::looks_framed;

    /// `hh.exe` ships with Windows and holds no icon above 48 px.
    #[test]
    fn a_program_with_no_large_icon_is_given_no_frame() {
        let _apartment = ComApartment::enter_single_threaded();
        let source = IconSource::Path(r"%SystemRoot%\hh.exe".to_owned());
        for side in [49, 64, 96, 256] {
            let IconResult::Pixels(icon) = shell_icon(&source, side, IconPass::Full) else {
                panic!("an icon at {side}");
            };
            assert_eq!((icon.width(), icon.height()), (side, side));
            assert!(!looks_framed(&icon), "{side}");
        }
    }

    #[test]
    fn a_file_s_small_icon_comes_at_its_own_size_and_a_large_one_as_asked() {
        let _apartment = ComApartment::enter_single_threaded();
        for (path, side, made) in [(r"%SystemRoot%\hh.exe", 64, 48), (r"%SystemRoot%\hh.exe", 128, 48), (r"%SystemRoot%\explorer.exe", 128, 128)] {
            let IconResult::Pixels(icon) = shell_icon(&IconSource::File(path.to_owned()), side, IconPass::Full) else {
                panic!("an icon of {path} at {side}");
            };
            assert_eq!((icon.width(), icon.height()), (made, made), "{path} at {side}");
        }
    }
}
