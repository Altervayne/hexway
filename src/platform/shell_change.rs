//! The shell's reports of a change to the app shortcuts. The host registers
//! for creations, deletions and renames in both Programs folders (the person's
//! and everyone's), recursively, and in the AppsFolder itself, so an install or
//! an uninstall reaches All apps without polling. Each report arrives as a
//! private message whose shared memory is unlocked in the window procedure's
//! own arm, whatever the handler does, then becomes a pending event.

// -- Windows Imports --
use windows::Win32::Foundation::{HANDLE, LPARAM, WPARAM};
use windows::Win32::UI::Shell::Common::ITEMIDLIST;
use windows::Win32::UI::Shell::{
    FOLDERID_AppsFolder, FOLDERID_CommonPrograms, FOLDERID_Programs, ILFree, SHCNE_CREATE,
    SHCNE_DELETE, SHCNE_MKDIR, SHCNE_RENAMEITEM, SHCNE_RMDIR, SHCNE_UPDATEDIR, SHCNRF_NewDelivery,
    SHCNRF_ShellLevel, SHChangeNotification_Lock, SHChangeNotification_Unlock,
    SHChangeNotifyDeregister, SHChangeNotifyEntry, SHChangeNotifyRegister, SHGetKnownFolderIDList,
};
use windows::core::GUID;

// -- Crate Imports --
use super::reserved_messages::SHELL_CHANGE_MESSAGE;
use super::window::WindowHandle;

// ################
// # Registration #
// ################

/// The host's registration for shell change reports, withdrawn on drop.
pub struct ShellChangeRegistration {
    id: u32,
}

impl ShellChangeRegistration {
    /// Register `host` for changes to the app shortcuts, or `None` when the
    /// shell refuses: All apps then refreshes only when Start opens.
    pub fn register(host: WindowHandle) -> Option<ShellChangeRegistration> {
        let folders: [(&GUID, bool); 3] = [
            (&FOLDERID_Programs, true),
            (&FOLDERID_CommonPrograms, true),
            (&FOLDERID_AppsFolder, false),
        ];
        let mut entries: Vec<SHChangeNotifyEntry> = Vec::new();
        for (folder, recursive) in folders {
            // SAFETY: a lookup of a known folder by its id; the list it returns
            // is ours to free, which happens below.
            if let Ok(pidl) = unsafe { SHGetKnownFolderIDList(folder, 0, None) } {
                entries.push(SHChangeNotifyEntry {
                    pidl,
                    fRecursive: recursive.into(),
                });
            }
        }
        if entries.is_empty() {
            return None;
        }
        let events = SHCNE_CREATE.0
            | SHCNE_DELETE.0
            | SHCNE_RENAMEITEM.0
            | SHCNE_UPDATEDIR.0
            | SHCNE_MKDIR.0
            | SHCNE_RMDIR.0;
        // SAFETY: the entries are valid for the call; the shell copies what it
        // keeps, and each list is freed after it.
        let id = unsafe {
            SHChangeNotifyRegister(
                host.hwnd(),
                SHCNRF_ShellLevel | SHCNRF_NewDelivery,
                events as i32,
                SHELL_CHANGE_MESSAGE,
                entries.len() as i32,
                entries.as_ptr(),
            )
        };
        for entry in &entries {
            let pidl: *mut ITEMIDLIST = entry.pidl;
            // SAFETY: each list came from `SHGetKnownFolderIDList` and is freed
            // once.
            unsafe { ILFree(Some(pidl)) };
        }
        (id != 0).then_some(ShellChangeRegistration { id })
    }
}

impl Drop for ShellChangeRegistration {
    fn drop(&mut self) {
        // SAFETY: withdraws the registration this value owns.
        unsafe {
            let _ = SHChangeNotifyDeregister(self.id);
        }
    }
}

/// Unlock a change report's shared memory. Nothing in it is read: a change is
/// a reason to enumerate again, whatever it names.
pub(super) fn release_shell_change(wparam: WPARAM, lparam: LPARAM) {
    let change = HANDLE(wparam.0 as *mut core::ffi::c_void);
    // SAFETY: the pair the shell posted for this report; the lock it returns
    // is unlocked at once.
    unsafe {
        let lock = SHChangeNotification_Lock(change, lparam.0 as u32, None, None);
        if !lock.is_invalid() {
            let _ = SHChangeNotification_Unlock(lock);
        }
    }
}
