//! What app a window belongs to, read on the `window-facts` worker because
//! each read can wait on another process: the window's AppUserModelID through
//! its property store (a COM call) with the command that relaunches it, else,
//! as Windows' own taskbar does, the AppUserModelID of the packaged app its
//! process runs (the new Photos sets none on its window); for a Store app's
//! frame the process of the app it hosts, since the frame's own process
//! identifies nothing; and for a File Explorer window the folder it shows. A
//! relaunch command counts only beside an AppUserModelID the window sets
//! itself, as the shell reads it, never beside one its package gives.

// -- Windows Imports --
use windows::Win32::Foundation::{CloseHandle, ERROR_INSUFFICIENT_BUFFER, HWND, PROPERTYKEY};
use windows::Win32::Storage::Packaging::Appx::GetApplicationUserModelId;
use windows::Win32::System::Com::StructuredStorage::{PROPVARIANT, PropVariantClear};
use windows::Win32::System::Threading::{OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION};
use windows::Win32::System::Variant::VT_LPWSTR;
use windows::Win32::UI::Shell::PropertiesSystem::{IPropertyStore, SHGetPropertyStoreForWindow};
use windows::Win32::UI::WindowsAndMessaging::FindWindowExW;
use windows::core::{GUID, PCWSTR, PWSTR, w};

// -- Crate Imports --
use super::foreign_window::{ForeignWindow, class_of, process_facts, process_of};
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

/// The longest AppUserModelID read from a process, in UTF-16 units with its
/// terminator; Windows' own limit is far below it.
const LONGEST_APP_ID: u32 = 1024;

/// What the facts worker learns about a window.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WindowIdentity {
    /// The AppUserModelID the window carries, else the one of the packaged
    /// app its process (or a frame's hosted process) runs.
    pub app_user_model_id: Option<String>,
    /// That ID is the one of the packaged app its process runs: the window
    /// carries none of its own.
    pub app_id_from_process: bool,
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
    let (set_by_window, relaunch_command) = read_app_properties(window);
    let frame = class_name == FRAME_CLASS;
    let hosted = (set_by_window.is_none() && frame).then(|| hosted_process(window)).flatten();
    let hosted_image_path = hosted
        .map(|process_id| process_facts(process_id).image_path)
        .filter(|path| !path.is_empty());
    // A frame's own process identifies nothing: ask the app it hosts.
    let asked = if frame { hosted } else { Some(window.process_id()) };
    let app_id_from_process = set_by_window.is_none();
    let app_user_model_id = set_by_window.or_else(|| asked.and_then(process_app_user_model_id));
    let explorer_folder = (class_name == EXPLORER_CLASS)
        .then(|| explorer_folder(window))
        .flatten();
    WindowIdentity {
        app_id_from_process: app_id_from_process && app_user_model_id.is_some(),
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
pub(in crate::platform) fn read_text(store: &IPropertyStore, key: &PROPERTYKEY) -> Option<String> {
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

/// The AppUserModelID of the packaged app `process_id` runs; `None` for a
/// process that runs none (`APPMODEL_ERROR_NO_APPLICATION`) or cannot be
/// opened.
fn process_app_user_model_id(process_id: u32) -> Option<String> {
    // SAFETY: opens a query-only handle, closed below on every path.
    let process = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, process_id) }.ok()?;
    let read = read_app_id(|length, buffer| {
        let buffer = buffer.map(|buffer| PWSTR(buffer.as_mut_ptr()));
        // SAFETY: the length and the buffer of that length, when given,
        // outlive the call, which writes within them.
        unsafe { GetApplicationUserModelId(process, length, buffer) }.0
    });
    // SAFETY: the handle opened above, closed once.
    unsafe {
        let _ = CloseHandle(process);
    }
    read
}

/// The two-step read of an AppUserModelID through `call`, which takes the
/// length and a buffer of that length or none, and answers an error code:
/// first the length it needs, then the text.
fn read_app_id(mut call: impl FnMut(&mut u32, Option<&mut [u16]>) -> u32) -> Option<String> {
    let mut length = 0u32;
    if call(&mut length, None) != ERROR_INSUFFICIENT_BUFFER.0 || length == 0 || length > LONGEST_APP_ID {
        return None;
    }
    let mut buffer = vec![0u16; length as usize];
    if call(&mut length, Some(&mut buffer)) != 0 {
        return None;
    }
    let end = buffer.iter().position(|unit| *unit == 0).unwrap_or(buffer.len());
    let text = String::from_utf16_lossy(&buffer[..end]);
    (!text.trim().is_empty()).then_some(text)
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

/// The process of the app `window` shows: for a Store app's frame the one it
/// hosts, else its own. Local reads; nothing is sent to the window.
pub(in crate::platform) fn app_process(window: HWND) -> Option<u32> {
    let frame = ForeignWindow::from_handle(window)?;
    Some(app_process_of(&class_of(window), frame.process_id(), || hosted_process(frame)))
}

fn app_process_of(class_name: &str, own: u32, hosted: impl FnOnce() -> Option<u32>) -> u32 {
    if class_name == FRAME_CLASS { hosted().unwrap_or(own) } else { own }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{app_process_of, process_app_user_model_id, read_app_id};
    use windows::Win32::Foundation::{APPMODEL_ERROR_NO_APPLICATION, ERROR_INSUFFICIENT_BUFFER};

    const PHOTOS: &str = "Microsoft.Windows.Photos_8wekyb3d8bbwe!App";

    /// A process that runs `id`, answering as `GetApplicationUserModelId` does.
    fn packaged(id: &str) -> impl FnMut(&mut u32, Option<&mut [u16]>) -> u32 + '_ {
        move |length, buffer| {
            let wide: Vec<u16> = id.encode_utf16().chain([0]).collect();
            match buffer {
                Some(buffer) if buffer.len() >= wide.len() => {
                    buffer[..wide.len()].copy_from_slice(&wide);
                    *length = wide.len() as u32;
                    0
                }
                _ => {
                    *length = wide.len() as u32;
                    ERROR_INSUFFICIENT_BUFFER.0
                }
            }
        }
    }

    #[test]
    fn a_packaged_process_gives_its_app_id_and_an_unpackaged_one_none() {
        assert_eq!(read_app_id(packaged(PHOTOS)).as_deref(), Some(PHOTOS));
        assert_eq!(read_app_id(|_, _| APPMODEL_ERROR_NO_APPLICATION.0), None, "a Win32 program");
        assert_eq!(read_app_id(packaged("")), None, "an empty answer");
        let long = "x".repeat(5000);
        assert_eq!(read_app_id(packaged(&long)), None, "past any app id's length");
    }

    #[test]
    #[ignore = "asks a real process: this test run's own, which runs no package"]
    fn this_unpackaged_process_runs_no_app() {
        assert_eq!(process_app_user_model_id(std::process::id()), None);
    }

    #[test]
    fn a_store_frame_stands_for_the_app_it_hosts_and_any_other_window_for_itself() {
        assert_eq!(app_process_of("ApplicationFrameWindow", 4, || Some(8)), 8);
        assert_eq!(app_process_of("ApplicationFrameWindow", 4, || None), 4, "hosting nothing yet");
        assert_eq!(app_process_of("Notepad", 4, || Some(8)), 4);
    }
}
