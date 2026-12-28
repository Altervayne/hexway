//! The thumbnail Windows makes for a file, from the shell's image factory, as
//! premultiplied BGRA in its own proportions. Any type with a thumbnail
//! handler on this PC has one; any other has none, never its icon. A network
//! path, a symbolic link and a shortcut are not asked: each may lead to a
//! share. A file whose data is not here (a cloud file, an offline one) is
//! answered from the thumbnail cache alone, so nothing is downloaded. The
//! handler is another program's code: each call runs on a thread of its own,
//! which is left behind when it does not come back in time. Nothing here
//! names a file in a log.

// -- Std Imports --
use std::os::windows::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::channel;
use std::thread;
use std::time::Duration;

// -- Windows Imports --
use windows::Win32::Foundation::SIZE;
use windows::Win32::UI::Shell::{IShellItemImageFactory, SHCreateItemFromParsingName, SIIGBF, SIIGBF_INCACHEONLY, SIIGBF_THUMBNAILONLY};
use windows::core::HSTRING;

// -- Crate Imports --
use super::capture::scale_image;
use super::com::ComApartment;
use super::image_pixels::ImagePixels;
use super::path_probe::is_network_path;
use super::shell_icon::{IconResult, bitmap_bytes};

/// How long a handler may take before its thumbnail is given up.
const LIMIT: Duration = Duration::from_secs(10);

/// The most calls out at a time, those left behind among them: past it no
/// thread is added to the ones that hang.
const MOST_OUT: usize = 6;

/// The calls out now.
static OUT: AtomicUsize = AtomicUsize::new(0);

/// `FILE_ATTRIBUTE_OFFLINE`, `_RECALL_ON_OPEN` and `_RECALL_ON_DATA_ACCESS`:
/// reading such a file may fetch it.
const NOT_HERE: u32 = 0x0000_1000 | 0x0004_0000 | 0x0040_0000;

/// The endings of files that point elsewhere.
const POINTERS: [&str; 4] = ["lnk", "url", "library-ms", "search-ms"];

/// The thumbnail of the file at `path`, fitting `room` pixels across and down,
/// and no larger than the file's own picture. The path is taken as it is.
/// Blocks: call it off the UI thread.
pub fn file_thumbnail(path: &Path, room: (u32, u32)) -> IconResult {
    let Some(flags) = flags_for(path) else {
        return IconResult::Unavailable;
    };
    let (path, room) = (path.to_path_buf(), (room.0.clamp(1, 512), room.1.clamp(1, 512)));
    within(LIMIT, &OUT, MOST_OUT, move || made(path, room, flags)).flatten().map_or(IconResult::Unavailable, IconResult::Pixels)
}

/// What to ask Windows for the file at `path` with, or `None` when it is not
/// to be asked at all.
fn flags_for(path: &Path) -> Option<SIIGBF> {
    if is_network_path(&path.to_string_lossy()) || points_elsewhere(path) {
        return None;
    }
    let found = std::fs::symlink_metadata(path).ok()?;
    (!found.is_dir() && !found.file_type().is_symlink()).then(|| flags_of(found.file_attributes()))
}

fn points_elsewhere(path: &Path) -> bool {
    path.extension().is_some_and(|ending| POINTERS.iter().any(|pointer| ending.eq_ignore_ascii_case(pointer)))
}

/// The flags for a file of `attributes`.
fn flags_of(attributes: u32) -> SIIGBF {
    if attributes & NOT_HERE == 0 { SIIGBF_THUMBNAILONLY } else { SIIGBF_THUMBNAILONLY | SIIGBF_INCACHEONLY }
}

/// The shell's thumbnail, on a thread that has entered COM.
fn made(path: PathBuf, room: (u32, u32), flags: SIIGBF) -> Option<ImagePixels> {
    let size = SIZE { cx: room.0 as i32, cy: room.1 as i32 };
    // SAFETY: COM calls on this thread's apartment with a NUL-terminated name
    // that outlives them; the bitmap handed over is freed by `bitmap_bytes`.
    let bitmap = unsafe {
        let factory: IShellItemImageFactory = SHCreateItemFromParsingName(&HSTRING::from(path.as_os_str()), None).ok()?;
        factory.GetImage(size, flags).ok()?
    };
    let (width, height, bytes) = bitmap_bytes(bitmap)?;
    fitted(ImagePixels::from_bgra(width, height, bytes)?, room)
}

/// `pixels` as they are, or shrunk in proportion when a handler made them
/// larger than the `room` asked for.
fn fitted(pixels: ImagePixels, room: (u32, u32)) -> Option<ImagePixels> {
    let (width, height) = (pixels.width(), pixels.height());
    if width <= room.0 && height <= room.1 {
        return Some(pixels);
    }
    // The length that leaves the room the most decides: `within` over `whole`.
    let wide = u64::from(width) * u64::from(room.1) >= u64::from(height) * u64::from(room.0);
    let (within, whole) = if wide { (room.0, width) } else { (room.1, height) };
    let shrunk = |length: u32| ((u64::from(length) * u64::from(within) + u64::from(whole) / 2) / u64::from(whole)).max(1) as u32;
    scale_image(&pixels, shrunk(width), shrunk(height)).ok()
}

/// What `work` gives on a thread of its own within `limit`, unless `most`
/// such threads are out already, as `out` counts them. A thread that takes
/// longer is left to end by itself.
fn within<T: Send + 'static>(limit: Duration, out: &'static AtomicUsize, most: usize, work: impl FnOnce() -> T + Send + 'static) -> Option<T> {
    if out.fetch_add(1, Ordering::SeqCst) >= most {
        out.fetch_sub(1, Ordering::SeqCst);
        return None;
    }
    // Counted off as the thread ends, however it ends.
    let counted = Arc::new(Counted(out));
    let held = Arc::clone(&counted);
    let (done, result) = channel();
    let spawned = thread::Builder::new().name("thumbnail-call".to_owned()).spawn(move || {
        let _counted = held;
        let _apartment = ComApartment::enter_single_threaded();
        let _ = done.send(work());
    });
    drop(counted);
    spawned.ok()?;
    // A thread that panicked drops its sender, which ends the wait at once.
    result.recv_timeout(limit).ok()
}

/// One call counted in `out` until dropped.
struct Counted(&'static AtomicUsize);

impl Drop for Counted {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::SeqCst);
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod thumbnail_tests;
