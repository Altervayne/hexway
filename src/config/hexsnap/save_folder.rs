//! The folders captures and recordings are saved to. A key holds the folder as
//! the person wrote it, `%VAR%` kept; no key means the Screenshots folder, or
//! Videos\Screen Recordings for recordings, which this module never names and
//! the settings never write. A chosen folder is
//! expanded at use and must be absolute, and it may not sit in a folder the
//! products keep their own files in: a capture saved there would be mixed with
//! settings, save points and state, and swept with them. The comparison is
//! over path components as text, ignoring case, with `.` and `..` resolved and
//! trailing dots and spaces trimmed off every name that is left once that is
//! done (a name of only dots is dropped). Windows trims only the last name, so
//! this refuses more than it must for a middle name. A `\\?\` path is taken
//! literally, so nothing is trimmed there. It does not resolve short 8.3 names or follow links and
//! junctions, by design: the check is pure.

// -- Std Imports --
use std::fmt;
use std::path::{Component, Path, PathBuf};

// -- Crate Imports --
use super::keys::HexsnapSettings;
use crate::config::environment::expand_environment_variables;
use crate::config::install_record::product_folder_names;
use crate::config::paths::product_folder;

/// Why a chosen folder is not used.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FolderRefusal {
    /// The expanded text is not a full path, such as a relative one or one
    /// that names a variable that is not set.
    NotAbsolute,
    /// The folder is, or is inside, a product's own folder.
    InsideProductFolder,
}

impl fmt::Display for FolderRefusal {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            FolderRefusal::NotAbsolute => "it is not a full path",
            FolderRefusal::InsideProductFolder => "it is inside a folder Hexway's programs keep their own files in",
        })
    }
}

/// Every folder a product keeps its own files in, for the variables that are
/// set.
pub fn product_folders() -> Vec<PathBuf> {
    ["APPDATA", "LOCALAPPDATA"]
        .into_iter()
        .flat_map(|variable| product_folder_names().filter_map(move |product| product_folder(variable, product)))
        .collect()
}

/// The folder `text` names once its variables are expanded by `expand`, or
/// why it is refused. `products` are the folders it may not be inside.
pub fn chosen_folder(
    text: &str,
    expand: impl Fn(&str) -> String,
    products: &[PathBuf],
) -> Result<PathBuf, FolderRefusal> {
    let expanded = PathBuf::from(expand(text.trim()));
    if !expanded.is_absolute() {
        return Err(FolderRefusal::NotAbsolute);
    }
    let parts = resolved_parts(&expanded);
    let inside = products.iter().any(|product| {
        let product = resolved_parts(product);
        !product.is_empty() && parts.starts_with(&product)
    });
    if inside {
        return Err(FolderRefusal::InsideProductFolder);
    }
    Ok(expanded)
}

/// `folder`, picked in a dialog, or why captures are not saved there: by the
/// same rule as a folder written in the settings.
pub fn picked_folder(folder: &Path) -> Result<PathBuf, FolderRefusal> {
    chosen_folder(&folder.to_string_lossy(), str::to_owned, &product_folders())
}

/// The folder `settings` save to: `Ok(None)` for the Screenshots folder. The
/// environment supplies the variables and the product folders.
pub fn configured_folder(settings: &HexsnapSettings) -> Result<Option<PathBuf>, FolderRefusal> {
    configured(settings.save_folder.as_deref())
}

/// The folder recordings go to under `settings`: `Ok(None)` for Videos\Screen
/// Recordings, refused by the same rules as the save folder.
pub fn configured_record_folder(settings: &HexsnapSettings) -> Result<Option<PathBuf>, FolderRefusal> {
    configured(settings.record.folder.as_deref())
}

/// The folder of `settings` that may hold recordings cut short: the one they
/// name, though it is refused now. Nothing new is ever saved in it by this.
pub fn past_record_folder(settings: &HexsnapSettings) -> Option<PathBuf> {
    let folder = settings.record.folder.as_deref()?;
    chosen_folder(folder, expand_environment_variables, &[]).ok()
}

fn configured(text: Option<&str>) -> Result<Option<PathBuf>, FolderRefusal> {
    let Some(text) = text else {
        return Ok(None);
    };
    chosen_folder(text, expand_environment_variables, &product_folders()).map(Some)
}

