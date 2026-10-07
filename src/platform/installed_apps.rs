//! The installed apps, as the AppsFolder lists them: each one's name, its
//! parsing name (an app user model id, or a path relative to a known folder
//! for a plain shortcut), its app user model id when it declares one, and the
//! program a shortcut points at. Enumerated on a worker in its own apartment,
//! in batches, stopping between batches when asked; every string the shell
//! hands over is freed here.

// -- Std Imports --
use std::sync::atomic::{AtomicBool, Ordering};

// -- Windows Imports --
use windows::Win32::Foundation::PROPERTYKEY;
use windows::Win32::System::Com::CoTaskMemFree;
use windows::Win32::UI::Shell::{
    BHID_EnumItems, FOLDERID_AppsFolder, IEnumShellItems, IShellItem, IShellItem2, KF_FLAG_DEFAULT,
    SHGetKnownFolderItem, SIGDN, SIGDN_NORMALDISPLAY, SIGDN_PARENTRELATIVEPARSING,
};
use windows::core::{GUID, Interface, PWSTR};

/// How many items one call to the enumerator returns.
const BATCH: usize = 64;

/// `System.AppUserModel.ID` and `System.Link.TargetParsingPath`, defined
/// locally: their bindings live behind a feature this crate does not pull in
/// for two constants.
const APP_USER_MODEL_ID: PROPERTYKEY = PROPERTYKEY {
    fmtid: GUID::from_u128(0x9f4c2855_9f79_4b39_a8d0_e1d42de1d5f3),
    pid: 5,
};
const LINK_TARGET_PARSING_PATH: PROPERTYKEY = PROPERTYKEY {
    fmtid: GUID::from_u128(0xb9b4b3fc_2b51_4a42_b5d8_324146afcf25),
    pid: 2,
};

/// One installed app.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InstalledApp {
    pub display_name: String,
    pub parsing_name: String,
    pub app_user_model_id: Option<String>,
    pub link_target: Option<String>,
}

/// Why an enumeration did not finish. Only a finished one may say an app is
/// gone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EnumerationEnd {
    /// The shell refused, with its code.
    Failed(u32),
    /// A stop was asked for between batches.
    Stopped,
}

/// Every app the AppsFolder lists, in its order.
pub fn enumerate_installed_apps(stop: &AtomicBool) -> Result<Vec<InstalledApp>, EnumerationEnd> {
    let failed = |error: windows::core::Error| EnumerationEnd::Failed(error.code().0 as u32);
    // SAFETY: COM calls on this thread's apartment; every object they return
    // is released when its value drops, inside this function.
    let enumerator: IEnumShellItems = unsafe {
        let folder: IShellItem =
            SHGetKnownFolderItem(&FOLDERID_AppsFolder, KF_FLAG_DEFAULT, None).map_err(failed)?;
        folder
            .BindToHandler(None, &BHID_EnumItems)
            .map_err(failed)?
    };
    let mut apps = Vec::new();
    loop {
        if stop.load(Ordering::SeqCst) {
            return Err(EnumerationEnd::Stopped);
        }
        let mut batch: Vec<Option<IShellItem>> = vec![None; BATCH];
        let mut fetched = 0u32;
        // SAFETY: the slice has room for `BATCH` items; the shell fills
        // `fetched` of them.
        unsafe { enumerator.Next(&mut batch, Some(&mut fetched)) }.map_err(failed)?;
        if fetched == 0 {
            break;
        }
        apps.extend(
            batch
                .into_iter()
                .take(fetched as usize)
                .flatten()
                .filter_map(app_of),
        );
    }
    Ok(apps)
}

/// One item as an app, or `None` when it has no name to show or launch by.
fn app_of(item: IShellItem) -> Option<InstalledApp> {
    let display_name = display_name(&item, SIGDN_NORMALDISPLAY)?;
    let parsing_name = display_name_of_kind(&item, SIGDN_PARENTRELATIVEPARSING)?;
    let properties: Option<IShellItem2> = item.cast().ok();
    let property = |key: &PROPERTYKEY| {
        let properties = properties.as_ref()?;
        // SAFETY: a property read on a live item; the string is freed below.
        let text = unsafe { properties.GetString(key) }.ok()?;
        take_string(text).filter(|value| !value.is_empty())
    };
    Some(InstalledApp {
        display_name,
        parsing_name,
        app_user_model_id: property(&APP_USER_MODEL_ID),
        link_target: property(&LINK_TARGET_PARSING_PATH),
    })
}

fn display_name(item: &IShellItem, kind: SIGDN) -> Option<String> {
    display_name_of_kind(item, kind).filter(|name| !name.trim().is_empty())
}

fn display_name_of_kind(item: &IShellItem, kind: SIGDN) -> Option<String> {
    // SAFETY: a name read on a live item; the string is freed below.
    let text = unsafe { item.GetDisplayName(kind) }.ok()?;
    take_string(text)
}

/// Copy a string the shell allocated, then free it.
fn take_string(text: PWSTR) -> Option<String> {
    if text.is_null() {
        return None;
    }
    // SAFETY: the shell returned a NUL-terminated string it allocated with the
    // task allocator; it is read once, then freed once.
    unsafe {
        let value = text.to_string().ok();
        CoTaskMemFree(Some(text.0 as *const core::ffi::c_void));
        value
    }
}
