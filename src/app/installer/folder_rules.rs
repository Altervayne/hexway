//! The rules a folder for Hexway is weighed by, apart from the disk: where
//! Hexway goes inside the folder picked, the places it never goes, which of
//! them speaks first, and the longest folder it takes. Every path here is
//! as the file system resolves it, so a link or a substituted drive on the
//! way is judged by where it really leads.

// -- Std Imports --
use std::os::windows::ffi::OsStrExt;
use std::path::{Path, PathBuf};

// -- Crate Imports --
use crate::ui::FolderRefusal;

/// The name of the folder Hexway goes in, inside the one picked.
pub(super) const HEXWAY_FOLDER: &str = "Hexway";

/// The longest install folder, in UTF-16 units: the longest path Hexway
/// writes inside it, `.previous\hexway.exe` and the module programs to come,
/// stays under the limit starting a program and writing a link still have.
pub(super) const LONGEST_FOLDER: usize = 200;

/// The places a folder is weighed against, each resolved.
#[derive(Clone, Debug, Default)]
pub(super) struct FolderPlaces {
    /// Windows and Program Files: needing administrator rights.
    pub(super) administrator: Vec<PathBuf>,
    /// Shared by every account.
    pub(super) shared: Vec<PathBuf>,
    /// Hexway's two data folders.
    pub(super) settings: Vec<PathBuf>,
    /// Following the account to other PCs.
    pub(super) roams: Vec<PathBuf>,
    /// Writable by programs running at low integrity.
    pub(super) low_rights: Vec<PathBuf>,
    pub(super) temp: Vec<PathBuf>,
    pub(super) onedrive: Vec<PathBuf>,
    /// The person's own folders, never picked for Hexway: the profile, its
    /// desktop, documents and downloads.
    pub(super) personal: Vec<PathBuf>,
    /// The folder of every account's profile, and this account's own.
    pub(super) profiles: Option<PathBuf>,
    pub(super) profile: Option<PathBuf>,
    /// The folders other installed programs name.
    pub(super) programs: Vec<PathBuf>,
}

/// The folder Hexway goes in for `picked`: a `Hexway` folder inside it,
/// unless it is named so already.
pub(super) fn final_folder(picked: &Path) -> PathBuf {
    let named = picked.file_name().is_some_and(|name| name.eq_ignore_ascii_case(HEXWAY_FOLDER));
    if named { picked.to_path_buf() } else { picked.join(HEXWAY_FOLDER) }
}

/// Whether `path` is `base` or inside it, in any case.
pub(super) fn is_within(path: &Path, base: &Path) -> bool {
    let text = |path: &Path| path.to_string_lossy().trim_end_matches('\\').to_lowercase();
    let (path, base) = (text(path), text(base));
    path == base || path.strip_prefix(&base).is_some_and(|rest| rest.starts_with('\\'))
}

/// Whether `path` is a drive's root.
pub(super) fn is_drive_root(path: &Path) -> bool {
    path.parent().is_none()
}

/// The first place `folder`, the one Hexway goes in, may not be in, as its
/// refusal. Hexway's data folders speak before the roaming folder that holds
/// one of them, and the person's own folders are judged as the one picked.
pub(super) fn place_refusal(folder: &Path, places: &FolderPlaces) -> Option<FolderRefusal> {
    let within_any = |bases: &[PathBuf]| bases.iter().any(|base| is_within(folder, base));
    let same = |first: &Path, second: &Path| is_within(first, second) && is_within(second, first);
    let picked = folder.parent().unwrap_or(folder);
    let profiles = places.profiles.as_deref();
    let ordered = [
        (within_any(&places.administrator), FolderRefusal::Administrator),
        (within_any(&places.shared) || profiles.is_some_and(|profiles| same(picked, profiles)), FolderRefusal::Shared),
        (within_any(&places.settings), FolderRefusal::Settings),
        (within_any(&places.roams), FolderRefusal::Roams),
        (within_any(&places.low_rights), FolderRefusal::LowRights),
        (within_any(&places.temp), FolderRefusal::Temp),
        (within_any(&places.onedrive), FolderRefusal::OneDrive),
        (places.personal.iter().any(|own| same(picked, own)), FolderRefusal::OwnFiles),
        (within_any(&places.programs), FolderRefusal::OtherProgram),
    ];
    if let Some((_, refusal)) = ordered.into_iter().find(|(applies, _)| *applies) {
        return Some(refusal);
    }
    let own = places.profile.as_deref().is_some_and(|profile| is_within(folder, profile));
    (!own && profiles.is_some_and(|profiles| is_within(folder, profiles))).then_some(FolderRefusal::OtherAccount)
}

/// The refusal a folder that already holds this account's install can
/// still meet: a place that needs administrator rights, where another
/// account could have put it.
pub(super) fn safety_refusal(folder: &Path, places: &FolderPlaces) -> Option<FolderRefusal> {
    places.administrator.iter().any(|base| is_within(folder, base)).then_some(FolderRefusal::Administrator)
}

/// Whether `folder` is too long to hold Hexway.
pub(super) fn is_too_long(folder: &Path) -> bool {
    folder.as_os_str().encode_wide().count() > LONGEST_FOLDER
}

