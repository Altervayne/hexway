//! The folder a File Explorer window shows, exactly: the shell's list of its
//! open windows finds the one with the window's handle, and that window's
//! browser names the folder in view as its full parsing name (a path, or a
//! shell name such as `::{20D04FE0-...}` for This PC). Two folders of one
//! name are two different answers. Every call goes to Explorer and can wait
//! on it, so this runs on the `window-facts` worker only.

// -- Std Imports --
use std::mem::ManuallyDrop;

// -- Windows Imports --
use windows::Win32::System::Com::{
    CLSCTX_ALL, CoCreateInstance, CoTaskMemFree, IDispatch, IServiceProvider,
};
use windows::Win32::System::Variant::{VARIANT, VARIANT_0, VARIANT_0_0, VARIANT_0_0_0, VT_I4};
use windows::Win32::UI::Shell::{
    IFolderView, IPersistFolder2, IShellBrowser, IShellWindows, IWebBrowserApp,
    SHGetNameFromIDList, SID_STopLevelBrowser, SIGDN_DESKTOPABSOLUTEPARSING, ShellWindows,
};
use windows::core::Interface;

// -- Crate Imports --
use super::foreign_window::ForeignWindow;

/// The class of a File Explorer window.
pub(super) const EXPLORER_CLASS: &str = "CabinetWClass";

/// The folder `window` shows, when it is a File Explorer window the shell
/// lists. Worker only.
pub(super) fn explorer_folder(window: ForeignWindow) -> Option<String> {
    if !window.is_alive() {
        return None;
    }
    // SAFETY: COM calls on this thread's apartment; every interface is
    // released when it drops.
    unsafe {
        let windows: IShellWindows = CoCreateInstance(&ShellWindows, None, CLSCTX_ALL).ok()?;
        let count = windows.Count().ok()?;
        for index in 0..count {
            let Ok(item) = windows.Item(&index_variant(index)) else {
                continue;
            };
            let handle = item
                .cast::<IWebBrowserApp>()
                .and_then(|browser| browser.HWND());
            if handle.is_ok_and(|handle| handle.0 == window.bits()) {
                return folder_of(&item);
            }
        }
        None
    }
}

/// The parsing name of the folder in view in the shell window `item`.
///
/// # Safety
/// COM must be entered on this thread.
unsafe fn folder_of(item: &IDispatch) -> Option<String> {
    // SAFETY: each call is on interfaces this thread holds; the item list and
    // the name are freed once each, after they are read.
    unsafe {
        let provider: IServiceProvider = item.cast().ok()?;
        let browser: IShellBrowser = provider.QueryService(&SID_STopLevelBrowser).ok()?;
        let view: IFolderView = browser.QueryActiveShellView().ok()?.cast().ok()?;
        let folder: IPersistFolder2 = view.GetFolder().ok()?;
        let list = folder.GetCurFolder().ok()?;
        let name = SHGetNameFromIDList(list, SIGDN_DESKTOPABSOLUTEPARSING);
        CoTaskMemFree(Some(list as *const core::ffi::c_void));
        let name = name.ok()?;
        let text = name.to_string().ok();
        CoTaskMemFree(Some(name.0 as *const core::ffi::c_void));
        text.filter(|text| !text.is_empty())
    }
}

/// A variant holding `index`, as `IShellWindows::Item` takes it.
fn index_variant(index: i32) -> VARIANT {
    VARIANT {
        Anonymous: VARIANT_0 {
            Anonymous: ManuallyDrop::new(VARIANT_0_0 {
                vt: VT_I4,
                wReserved1: 0,
                wReserved2: 0,
                wReserved3: 0,
                Anonymous: VARIANT_0_0_0 { lVal: index },
            }),
        },
    }
}
