//! The folders an install lives in, from Windows' known folders and never
//! from the environment or a registry value: the per-user programs folder
//! Hexway goes in by default, the Start menu's Programs folder and the
//! desktop its shortcuts go in, the two folders Hexway keeps its data in,
//! and the places a chosen install folder is checked against. None is
//! created here.

// -- Std Imports --
use std::path::PathBuf;

// -- Windows Imports --
use windows::Win32::System::Com::CoTaskMemFree;
use windows::Win32::UI::Shell::{
    FOLDERID_Desktop, FOLDERID_Documents, FOLDERID_Downloads, FOLDERID_LocalAppData, FOLDERID_LocalAppDataLow,
    FOLDERID_Profile, FOLDERID_ProgramData, FOLDERID_ProgramFiles, FOLDERID_ProgramFilesX86, FOLDERID_Programs,
    FOLDERID_Public, FOLDERID_RoamingAppData, FOLDERID_SkyDrive, FOLDERID_UserProfiles, FOLDERID_UserProgramFiles,
    FOLDERID_Windows, KF_FLAG_DONT_VERIFY, KNOWN_FOLDER_FLAG, SHGetKnownFolderPath,
};
use windows::core::GUID;

/// The name of Hexway's folder in each place.
pub const HEXWAY_FOLDER_NAME: &str = "Hexway";

/// A known folder an install folder is weighed against.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KnownPlace {
    Windows,
    ProgramFiles,
    ProgramFilesX86,
    ProgramData,
    /// The folder every account shares.
    Public,
    RoamingAppData,
    LocalAppData,
    /// Writable by processes running at low integrity.
    LocalAppDataLow,
    OneDrive,
    /// The folder holding every account's profile.
    UserProfiles,
    /// This account's own profile.
    Profile,
    Desktop,
    Documents,
    Downloads,
    /// The per-user programs folder.
    UserProgramFiles,
}

impl KnownPlace {
    fn id(self) -> &'static GUID {
        match self {
            KnownPlace::Windows => &FOLDERID_Windows,
            KnownPlace::ProgramFiles => &FOLDERID_ProgramFiles,
            KnownPlace::ProgramFilesX86 => &FOLDERID_ProgramFilesX86,
            KnownPlace::ProgramData => &FOLDERID_ProgramData,
            KnownPlace::Public => &FOLDERID_Public,
            KnownPlace::RoamingAppData => &FOLDERID_RoamingAppData,
            KnownPlace::LocalAppData => &FOLDERID_LocalAppData,
            KnownPlace::LocalAppDataLow => &FOLDERID_LocalAppDataLow,
            KnownPlace::OneDrive => &FOLDERID_SkyDrive,
            KnownPlace::UserProfiles => &FOLDERID_UserProfiles,
            KnownPlace::Profile => &FOLDERID_Profile,
            KnownPlace::Desktop => &FOLDERID_Desktop,
            KnownPlace::Documents => &FOLDERID_Documents,
            KnownPlace::Downloads => &FOLDERID_Downloads,
            KnownPlace::UserProgramFiles => &FOLDERID_UserProgramFiles,
        }
    }
}

/// The path of the known folder `id`, whether or not it exists yet.
fn known_folder(id: &GUID) -> Option<PathBuf> {
    known_folder_with(id, KF_FLAG_DONT_VERIFY)
}

/// The path of the known folder `id` as `flags` ask for it: with
/// `KF_FLAG_CREATE` the shell makes the folder when it is missing.
pub(in crate::platform) fn known_folder_with(id: &GUID, flags: KNOWN_FOLDER_FLAG) -> Option<PathBuf> {
    // SAFETY: a GUID that outlives the call; the path it returns is freed
    // below on every path.
    let path = unsafe { SHGetKnownFolderPath(id, flags, None) }.ok()?;
    // SAFETY: a NUL-terminated string the shell allocated, read then freed.
    let text = unsafe {
        let text = path.to_string().ok();
        CoTaskMemFree(Some(path.0 as *const core::ffi::c_void));
        text
    };
    text.filter(|text| !text.is_empty()).map(PathBuf::from)
}

/// The path of `place` on this PC, when Windows names one.
pub fn known_place(place: KnownPlace) -> Option<PathBuf> {
    known_folder(place.id())
}

/// `%LOCALAPPDATA%\Programs\Hexway`: where Hexway is installed unless the
/// person picks another folder.
pub fn default_install_folder() -> Option<PathBuf> {
    Some(known_folder(&FOLDERID_UserProgramFiles)?.join(HEXWAY_FOLDER_NAME))
}

/// The Start menu's Programs folder, where Hexway's entry goes.
pub fn start_menu_programs_folder() -> Option<PathBuf> {
    known_folder(&FOLDERID_Programs)
}

/// This account's own desktop, never the one every account shares.
pub fn desktop_folder() -> Option<PathBuf> {
    known_folder(&FOLDERID_Desktop)
}

/// Hexway's two data folders, `%LOCALAPPDATA%\Hexway` first, then
/// `%APPDATA%\Hexway`: the order Remove my settings takes them in.
pub fn data_folders() -> [Option<PathBuf>; 2] {
    data_folders_of(HEXWAY_FOLDER_NAME)
}

/// The two data folders of the product whose folder name is `product`, in
/// the same order.
pub fn data_folders_of(product: &str) -> [Option<PathBuf>; 2] {
    [&FOLDERID_LocalAppData, &FOLDERID_RoamingAppData].map(|id| Some(known_folder(id)?.join(product)))
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{KnownPlace, data_folders, default_install_folder, desktop_folder, known_place, start_menu_programs_folder};

    #[test]
    fn each_folder_is_absolute_and_hexway_s_own_inside_its_known_folder() {
        let install = default_install_folder().expect("the per-user programs folder");
        assert!(install.is_absolute());
        assert!(install.ends_with(r"Programs\Hexway"), "{}", install.display());
        assert!(start_menu_programs_folder().expect("the Start menu").is_absolute());
        assert!(desktop_folder().expect("the desktop").is_absolute());
        let [local, roaming] = data_folders().map(|folder| folder.expect("a data folder"));
        assert!(local.ends_with("Hexway") && roaming.ends_with("Hexway"));
        assert_ne!(local, roaming);
        assert!(install.starts_with(local.parent().expect("local app data")), "programs live under local app data");
    }

    #[test]
    fn the_places_a_folder_is_weighed_against_are_named() {
        let profile = known_place(KnownPlace::Profile).expect("the profile");
        let desktop = known_place(KnownPlace::Desktop).expect("the desktop");
        assert!(profile.is_absolute() && desktop.is_absolute());
        for place in [KnownPlace::Windows, KnownPlace::ProgramFiles, KnownPlace::ProgramData, KnownPlace::UserProfiles] {
            assert!(known_place(place).is_some_and(|path| path.is_absolute()), "{place:?}");
        }
    }
}
