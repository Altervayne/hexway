//! An app's own jump list file, found under
//! `%APPDATA%\Microsoft\Windows\Recent\CustomDestinations` by the hash of
//! its ID: stamped by its time and size, framed by the pure reader, and each
//! link loaded from its exact bytes by the shell's link object over a
//! memory stream. A link's title is its `System.Title`, an `@` resource
//! resolved, else its target's name; its icon is its own icon location, else
//! its target's; a separator is left out. The trace
//! says, per app, the ID, the hash, whether the file is there and its size,
//! what was read and any refusal, never a title or a path.

// -- Std Imports --
use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

// -- Windows Imports --
use windows::Win32::Foundation::PROPERTYKEY;
use windows::Win32::System::Com::StructuredStorage::{PROPVARIANT, PropVariantClear};
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance, CoTaskMemFree, IPersistStream};
use windows::Win32::System::Variant::VT_BOOL;
use windows::Win32::UI::Shell::PropertiesSystem::IPropertyStore;
use windows::Win32::UI::Shell::{
    ILGetSize, IShellLinkW, SHCreateMemStream, SHGetNameFromIDList, SIGDN_NORMALDISPLAY, ShellLink,
};
use windows::core::{GUID, Interface};

// -- Crate Imports --
use super::shown_text;
use crate::jump::{Category, CustomCategory, FileRead, JumpIcon, JumpItem, JumpTarget, MOST_BYTES, app_id_hash, parse};
use crate::platform::foreign::read_text;
use crate::platform::{KnownPlace, known_place, trace_jump_list};

/// The folder of the apps' own files, under the roaming app data.
const FOLDER: &str = r"Microsoft\Windows\Recent\CustomDestinations";
const EXTENSION: &str = "customDestinations-ms";
/// The room for a link's icon location, in UTF-16 units.
const ICON_PATH_ROOM: usize = 260;

/// `System.Title`.
const TITLE: PROPERTYKEY = PROPERTYKEY { fmtid: GUID::from_u128(0xf29f85e0_4ff9_1068_ab91_08002b27b3d9), pid: 2 };
/// `System.AppUserModel.IsDestListSeparator`.
const SEPARATOR: PROPERTYKEY = PROPERTYKEY { fmtid: GUID::from_u128(0x9f4c2855_9f79_4b39_a8d0_e1d42de1d5f3), pid: 6 };

/// What a file was when read: its last write, in nanoseconds since 1970,
/// and its size.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CustomStamp {
    modified: u128,
    size: u64,
}

/// An app's own file as read: how the read went, and its categories.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CustomRead {
    pub read: FileRead<CustomStamp>,
    pub categories: Vec<CustomCategory>,
}

/// Where the app `id`'s own file is.
fn custom_file(id: &str) -> Option<PathBuf> {
    let folder = known_place(KnownPlace::RoamingAppData)?.join(FOLDER);
    Some(folder.join(format!("{}.{EXTENSION}", app_id_hash(id))))
}

/// The stamp of the app `id`'s own file, while it has one.
pub fn custom_stamp(id: &str) -> Option<CustomStamp> {
    let metadata = std::fs::metadata(custom_file(id)?).ok()?;
    let modified = metadata.modified().ok()?.duration_since(UNIX_EPOCH).ok()?.as_nanos();
    metadata.is_file().then_some(CustomStamp { modified, size: metadata.len() })
}

/// Read the app `id`'s own file.
pub fn read_custom(id: &str) -> CustomRead {
    let hash = app_id_hash(id);
    let Some(found) = custom_stamp(id) else {
        trace_jump_list(|| format!("{id}: hash {hash}, no file of its own"));
        return CustomRead { read: FileRead::Absent, categories: Vec::new() };
    };
    let Some(bytes) = custom_file(id).and_then(|path| read_capped(&path)) else {
        trace_jump_list(|| format!("{id}: hash {hash}, {} bytes, not read", found.size));
        return CustomRead { read: FileRead::Unread, categories: Vec::new() };
    };
    let mut read = CustomRead { read: FileRead::Whole(found), categories: Vec::new() };
    let categories = match parse(&bytes) {
        Ok(categories) => categories,
        Err(refusal) => {
            trace_jump_list(|| format!("{id}: hash {hash}, {} bytes, refused: {refusal:?}", bytes.len()));
            return read;
        }
    };
    read.categories = categories.into_iter().filter_map(|category| loaded(&bytes, category)).collect();
    let items: usize = read
        .categories
        .iter()
        .map(|category| match category {
            CustomCategory::Named { items, .. } | CustomCategory::Tasks(items) => items.len(),
            CustomCategory::Known(_) => 0,
        })
        .sum();
    let count = read.categories.len();
    trace_jump_list(|| format!("{id}: hash {hash}, {} bytes, {count} categories, {items} items", bytes.len()));
    read
}