/// Keep of `locations` only the folders a program could own: never a
/// drive's root, nor a folder holding one of `anchors` (the profile, the
/// per-user programs folder), which entries sometimes name.
pub(super) fn program_folders(locations: Vec<PathBuf>, anchors: &[PathBuf]) -> Vec<PathBuf> {
    locations
        .into_iter()
        .filter(|location| !is_drive_root(location) && !anchors.iter().any(|anchor| is_within(anchor, location)))
        .collect()
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{FolderPlaces, final_folder, is_too_long, is_within, place_refusal, program_folders};
    use crate::ui::FolderRefusal;
    use std::path::{Path, PathBuf};

    fn places() -> FolderPlaces {
        let all = |paths: &[&str]| paths.iter().map(PathBuf::from).collect::<Vec<_>>();
        FolderPlaces {
            administrator: all(&[r"C:\Windows", r"C:\Program Files", r"C:\Program Files (x86)"]),
            shared: all(&[r"C:\ProgramData", r"C:\Users\Public"]),
            settings: all(&[r"C:\Users\Flo\AppData\Local\Hexway", r"C:\Users\Flo\AppData\Roaming\Hexway"]),
            roams: all(&[r"C:\Users\Flo\AppData\Roaming"]),
            low_rights: all(&[r"C:\Users\Flo\AppData\LocalLow"]),
            temp: all(&[r"C:\Users\Flo\AppData\Local\Temp"]),
            onedrive: all(&[r"C:\Users\Flo\OneDrive"]),
            personal: all(&[r"C:\Users\Flo", r"C:\Users\Flo\Documents", r"C:\Users\Flo\Desktop"]),
            profiles: Some(PathBuf::from(r"C:\Users")),
            profile: Some(PathBuf::from(r"C:\Users\Flo")),
            programs: all(&[r"D:\Games\Steam"]),
        }
    }

    fn refusal(folder: &str) -> Option<FolderRefusal> {
        place_refusal(Path::new(folder), &places())
    }

    #[test]
    fn hexway_goes_in_a_folder_of_its_own_inside_the_one_picked() {
        assert_eq!(final_folder(Path::new(r"D:\Apps")), PathBuf::from(r"D:\Apps\Hexway"));
        assert_eq!(final_folder(Path::new(r"D:\Apps\HEXWAY")), PathBuf::from(r"D:\Apps\HEXWAY"), "named so already");
        assert_eq!(final_folder(Path::new(r"D:\")), PathBuf::from(r"D:\Hexway"), "a drive's root");
        assert!(is_within(Path::new(r"c:\users\flo\X"), Path::new(r"C:\Users\Flo\")));
        assert!(!is_within(Path::new(r"C:\Users\Flo2"), Path::new(r"C:\Users\Flo")), "a sibling of the same start");
    }

    #[test]
    fn each_place_hexway_never_goes_in_says_its_own_reason() {
        assert_eq!(refusal(r"C:\Program Files\Hexway"), Some(FolderRefusal::Administrator));
        assert_eq!(refusal(r"c:\windows\system32\Hexway"), Some(FolderRefusal::Administrator), "any case");
        assert_eq!(refusal(r"C:\ProgramData\Hexway"), Some(FolderRefusal::Shared));
        assert_eq!(refusal(r"C:\Users\Hexway"), Some(FolderRefusal::Shared), "the folder of every profile");
        assert_eq!(refusal(r"C:\Users\Flo\AppData\Roaming\Hexway"), Some(FolderRefusal::Settings), "the settings speak first");
        assert_eq!(refusal(r"C:\Users\Flo\AppData\Roaming\Tools\Hexway"), Some(FolderRefusal::Roams));
        assert_eq!(refusal(r"C:\Users\Flo\AppData\LocalLow\Hexway"), Some(FolderRefusal::LowRights));
        assert_eq!(refusal(r"C:\Users\Flo\AppData\Local\Temp\Hexway"), Some(FolderRefusal::Temp));
        assert_eq!(refusal(r"C:\Users\Flo\OneDrive\Apps\Hexway"), Some(FolderRefusal::OneDrive));
        assert_eq!(refusal(r"C:\Users\Flo\Documents\Hexway"), Some(FolderRefusal::OwnFiles), "Documents picked");
        assert_eq!(refusal(r"C:\Users\Flo\Hexway"), Some(FolderRefusal::OwnFiles), "the profile picked");
        assert_eq!(refusal(r"D:\Games\Steam\Hexway"), Some(FolderRefusal::OtherProgram));
        assert_eq!(refusal(r"C:\Users\Someone\Hexway"), Some(FolderRefusal::OtherAccount));
    }

    #[test]
    fn the_person_s_own_places_and_other_drives_take_hexway() {
        for folder in [
            r"C:\Users\Flo\AppData\Local\Programs\Hexway",
            r"C:\Users\Flo\Documents\Apps\Hexway",
            r"C:\Users\Flo\Tools\Hexway",
            r"D:\Apps\Hexway",
            r"D:\Hexway",
            r"D:\Games\SteamTools\Hexway",
        ] {
            assert_eq!(refusal(folder), None, "{folder}");
        }
    }

    #[test]
    fn a_folder_past_the_limit_is_too_long() {
        let base = format!(r"D:\{}", "a".repeat(190));
        assert!(!is_too_long(&Path::new(&base).join("Hexway")), "197 units");
        assert!(is_too_long(&Path::new(&base).join("Hexway-longer")));
    }

    #[test]
    fn a_program_s_folder_counts_unless_it_holds_the_person_s_own_places() {
        let anchors = [PathBuf::from(r"C:\Users\Flo"), PathBuf::from(r"C:\Users\Flo\AppData\Local\Programs")];
        let locations = [r"C:\", r"C:\Users", r"C:\Users\Flo\AppData\Local\Programs", r"D:\Tools\Other"];
        let kept = program_folders(locations.iter().map(PathBuf::from).collect(), &anchors);
        assert_eq!(kept, [PathBuf::from(r"D:\Tools\Other")]);
    }
}
