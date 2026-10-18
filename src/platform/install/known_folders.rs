//! The folders an install lives in, from Windows' known folders and never
//! from the environment or a registry value: the per-user programs folder
//! Hexway is installed in, the Start menu's Programs folder its shortcut
//! goes in, and the two folders Hexway keeps its data in. None is created
//! here.

// -- Std Imports --
use std::path::PathBuf;

// -- Windows Imports --
use windows::Win32::System::Com::CoTaskMemFree;
use windows::Win32::UI::Shell::{
    FOLDERID_LocalAppData, FOLDERID_Programs, FOLDERID_RoamingAppData, FOLDERID_UserProgramFiles,
    KF_FLAG_DONT_VERIFY, SHGetKnownFolderPath,
};
use windows::core::GUID;

/// The name of Hexway's folder in each place.
const HEXWAY_FOLDER_NAME: &str = "Hexway";

/// The path of the known folder `id`, whether or not it exists yet.
fn known_folder(id: &GUID) -> Option<PathBuf> {
    // SAFETY: a GUID that outlives the call; the path it returns is freed
    // below on every path.
    let path = unsafe { SHGetKnownFolderPath(id, KF_FLAG_DONT_VERIFY, None) }.ok()?;
    // SAFETY: a NUL-terminated string the shell allocated, read then freed.
    let text = unsafe {
        let text = path.to_string().ok();
        CoTaskMemFree(Some(path.0 as *const core::ffi::c_void));
        text
    };
    text.filter(|text| !text.is_empty()).map(PathBuf::from)
}

/// `%LOCALAPPDATA%\Programs\Hexway`: where Hexway is installed.
pub fn install_folder() -> Option<PathBuf> {
    Some(known_folder(&FOLDERID_UserProgramFiles)?.join(HEXWAY_FOLDER_NAME))
}

/// The Start menu's Programs folder, where Hexway's shortcut goes.
pub fn start_menu_programs_folder() -> Option<PathBuf> {
    known_folder(&FOLDERID_Programs)
}

/// Hexway's two data folders, `%LOCALAPPDATA%\Hexway` first, then
/// `%APPDATA%\Hexway`: the order Remove my settings takes them in.
pub fn data_folders() -> [Option<PathBuf>; 2] {
    [&FOLDERID_LocalAppData, &FOLDERID_RoamingAppData]
        .map(|id| Some(known_folder(id)?.join(HEXWAY_FOLDER_NAME)))
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{data_folders, install_folder, start_menu_programs_folder};

    #[test]
    fn each_folder_is_absolute_and_hexway_s_own_inside_its_known_folder() {
        let install = install_folder().expect("the per-user programs folder");
        assert!(install.is_absolute());
        assert!(install.ends_with(r"Programs\Hexway"), "{}", install.display());
        assert!(start_menu_programs_folder().expect("the Start menu").is_absolute());
        let [local, roaming] = data_folders().map(|folder| folder.expect("a data folder"));
        assert!(local.ends_with("Hexway") && roaming.ends_with("Hexway"));
        assert_ne!(local, roaming);
        assert!(install.starts_with(local.parent().expect("local app data")), "programs live under local app data");
    }
}
