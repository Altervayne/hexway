//! What an icon Start shows is of (an installed app, or a file, folder or
//! program a tile opens, another app's window, a picture), and the key it is
//! kept under on the device, derived from what it is of and its exact pixel
//! size.

// -- Crate Imports --
use super::tile_face::PictureFit;
use crate::jump::JumpIcon;

/// What an icon is of.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum IconOf {
    /// An installed app, by its AppsFolder parsing name.
    App(String),
    /// A file, folder or program.
    Path(String),
    /// A file or folder, its icon no larger than it was made: one smaller than
    /// asked comes at its own size.
    File(String),
    /// Another app's window's own icon, by the window's handle bits and the
    /// process it belongs to; `revision` moves each time the window redraws,
    /// so a changed icon is read again. `earlier` is, for each pixel size, the
    /// revision whose image the device still holds, drawn until the new one
    /// lands; it is no part of the key.
    Window { bits: isize, process_id: u32, revision: u32, earlier: Box<[HeldRevision]> },
    /// A tile's own picture, decoded for a box of `width` by `height` pixels.
    Picture {
        name: String,
        width: u32,
        height: u32,
        fit: PictureFit,
    },
    /// The picture the person chose for an app, decoded square for whatever
    /// box it is drawn in.
    AppPicture { name: String, fit: PictureFit },
    /// The Windows account picture, covering a box of `width` by `height`
    /// pixels; `generation` changes with the picture.
    AccountPicture { width: u32, height: u32, generation: u32 },
    /// A jump list item's own icon.
    Jump(JumpIcon),
    /// The thumbnail of a file, fitting a box `height` pixels high.
    Thumbnail { file: FileVersion, height: u32 },
}

/// A file as it was when last written at `written`, with `bytes` in it.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct FileVersion {
    pub path: String,
    pub written: u64,
    pub bytes: u64,
}

/// A revision of a window's own icon whose image the device holds at `pixels`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct HeldRevision {
    pub pixels: u32,
    pub revision: u32,
}

/// An icon the view wants, at its exact pixel size, under its key.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IconRequest {
    pub key: u64,
    pub of: IconOf,
    pub pixels: u32,
}

/// The key an icon of `of` at `pixels` is kept under: FNV-1a over what it is
/// of and its size, the same in every run. The kind of icon goes first and
/// every part after its length, so the parts of two keys never run into
/// each other; text counts in lower case.
pub fn icon_key(of: &IconOf, pixels: u32) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    let mut part = |bytes: &[u8]| {
        for byte in (bytes.len() as u32).to_le_bytes().iter().chain(bytes) {
            hash ^= u64::from(*byte);
            hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
        }
    };
    let text = |text: &str| text.to_lowercase().into_bytes();
    let cover = |fit: &PictureFit| [u8::from(matches!(fit, PictureFit::Cover { .. }))];
    let crop_of = |fit: &PictureFit| match fit {
        PictureFit::Contain => [0; 6],
        PictureFit::Cover { focus, zoom } => {
            let [across_low, across_high] = focus.0.to_le_bytes();
            let [down_low, down_high] = focus.1.to_le_bytes();
            let [zoom_low, zoom_high] = zoom.to_le_bytes();
            [across_low, across_high, down_low, down_high, zoom_low, zoom_high]
        }
    };
    match of {
        IconOf::App(name) => {
            part(b"a");
            part(&text(name));
        }
        IconOf::Path(path) => {
            part(b"p");
            part(&text(path));
        }
        IconOf::File(path) => {
            part(b"f");
            part(&text(path));
        }
        IconOf::Window { bits, process_id, revision, earlier: _ } => {
            part(b"w");
            part(&bits.to_le_bytes());
            part(&process_id.to_le_bytes());
            part(&revision.to_le_bytes());
        }
        // The width is the request's pixel count, last, as a thumbnail's is.
        IconOf::Picture {
            name,
            width: _,
            height,
            fit,
        } => {
            part(b"i");
            part(&height.to_le_bytes());
            part(&crop_of(fit));
            part(&cover(fit));
            part(&text(name));
        }
        IconOf::AppPicture { name, fit } => {
            part(b"q");
            part(&crop_of(fit));
            part(&cover(fit));
            part(&text(name));
        }
        IconOf::AccountPicture { width: _, height, generation } => {
            part(b"u");
            part(&height.to_le_bytes());
            part(&generation.to_le_bytes());
        }
        IconOf::Jump(JumpIcon::Location { path, index }) => {
            part(b"l");
            part(&index.to_le_bytes());
            part(&text(path));
        }
        IconOf::Jump(JumpIcon::Item(bytes)) => {
            part(b"d");
            part(bytes);
        }
        IconOf::Thumbnail { file: FileVersion { path, written, bytes }, height } => {
            part(b"t");
            part(&height.to_le_bytes());
            part(&written.to_le_bytes());
            part(&bytes.to_le_bytes());
            part(&text(path));
        }
    }
    part(&pixels.to_le_bytes());
    hash
}
