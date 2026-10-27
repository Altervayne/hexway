//! A jump list item's own icon at an exact pixel size: a link's icon
//! location, extracted from its file at that size, or a shell item's icon,
//! its file type's or folder's, from the shell's image factory. Extracting
//! from a file reads it, so the cached pass leaves a location to the full
//! one. A network path is never touched, nor an item with no file system
//! path. Called on the imagery worker in its own apartment.

// -- Windows Imports --
use windows::Win32::Foundation::S_OK;
use windows::Win32::System::Com::CoTaskMemFree;
use windows::Win32::UI::Shell::{IShellItemImageFactory, SHDefExtractIconW, SIGDN_FILESYSPATH};
use windows::Win32::UI::WindowsAndMessaging::{DestroyIcon, HICON};
use windows::core::{HSTRING, Interface};

// -- Crate Imports --
use super::recent::shell_item;
use crate::config::expand_environment_variables;
use crate::jump::JumpIcon;
use crate::platform::foreign::icon_pixels;
use crate::platform::path_probe::is_network_path;
use crate::platform::shell_icon::factory_icon;
use crate::platform::{IconPass, IconResult};

/// The icon `icon` names, `pixels` square.
pub(in crate::platform) fn jump_icon(icon: &JumpIcon, pixels: u32, pass: IconPass) -> IconResult {
    match icon {
        JumpIcon::Location { .. } if pass == IconPass::Cached => IconResult::NotCached,
        JumpIcon::Location { path, index } => location_icon(path, *index, pixels),
        JumpIcon::Item(bytes) => item_icon(bytes, pixels, pass),
    }
}

/// The icon at `index` in the file `path`; `%VAR%` expands here.
fn location_icon(path: &str, index: i32, pixels: u32) -> IconResult {
    let expanded = expand_environment_variables(path.trim());
    if expanded.is_empty() || is_network_path(&expanded) {
        return IconResult::Unavailable;
    }
    let side = pixels.clamp(1, 256);
    let mut icon = HICON::default();
    // SAFETY: a NUL-terminated path that outlives the call, and one icon
    // handle it writes, which is ours to destroy.
    let found = unsafe { SHDefExtractIconW(&HSTRING::from(expanded.as_str()), index, 0, Some(&mut icon), None, side) };
    if found != S_OK || icon.is_invalid() {
        return IconResult::Unavailable;
    }
    let read = icon_pixels(icon, side);
    // SAFETY: the extracted icon is destroyed once, after it is copied.
    unsafe {
        let _ = DestroyIcon(icon);
    }
    read.map_or(IconResult::Unavailable, IconResult::Pixels)
}

/// The icon of the shell item an absolute ID list kept as `bytes` stands
/// for; none for an item on a network share, nor for one with no file
/// system path (a WebDAV or FTP item), whose icon could reach the network.
fn item_icon(bytes: &[u8], pixels: u32, pass: IconPass) -> IconResult {
    // SAFETY: COM calls on this thread's apartment; the path's text is freed
    // once after it is read, and every interface is released when it drops.
    let factory = unsafe {
        let Some(item) = shell_item(bytes) else {
            return IconResult::Unavailable;
        };
        let Ok(path) = item.GetDisplayName(SIGDN_FILESYSPATH) else {
            return IconResult::Unavailable;
        };
        let text = path.to_string().unwrap_or_default();
        CoTaskMemFree(Some(path.0 as *const core::ffi::c_void));
        if text.is_empty() || is_network_path(&text) {
            return IconResult::Unavailable;
        }
        item.cast::<IShellItemImageFactory>()
    };
    factory.map_or(IconResult::Unavailable, |factory| factory_icon(&factory, pixels, pass))
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::jump_icon;
    use crate::jump::JumpIcon;
    use crate::platform::{IconPass, IconResult};

    #[test]
    fn a_location_on_a_share_is_never_extracted_however_it_is_spelled() {
        let at = |path: &str| JumpIcon::Location { path: path.to_owned(), index: 0 };
        for share in [r"\\host\share\app.exe", "//host/share/app.exe", r"\\?\UNC\host\share\app.exe", r"\??\UNC\host\share\app.exe"] {
            assert_eq!(jump_icon(&at(share), 16, IconPass::Full), IconResult::Unavailable, "{share}");
        }
        assert_eq!(jump_icon(&at(""), 16, IconPass::Full), IconResult::Unavailable, "no location");
        assert_eq!(jump_icon(&at(r"C:\app.exe"), 16, IconPass::Cached), IconResult::NotCached, "the full pass reads files");
        assert_eq!(jump_icon(&JumpIcon::Item(vec![4, 0, 9]), 16, IconPass::Full), IconResult::Unavailable, "not one whole ID list");
    }
}
