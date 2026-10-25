//! What app a window belongs to, read on the `window-facts` worker because
//! each read can wait on another process: the window's AppUserModelID through
//! its property store (a COM call) with the command that relaunches it, for a
//! Store app's frame the process of the app it hosts, since the frame's own
//! process identifies nothing, and for a File Explorer window the folder it
//! shows. A relaunch command counts only beside an AppUserModelID, as the
//! shell reads it.

// -- Windows Imports --
use windows::Win32::Foundation::PROPERTYKEY;
use windows::Win32::System::Com::StructuredStorage::{PROPVARIANT, PropVariantClear};
use windows::Win32::System::Variant::VT_LPWSTR;
use windows::Win32::UI::Shell::PropertiesSystem::{IPropertyStore, SHGetPropertyStoreForWindow};
use windows::Win32::UI::WindowsAndMessaging::FindWindowExW;
use windows::core::{GUID, PCWSTR, w};

// -- Crate Imports --
use super::foreign_window::{ForeignWindow, process_facts, process_of};
use super::shell_windows::{EXPLORER_CLASS, explorer_folder};

/// `System.AppUserModel.ID`, defined locally as the app list defines it.
const APP_USER_MODEL_ID: PROPERTYKEY = PROPERTYKEY {
    fmtid: GUID::from_u128(0x9f4c2855_9f79_4b39_a8d0_e1d42de1d5f3),
    pid: 5,
};

/// `System.AppUserModel.RelaunchCommand`: the command line a pin of the
/// window runs, for a window whose process is a helper of its app.
const RELAUNCH_COMMAND: PROPERTYKEY = PROPERTYKEY {
    fmtid: GUID::from_u128(0x9f4c2855_9f79_4b39_a8d0_e1d42de1d5f3),
    pid: 2,
};

/// The class of a Store app's frame window.
const FRAME_CLASS: &str = "ApplicationFrameWindow";

/// What the facts worker learns about a window.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WindowIdentity {
    /// The AppUserModelID the window carries, when it carries one.
    pub app_user_model_id: Option<String>,
    /// For a Store app's frame with no AppUserModelID of its own: the image
    /// path of the app it hosts.
    pub hosted_image_path: Option<String>,
    /// For a File Explorer window: the folder in view, by its parsing name.
    pub explorer_folder: Option<String>,
    /// The command line the window says relaunches its app, as written, when
    /// it carries an AppUserModelID too.
    pub relaunch_command: Option<String>,
}

/// Read what app `window` belongs to. Worker only: the property store is a COM
/// call that can wait on the window's process.
pub fn window_identity(window: ForeignWindow, class_name: &str) -> WindowIdentity {
    if !window.is_alive() {
        return WindowIdentity::default();
    }
    let (app_user_model_id, relaunch_command) = read_app_properties(window);
    let hosted_image_path = (app_user_model_id.is_none() && class_name == FRAME_CLASS)
        .then(|| hosted_process(window))
        .flatten()
        .map(|process_id| process_facts(process_id).image_path)
        .filter(|path| !path.is_empty());
    let explorer_folder = (class_name == EXPLORER_CLASS)
        .then(|| explorer_folder(window))
        .flatten();
    WindowIdentity {
        app_user_model_id,
        hosted_image_path,
        explorer_folder,
        relaunch_command,
    }
}

/// The window's AppUserModelID, and its relaunch command when it has the ID.
fn read_app_properties(window: ForeignWindow) -> (Option<String>, Option<String>) {
    // SAFETY: a COM call on this thread's apartment; the store is released on
    // drop.
    let Ok(store) = (unsafe { SHGetPropertyStoreForWindow::<IPropertyStore>(window.handle()) })
    else {
        return (None, None);
    };
    let app_user_model_id = read_text(&store, &APP_USER_MODEL_ID);
    let relaunch_command = app_user_model_id
        .as_ref()
        .and_then(|_| read_text(&store, &RELAUNCH_COMMAND));
    (app_user_model_id, relaunch_command)
}

/// A text property of `store`, when it holds a non-empty one.
fn read_text(store: &IPropertyStore, key: &PROPERTYKEY) -> Option<String> {
    // SAFETY: the value is read while the variant holds it and the variant is
    // cleared after.
    unsafe {
        let mut value: PROPVARIANT = store.GetValue(key).ok()?;
        let fields = &value.Anonymous.Anonymous;
        let text = (fields.vt == VT_LPWSTR && !fields.Anonymous.pwszVal.is_null())
            .then(|| fields.Anonymous.pwszVal.to_string().ok())
            .flatten();
        let _ = PropVariantClear(&mut value);
        text.filter(|text| !text.trim().is_empty())
    }
}

/// The process of the app a Store frame hosts: its core window's.
fn hosted_process(frame: ForeignWindow) -> Option<u32> {
    // SAFETY: finds a child of the frame by class; reads only.
    let core = unsafe {
        FindWindowExW(
            Some(frame.handle()),
            None,
            w!("Windows.UI.Core.CoreWindow"),
            PCWSTR::null(),
        )
    }
    .ok()?;
    process_of(core).filter(|process_id| *process_id != frame.process_id())
}