/// The bytes of the file at `path`, at most one more than the reader takes,
/// so a file over the cap reads as one and is refused; `None` when it cannot
/// be read.
fn read_capped(path: &Path) -> Option<Vec<u8>> {
    let mut bytes = Vec::new();
    File::open(path).ok()?.take(MOST_BYTES + 1).read_to_end(&mut bytes).ok()?;
    Some(bytes)
}

/// A framed category with its links loaded; a named one whose name shows
/// as nothing is left out.
fn loaded(bytes: &[u8], category: Category) -> Option<CustomCategory> {
    let items = |links: Vec<std::ops::Range<usize>>| -> Vec<JumpItem> {
        links.into_iter().filter_map(|range| bytes.get(range)).filter_map(link_item).collect()
    };
    Some(match category {
        Category::Named { name, links } => CustomCategory::Named { name: shown_text(&name)?, items: items(links) },
        Category::Known(list) => CustomCategory::Known(list),
        Category::Tasks { links } => CustomCategory::Tasks(items(links)),
    })
}

/// The shell's link object loaded from a link's exact bytes.
///
/// # Safety
/// COM must be entered on this thread.
pub(super) unsafe fn load_link(bytes: &[u8]) -> Option<IShellLinkW> {
    // SAFETY: the stream copies the bytes; the link reads from the stream.
    unsafe {
        let stream = SHCreateMemStream(Some(bytes))?;
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).ok()?;
        link.cast::<IPersistStream>().ok()?.Load(&stream).ok()?;
        Some(link)
    }
}

/// One link as an item; `None` for a separator or a link with nothing to
/// show.
fn link_item(bytes: &[u8]) -> Option<JumpItem> {
    // SAFETY: COM calls on this worker's apartment; the target's name is
    // freed once after it is read, and its ID list after that.
    unsafe {
        let link = load_link(bytes)?;
        let store: IPropertyStore = link.cast().ok()?;
        if is_set(&store, &SEPARATOR) {
            return None;
        }
        let title = match read_text(&store, &TITLE) {
            Some(title) => title,
            None => {
                // A link with no target answers with no list at all.
                let list = link.GetIDList().ok().filter(|list| !list.is_null())?;
                let name = SHGetNameFromIDList(list, SIGDN_NORMALDISPLAY);
                CoTaskMemFree(Some(list as *const core::ffi::c_void));
                let name = name.ok()?;
                let text = name.to_string().ok();
                CoTaskMemFree(Some(name.0 as *const core::ffi::c_void));
                text?
            }
        };
        Some(JumpItem { title: shown_text(&title)?, icon: link_icon(&link), target: JumpTarget::Link(bytes.to_vec()) })
    }
}

/// Where a link's icon comes from: its own icon location, else its target.
///
/// # Safety
/// COM must be entered on this thread.
unsafe fn link_icon(link: &IShellLinkW) -> Option<JumpIcon> {
    let mut path = [0u16; ICON_PATH_ROOM];
    let mut index = 0i32;
    // SAFETY: a buffer whose length the call is given and an index it
    // writes; the target's list is copied, then freed once.
    unsafe {
        if link.GetIconLocation(&mut path, &mut index).is_ok() {
            let length = path.iter().position(|unit| *unit == 0).unwrap_or(path.len());
            let path = String::from_utf16_lossy(&path[..length]);
            if !path.trim().is_empty() {
                return Some(JumpIcon::Location { path, index });
            }
        }
        let list = link.GetIDList().ok().filter(|list| !list.is_null())?;
        let bytes = std::slice::from_raw_parts(list as *const u8, ILGetSize(Some(list)) as usize).to_vec();
        CoTaskMemFree(Some(list as *const core::ffi::c_void));
        Some(JumpIcon::Item(bytes))
    }
}

/// Whether `store` holds `key` as a true boolean.
fn is_set(store: &IPropertyStore, key: &PROPERTYKEY) -> bool {
    // SAFETY: the value is read while the variant holds it and the variant is
    // cleared after.
    unsafe {
        let Ok(mut value): Result<PROPVARIANT, _> = store.GetValue(key) else {
            return false;
        };
        let fields = &value.Anonymous.Anonymous;
        let set = fields.vt == VT_BOOL && fields.Anonymous.boolVal.as_bool();
        let _ = PropVariantClear(&mut value);
        set
    }
}
