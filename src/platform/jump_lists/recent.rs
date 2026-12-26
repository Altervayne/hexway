//! An app's recent and frequent items through `IApplicationDocumentLists`,
//! each kept as its absolute ID list, shown by its display name, and drawn
//! with the shell item's own icon. Nothing
//! is read while Windows' "Show recently opened items" is off
//! (`Start_TrackDocs`) or a policy turns recent documents off
//! (`NoRecentDocsHistory`); both are only read. An item is taken off the
//! lists through `IApplicationDestinations::RemoveDestination`.

// -- Windows Imports --
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance, CoTaskMemFree};
use windows::Win32::UI::Shell::Common::{IObjectArray, ITEMIDLIST};
use windows::Win32::UI::Shell::{
    ADLT_FREQUENT, ADLT_RECENT, ApplicationDestinations, ApplicationDocumentLists, IApplicationDestinations,
    IApplicationDocumentLists, IShellItem, IShellLinkW, ILGetSize,
    SHCreateItemFromIDList, SHGetIDListFromObject, SHGetNameFromIDList, SIGDN_NORMALDISPLAY,
};
use windows::core::{HSTRING, IUnknown, Interface};

// -- Crate Imports --
use super::shown_text;
use crate::jump::{JumpIcon, JumpItem, JumpTarget};
use crate::platform::registry_read::{Hive, dword};

/// Explorer's own settings, and its policies.
const ADVANCED: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced";
const EXPLORER_POLICIES: &str = r"Software\Microsoft\Windows\CurrentVersion\Policies\Explorer";

/// Which of Windows' lists to read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RecentKind {
    Recent,
    Frequent,
}

/// Whether Windows keeps recent items: its setting on (on when unset) and
/// no policy against them.
fn recents_kept() -> bool {
    let turned_off = [Hive::Machine, Hive::User]
        .into_iter()
        .any(|hive| dword(hive, EXPLORER_POLICIES, "NoRecentDocsHistory").is_some_and(|value| value != 0));
    dword(Hive::User, ADVANCED, "Start_TrackDocs") != Some(0) && !turned_off
}

/// At most `count` of the app `id`'s items of `kind`, most recent or most
/// frequent first; none while Windows keeps no recent items.
pub fn read_recent(id: &str, kind: RecentKind, count: u32) -> Vec<JumpItem> {
    if !recents_kept() {
        return Vec::new();
    }
    let list_type = match kind {
        RecentKind::Recent => ADLT_RECENT,
        RecentKind::Frequent => ADLT_FREQUENT,
    };
    // SAFETY: COM calls on this thread's apartment; every interface is
    // released when it drops.
    unsafe {
        let Ok(lists) = CoCreateInstance::<_, IApplicationDocumentLists>(&ApplicationDocumentLists, None, CLSCTX_INPROC_SERVER)
        else {
            return Vec::new();
        };
        if lists.SetAppID(&HSTRING::from(id)).is_err() {
            return Vec::new();
        }
        let Ok(array) = lists.GetList::<IObjectArray>(list_type, count) else {
            return Vec::new();
        };
        let total = array.GetCount().unwrap_or(0).min(count);
        (0..total).filter_map(|index| array.GetAt::<IUnknown>(index).ok()).filter_map(|object| item_of(&object)).collect()
    }
}

/// Take the item kept as `target` off the app `id`'s recent and frequent
/// lists. Returns whether Windows took it.
pub fn remove_recent(id: &str, target: &JumpTarget) -> bool {
    let JumpTarget::Item(bytes) = target else {
        return false;
    };
    // SAFETY: COM calls on this thread's apartment; every interface is
    // released when it drops.
    unsafe {
        let Some(item) = shell_item(bytes) else {
            return false;
        };
        let Ok(destinations) =
            CoCreateInstance::<_, IApplicationDestinations>(&ApplicationDestinations, None, CLSCTX_INPROC_SERVER)
        else {
            return false;
        };
        destinations.SetAppID(&HSTRING::from(id)).is_ok() && destinations.RemoveDestination(&item).is_ok()
    }
}

/// An item of a list: a shell item, or a link standing for its target.
///
/// # Safety
/// COM must be entered on this thread.
unsafe fn item_of(object: &IUnknown) -> Option<JumpItem> {
    // SAFETY: the ID list the shell allocates is copied, then freed once.
    unsafe {
        let list = match SHGetIDListFromObject(object) {
            Ok(list) => list,
            Err(_) => object.cast::<IShellLinkW>().ok()?.GetIDList().ok()?,
        };
        // A link with no target answers with no list at all.
        if list.is_null() {
            return None;
        }
        let bytes = id_list_bytes(list);
        let name = SHGetNameFromIDList(list, SIGDN_NORMALDISPLAY);
        CoTaskMemFree(Some(list as *const core::ffi::c_void));
        let name = name.ok()?;
        let text = name.to_string().ok();
        CoTaskMemFree(Some(name.0 as *const core::ffi::c_void));
        let title = shown_text(&text?)?;
        id_list_len(&bytes)?;
        Some(JumpItem { title, icon: Some(JumpIcon::Item(bytes.clone())), target: JumpTarget::Item(bytes) })
    }
}

/// The absolute ID list at `list` as the bytes it is kept in.
///
/// # Safety
/// `list` is a whole list the shell made, live for the call.
pub(in crate::platform) unsafe fn id_list_bytes(list: *const ITEMIDLIST) -> Vec<u8> {
    // SAFETY: the caller's contract; the shell measures the list it made.
    unsafe { std::slice::from_raw_parts(list as *const u8, ILGetSize(Some(list)) as usize).to_vec() }
}

/// The shell item an absolute ID list kept as `bytes` stands for, when the
/// bytes are one whole list.
///
/// # Safety
/// COM must be entered on this thread.
pub(in crate::platform) unsafe fn shell_item(bytes: &[u8]) -> Option<IShellItem> {
    id_list_len(bytes)?;
    // SAFETY: a whole list, as checked, read in place for the call's length.
    unsafe { SHCreateItemFromIDList(bytes.as_ptr() as *const ITEMIDLIST) }.ok()
}

/// The length of the ID list `bytes` holds, its two-byte terminator
/// included, when it is one whole list and nothing more.
fn id_list_len(bytes: &[u8]) -> Option<usize> {
    let mut at = 0usize;
    loop {
        let size = usize::from(u16::from_le_bytes([*bytes.get(at)?, *bytes.get(at + 1)?]));
        if size == 0 {
            return (at + 2 == bytes.len()).then_some(bytes.len());
        }
        if size < 2 {
            return None;
        }
        at = at.checked_add(size)?;
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::id_list_len;

    #[test]
    fn only_one_whole_id_list_is_rebuilt() {
        assert_eq!(id_list_len(&[0, 0]), Some(2), "the desktop");
        assert_eq!(id_list_len(&[4, 0, 9, 9, 3, 0, 1, 0, 0]), Some(9));
        assert_eq!(id_list_len(&[4, 0, 9, 9, 3, 0, 1]), None, "no terminator");
        assert_eq!(id_list_len(&[4, 0, 9, 9, 0, 0, 7]), None, "bytes after it");
        assert_eq!(id_list_len(&[1, 0, 0, 0]), None, "an item too small for its size");
        assert_eq!(id_list_len(&[255, 255, 0, 0]), None, "an item past the end");
    }
}
