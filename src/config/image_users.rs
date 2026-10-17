//! What can name a picture, gathered in one place so the sweep never moves
//! one in use: the settings as they are now (tiles, pins, hives, presets,
//! app icons, the Start button), `config.ini` as it applied, every step any
//! history could walk back or forward, and on disk the settings folder,
//! `config.ini` and every save point. Names are read with the shared
//! reference rule, so a kind in any case counts.

// -- Std Imports --
use std::path::PathBuf;

// -- Crate Imports --
use super::images::image_names_in;
use super::settings::{SettingsPaths, SettingsStore};

/// Every picture the live settings, `config.ini` as it applied and the
/// histories' steps name, each once, sorted. `histories` holds what each
/// history's steps name.
pub fn used_image_names(
    store: &SettingsStore,
    config_file: Option<&[u8]>,
    histories: &[Vec<String>],
) -> Vec<String> {
    let mut names = Vec::new();
    for line in store.line_texts() {
        image_names_in(&line, &mut names);
    }
    if let Some(bytes) = config_file {
        image_names_in(&String::from_utf8_lossy(bytes), &mut names);
    }
    names.extend(histories.iter().flatten().cloned());
    names.sort_unstable();
    names.dedup();
    names
}

/// The files and folders whose files the sweep reads for names before it
/// moves anything: the settings folder (`settings.ini` as saved, and any
/// file a handover renamed), the save points, and `config.ini`.
pub fn image_places(paths: Option<&SettingsPaths>, config_file: Option<PathBuf>) -> Vec<PathBuf> {
    let mut places = Vec::new();
    if let Some(paths) = paths {
        places.extend(paths.settings_file.parent().map(std::path::Path::to_path_buf));
        places.extend(paths.backup_directory.clone());
    }
    places.extend(config_file);
    places
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{image_places, used_image_names};
    use crate::config::settings::SettingsPaths;
    use crate::config::store_from_text;
    use std::path::PathBuf;

    const NAME: &str = "9f3c0a17e2b4d861.png";

    fn protected(text: &str) -> bool {
        used_image_names(&store_from_text(text), None, &[]) == [NAME]
    }

    #[test]
    fn every_record_of_the_live_settings_protects_its_picture() {
        assert!(protected(&format!("[page.p]\norder = 1\n[tile.t]\nparent = page.p\nicon = image:{NAME}\n")));
        assert!(protected(&format!("[pin.p]\ntarget = app:x\nicon = Image:{NAME}\n")));
        assert!(protected(&format!("[hive.h]\nname = H\nicon = image:{NAME}\n")));
        assert!(protected(&format!("[preset.p]\nname = P\nstart_button_icon = image:{NAME}\n")));
        assert!(protected(&format!("[app_icon.a]\ntarget = app:x\nicon = IMAGE:{NAME}\n")));
        assert!(protected(&format!("[look]\nstart_button_icon = image:{NAME}\n")));
        assert!(protected(&format!("[account]\npicture = image:{NAME}\n")));
        assert!(!protected("[look]\nform = islands\n"));
    }

    #[test]
    fn config_ini_and_each_history_protect_their_pictures() {
        let empty = store_from_text("");
        let config = format!("[look]\nstart_button_icon = Image:{NAME}\n");
        assert_eq!(used_image_names(&empty, Some(config.as_bytes()), &[]), [NAME]);
        for at in 0..3 {
            let mut histories = vec![Vec::new(), Vec::new(), Vec::new()];
            histories[at].push(NAME.to_owned());
            assert_eq!(used_image_names(&empty, None, &histories), [NAME], "history {at}");
        }
        assert!(used_image_names(&empty, None, &[Vec::new()]).is_empty());
    }

    #[test]
    fn the_sweep_reads_the_settings_folder_the_save_points_and_config_ini() {
        let paths = SettingsPaths {
            settings_file: PathBuf::from(r"C:\Hexway\settings.ini"),
            backup_directory: Some(PathBuf::from(r"C:\Local\backups")),
        };
        let places = image_places(Some(&paths), Some(PathBuf::from(r"C:\Hexway\config.ini")));
        assert_eq!(
            places,
            [
                PathBuf::from(r"C:\Hexway"),
                PathBuf::from(r"C:\Local\backups"),
                PathBuf::from(r"C:\Hexway\config.ini")
            ]
        );
    }
}