/// The components of `path`, lower case, with `.` dropped and `..` taking the
/// component before it away, both on the names as written; the verbatim
/// `\\?\` form reads as the plain one. Outside the verbatim form every name
/// that is left then loses its trailing dots and spaces, and is dropped if
/// nothing is left, so a name of only dots goes like `.`.
fn resolved_parts(path: &Path) -> Vec<String> {
    let text = path.to_string_lossy();
    let verbatim = text.starts_with(r"\\?\");
    let plain = text.strip_prefix(r"\\?\").map_or_else(|| path.to_path_buf(), PathBuf::from);
    let mut parts: Vec<String> = Vec::new();
    for component in plain.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                // The prefix and the root stay.
                if parts.len() > 2 {
                    parts.pop();
                }
            }
            Component::Normal(name) => {
                parts.push(name.to_string_lossy().to_lowercase());
            }
            other => parts.push(other.as_os_str().to_string_lossy().to_lowercase()),
        }
    }
    if verbatim {
        return parts;
    }
    // The prefix and the root are the first two parts and stay as they are.
    let names = parts.split_off(parts.len().min(2));
    parts.extend(names.into_iter().filter_map(|name| {
        let name = name.trim_end_matches(['.', ' ']);
        (!name.is_empty()).then(|| name.to_owned())
    }));
    parts
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{FolderRefusal, chosen_folder, configured_folder, configured_record_folder, past_record_folder, product_folders};
    use crate::config::hexsnap::keys::HexsnapSettings;
    use std::path::PathBuf;

    fn products() -> Vec<PathBuf> {
        vec![
            PathBuf::from(r"C:\Users\me\AppData\Roaming\Hexsnap"),
            PathBuf::from(r"C:\Users\me\AppData\Local\Hexway"),
            PathBuf::from(r"C:\Users\me\AppData\Local\Hexpick"),
        ]
    }

    fn expand(text: &str) -> String {
        text.replace("%USERPROFILE%", r"C:\Users\me").replace("%APPDATA%", r"C:\Users\me\AppData\Roaming")
    }

    fn chosen(text: &str) -> Result<PathBuf, FolderRefusal> {
        chosen_folder(text, expand, &products())
    }

    #[test]
    fn a_folder_expands_its_variables_at_use() {
        assert_eq!(chosen(r"%USERPROFILE%\Pictures\Shots"), Ok(PathBuf::from(r"C:\Users\me\Pictures\Shots")));
        assert_eq!(chosen(r"  D:\Shots  "), Ok(PathBuf::from(r"D:\Shots")), "trimmed");
        assert_eq!(chosen(r"C:\Users\me\AppData\Roaming"), Ok(PathBuf::from(r"C:\Users\me\AppData\Roaming")));
    }

    #[test]
    fn a_folder_that_is_not_a_full_path_is_refused() {
        for text in [r"Shots", r"..\Shots", r"\Shots", r"%NOPE%\Shots", "", r"D:Shots"] {
            assert_eq!(chosen(text), Err(FolderRefusal::NotAbsolute), "{text:?}");
        }
    }

    #[test]
    fn a_folder_in_or_at_any_product_s_folder_is_refused_however_it_is_spelled() {
        for text in [
            r"C:\Users\me\AppData\Roaming\Hexsnap",
            r"C:\Users\me\AppData\Roaming\Hexsnap\Shots",
            r"c:\users\ME\appdata\roaming\HEXSNAP\backups",
            r"C:/Users/me/AppData/Roaming/Hexsnap/Shots",
            r"C:\Users\me\AppData\Roaming\Hexsnap\",
            r"%APPDATA%\Hexsnap\Shots",
            r"C:\Users\me\AppData\Local\Hexway",
            r"C:\Users\me\AppData\Local\Hexway\backups\Shots",
            r"C:\Users\me\AppData\Local\Hexpick\history",
            r"C:\Users\me\AppData\Roaming\Elsewhere\..\Hexsnap\Shots",
            r"C:\Users\me\AppData\Roaming\.\Hexsnap",
            r"\\?\C:\Users\me\AppData\Roaming\Hexsnap",
            r"C:\Users\me\AppData\Roaming\Hexsnap\ \..\Shots",
            r"C:\Users\me\AppData\Roaming\Hexsnap\...\..\Shots",
            r"C:\Users\me\AppData\Roaming\Hexsnap.\Shots",
        ] {
            assert_eq!(chosen(text), Err(FolderRefusal::InsideProductFolder), "{text:?}");
        }
    }

    #[test]
    fn trailing_dots_and_spaces_on_a_name_do_not_escape_a_product_s_folder() {
        for root in [r"C:\Users\me\AppData\Roaming", r"C:\Users\me\AppData\Local"] {
            let product = if root.ends_with("Roaming") { "Hexsnap" } else { "Hexway" };
            for spelled in [format!("{product}."), format!("{product} "), format!("{product}. ."), format!("{product}...")] {
                let text = format!(r"{root}\{spelled}\Shots");
                assert_eq!(chosen(&text), Err(FolderRefusal::InsideProductFolder), "{text:?}");
            }
        }
        assert_eq!(chosen(r"C:\Users\me\AppData\Roaming\Hexsnap.\Shots"), Err(FolderRefusal::InsideProductFolder));
    }

    #[test]
    fn a_name_of_only_dots_is_dropped_like_a_current_folder_and_a_verbatim_path_is_literal() {
        assert_eq!(chosen(r"C:\Users\me\AppData\Roaming\...\Hexsnap"), Err(FolderRefusal::InsideProductFolder));
        assert!(chosen(r"C:\Users\me\AppData\Roaming\Hexsnap\..\...\Shots").is_ok());
        assert!(chosen(r"\\?\C:\Users\me\AppData\Roaming\Hexsnap.\Shots").is_ok());
        assert!(chosen(r"C:\Users\me\AppData\Roaming\Hexsnap.Shots").is_ok());
    }

    #[test]
    fn a_folder_beside_or_above_a_product_s_folder_is_kept() {
        for text in [
            r"C:\Users\me\AppData\Roaming\HexsnapShots",
            r"C:\Users\me\AppData\Roaming\Hexsnap2",
            r"C:\Users\me\AppData\Local\Hexsnap",
            r"C:\Users\me\AppData\Roaming\Hexsnap\..\Shots",
            r"C:\Users\me\AppData\Local",
            r"C:\Users\me\AppData\Roaming\Hexpick",
            r"D:\Users\me\AppData\Roaming\Hexsnap",
        ] {
            assert!(chosen(text).is_ok(), "{text:?}");
        }
    }

    #[test]
    fn no_folder_means_the_screenshots_folder_and_the_environment_names_the_products() {
        assert_eq!(configured_folder(&HexsnapSettings::default()), Ok(None));
        let found = product_folders();
        // Read only: the variables are this session's own.
        let roaming = PathBuf::from(std::env::var_os("APPDATA").expect("APPDATA is set"));
        let local = PathBuf::from(std::env::var_os("LOCALAPPDATA").expect("LOCALAPPDATA is set"));
        for product in ["Hexway", "Hexpick", "Hexsnap", "Hexspan", "Hexboard"] {
            assert!(found.contains(&roaming.join(product)) && found.contains(&local.join(product)), "{product}");
            let inside = local.join(product).join("Shots").display().to_string();
            let settings = HexsnapSettings { save_folder: Some(inside), ..HexsnapSettings::default() };
            assert_eq!(configured_folder(&settings), Err(FolderRefusal::InsideProductFolder), "{product}");
        }
        let settings = HexsnapSettings { save_folder: Some(roaming.join("Hexsnap").join("Shots").display().to_string()), ..HexsnapSettings::default() };
        assert_eq!(configured_folder(&settings), Err(FolderRefusal::InsideProductFolder));
        let settings = HexsnapSettings { save_folder: Some("%HEXSNAP_TEST_NEVER_SET%\\Shots".to_owned()), ..HexsnapSettings::default() };
        assert_eq!(configured_folder(&settings), Err(FolderRefusal::NotAbsolute));
        assert_eq!(configured_record_folder(&HexsnapSettings::default()), Ok(None));
        let mut record = HexsnapSettings::default();
        record.record.folder = Some(roaming.join("Hexsnap").join("Clips").display().to_string());
        assert_eq!(configured_record_folder(&record), Err(FolderRefusal::InsideProductFolder));
        assert_eq!(past_record_folder(&record), Some(roaming.join("Hexsnap").join("Clips")), "still looked in");
        assert_eq!(configured_folder(&record), Ok(None), "the save folder is its own key");
        record.record.folder = Some(r"%HEXSNAP_TEST_NEVER_SET%\Clips".to_owned());
        assert_eq!(configured_record_folder(&record), Err(FolderRefusal::NotAbsolute));
        assert_eq!(past_record_folder(&record), None);
        record.record.folder = Some(r"D:\Clips".to_owned());
        assert_eq!(configured_record_folder(&record), Ok(Some(PathBuf::from(r"D:\Clips"))));
        assert!(FolderRefusal::InsideProductFolder.to_string().contains("keep their own files"));
    }
}
