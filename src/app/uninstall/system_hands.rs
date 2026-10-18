//! The uninstall's hands on this PC. Every path is the known install folder,
//! the Start menu's Programs folder or a data folder, joined with a bare name
//! the install record or the uninstaller itself holds; nothing is ever
//! removed recursively, and what is already gone counts as removed.

// -- Std Imports --
use std::fs::Metadata;
use std::io::ErrorKind;
use std::os::windows::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::time::Duration;

// -- Crate Imports --
use super::steps::{DataFolder, ProgramNames, QuitAnswer, SignInStart, UninstallHands};
use crate::app::takeover::{Settled, settle_record};
use crate::config::{
    HEXWAY_PROGRAM, HEXWAY_SHORTCUT, INSTALL_RECORD_FILE_NAME, InstallRecordRead, default_state_path,
    load_install_record, load_state, save_shell_off,
};
use crate::platform::{
    APPS_ENTRY_KEY, Recycling, SIGN_IN_APPROVED, SIGN_IN_RUN, data_folders, read_run_value, recycle_folder,
    remove_apps_entry, running_hexways, start_menu_programs_folder, starts_this_hexway, wait_for_exit,
    write_run_value,
};

/// How long the running Hexways get to quit, together.
const QUIT_LIMIT: Duration = Duration::from_secs(15);

/// The folders a setup stages files in, inside the install folder.
const STAGING_FOLDERS: [&str; 2] = [".incoming", ".previous"];

/// The name the uninstaller takes in the install folder when it cannot
/// leave it.
const LEFT_BEHIND_NAME: &str = "hexway-uninstalled.exe";

/// The attribute Windows sets on a link or a junction.
const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x400;

/// The uninstaller's hands over the install in `folder`.
pub(super) struct SystemHands {
    folder: PathBuf,
    own_program: PathBuf,
    /// End the running Hexways rather than ask them to quit: the person
    /// chose it after one would not quit.
    ending: bool,
}

impl SystemHands {
    /// `own_program` is the running uninstaller, inside `folder`.
    pub(super) fn new(folder: PathBuf, own_program: PathBuf) -> SystemHands {
        SystemHands { folder, own_program, ending: false }
    }

    /// The same hands, ending the running Hexways at once.
    pub(super) fn ending(self) -> SystemHands {
        SystemHands { ending: true, ..self }
    }
}

/// Remove the file at `path`; one already gone is removed.
fn remove_if_present(path: &Path) -> Result<(), String> {
    match std::fs::remove_file(path) {
        Err(error) if error.kind() != ErrorKind::NotFound => Err(format!("{}: {error}", path.display())),
        _ => Ok(()),
    }
}

/// Whether `metadata`, read without following links, is a reparse point: a
/// symbolic link or a junction, which may lead out of its folder.
pub(in crate::app) fn is_link(metadata: &Metadata) -> bool {
    metadata.file_type().is_symlink() || metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0
}

/// Whether `path` sits directly in `folder`, both as the file system
/// resolves them.
fn is_directly_in(path: &Path, folder: &Path) -> bool {
    let parent = std::fs::canonicalize(path).ok().and_then(|path| path.parent().map(Path::to_path_buf));
    parent.is_some() && parent == std::fs::canonicalize(folder).ok()
}

/// `known` and every name in `listed` not already in it, in order.
fn with_known(known: &str, listed: impl IntoIterator<Item = String>) -> Vec<String> {
    let mut names = vec![known.to_owned()];
    for name in listed {
        if !names.iter().any(|kept| kept.eq_ignore_ascii_case(&name)) {
            names.push(name);
        }
    }
    names
}

impl UninstallHands for SystemHands {
    fn read_names(&mut self) -> ProgramNames {
        let (programs, refused) = match load_install_record(&self.folder.join(INSTALL_RECORD_FILE_NAME)) {
            InstallRecordRead::Here { record, refused_names } => (record.programs, refused_names),
            InstallRecordRead::Absent | InstallRecordRead::Unreadable(_) => (Vec::new(), Vec::new()),
        };
        ProgramNames {
            files: with_known(HEXWAY_PROGRAM, programs.iter().flat_map(|program| program.files.clone())),
            shortcuts: with_known(HEXWAY_SHORTCUT, programs.iter().filter_map(|program| program.shortcut.clone())),
            refused,
        }
    }

    fn quit_running_hexways(&mut self) -> QuitAnswer {
        let running = running_hexways();
        // One that could never be seen closing is not asked: none is.
        if !running.iter().all(|hexway| hexway.watchable()) {
            return QuitAnswer::Unwatched;
        }
        for hexway in &running {
            if self.ending {
                hexway.end();
            } else {
                hexway.ask_to_quit();
            }
        }
        if wait_for_exit(&running, QUIT_LIMIT) { QuitAnswer::Ended } else { QuitAnswer::StillRunning }
    }

    fn settle_taskbar(&mut self) -> Option<Settled> {
        settle_record()
    }

    fn clear_kept_takeover(&mut self) -> Result<(), String> {
        let Some(path) = default_state_path() else {
            return Ok(());
        };
        if !load_state(Some(&path)).shell.kept {
            return Ok(());
        }
        save_shell_off(&path)
    }

    fn remove_sign_in_start(&mut self) -> Result<SignInStart, String> {
        let command = read_run_value(SIGN_IN_RUN).map_err(|error| error.to_string())?;
        match command {
            None => Ok(SignInStart::Absent),
            Some(command) if starts_this_hexway(&command) => {
                // The twin first: a stop between the two leaves the value
                // that names this copy, so a second run removes both.
                write_run_value(SIGN_IN_APPROVED, None).map_err(|error| error.to_string())?;
                write_run_value(SIGN_IN_RUN, None).map_err(|error| error.to_string())?;
                Ok(SignInStart::Removed)
            }
            Some(command) => Ok(SignInStart::Another(command)),
        }
    }

    fn own_program(&self) -> String {
        self.own_program.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default()
    }

    fn remove_program_file(&mut self, name: &str) -> Result<(), String> {
        remove_if_present(&self.folder.join(name))
    }

    fn remove_staged_copies(&mut self, names: &[String]) -> Result<Vec<PathBuf>, String> {
        let mut links = Vec::new();
        for staging in STAGING_FOLDERS.map(|staging| self.folder.join(staging)) {
            let Ok(metadata) = std::fs::symlink_metadata(&staging) else {
                continue;
            };
            // Never followed: a link, or a folder that resolves elsewhere.
            if is_link(&metadata) || (metadata.is_dir() && !is_directly_in(&staging, &self.folder)) {
                links.push(staging);
                continue;
            }
            if !metadata.is_dir() {
                continue;
            }
            for name in names {
                remove_if_present(&staging.join(name))?;
            }
            // Never recursive: a folder still holding anything else stays.
            let _ = std::fs::remove_dir(&staging);
        }
        Ok(links)
    }

    fn remove_shortcut(&mut self, name: &str) -> Result<(), String> {
        match start_menu_programs_folder() {
            Some(programs) => remove_if_present(&programs.join(name)),
            None => Ok(()),
        }
    }

    fn recycle(&mut self, folder: DataFolder) -> Result<(), PathBuf> {
        let [local, roaming] = data_folders();
        let Some(path) = (match folder {
            DataFolder::Local => local,
            DataFolder::Roaming => roaming,
        }) else {
            return Ok(());
        };
        // A data folder that is a link is never followed into, nor sent.
        if std::fs::symlink_metadata(&path).is_ok_and(|metadata| is_link(&metadata)) {
            return Err(path);
        }
        match recycle_folder(&path) {
            Recycling::Absent | Recycling::Recycled => Ok(()),
            Recycling::Refused => Err(path),
        }
    }

    fn remove_record(&mut self) -> Result<(), String> {
        remove_if_present(&self.folder.join(INSTALL_RECORD_FILE_NAME))
    }

    fn remove_apps_entry(&mut self) -> Result<(), String> {
        remove_apps_entry(APPS_ENTRY_KEY).map_err(|error| error.to_string())
    }

    fn move_own_program_aside(&mut self) {
        // A running program can be renamed though not deleted; Windows'
        // temp cleanup removes the copy later.
        let aside = std::env::temp_dir().join(format!("hexway-uninstall-{}.exe", std::process::id()));
        if std::fs::rename(&self.own_program, aside).is_err() {
            // `%TEMP%` on another volume: the folder stays with it, under a
            // name no later install writes.
            let _ = std::fs::rename(&self.own_program, self.folder.join(LEFT_BEHIND_NAME));
        }
    }

    fn remove_install_folder(&mut self) -> Option<PathBuf> {
        if std::fs::symlink_metadata(&self.folder).is_ok_and(|metadata| is_link(&metadata)) {
            return Some(self.folder.clone());
        }
        match std::fs::remove_dir(&self.folder) {
            Err(error) if error.kind() != ErrorKind::NotFound => Some(self.folder.clone()),
            _ => None,
        }
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{SystemHands, with_known};
    use crate::app::uninstall::scratch_harness::ScratchFolder;
    use crate::app::uninstall::steps::UninstallHands;

    #[test]
    fn the_known_names_come_first_and_a_listed_name_is_never_repeated() {
        let listed = ["HEXWAY.EXE", "hexway-setup.exe", "hexway-setup.exe"].map(str::to_owned);
        assert_eq!(with_known("hexway.exe", listed), ["hexway.exe", "hexway-setup.exe"]);
    }

    #[test]
    fn files_go_once_and_again_without_failing_and_a_folder_with_the_person_s_file_stays() {
        let scratch = ScratchFolder::new("files");
        let folder = scratch.path.join("Hexway");
        std::fs::create_dir_all(folder.join(".previous")).expect("scratch");
        for name in ["hexway.exe", "install.ini", ".previous/hexway.exe"] {
            std::fs::write(folder.join(name), b"x").expect("written");
        }
        std::fs::write(folder.join("notes.txt"), b"mine").expect("written");
        let mut hands = SystemHands::new(folder.clone(), folder.join("not-running.exe"));
        let names = vec!["hexway.exe".to_owned()];
        for _ in 0..2 {
            hands.remove_program_file("hexway.exe").expect("removed");
            assert_eq!(hands.remove_staged_copies(&names), Ok(Vec::new()));
            hands.remove_record().expect("record removed");
        }
        assert!(!folder.join("hexway.exe").exists() && !folder.join("install.ini").exists());
        assert!(!folder.join(".previous").exists(), "the emptied staging folder goes");
        assert_eq!(hands.remove_install_folder(), Some(folder.clone()), "never a recursive delete");
        assert!(folder.join("notes.txt").exists());
        std::fs::remove_file(folder.join("notes.txt")).expect("removed");
        assert_eq!(hands.remove_install_folder(), None);
        assert_eq!(hands.remove_install_folder(), None, "a folder already gone is removed");
    }

    #[test]
    fn a_staging_junction_is_never_followed_out_of_the_install_folder() {
        let scratch = ScratchFolder::new("junction");
        let folder = scratch.path.join("Hexway");
        let outside = scratch.path.join("Outside");
        std::fs::create_dir_all(&folder).expect("scratch");
        std::fs::create_dir_all(&outside).expect("scratch");
        std::fs::write(outside.join("hexway.exe"), b"not ours").expect("written");
        let incoming = folder.join(".incoming");
        scratch.junction(&incoming, &outside);
        let mut hands = SystemHands::new(folder.clone(), folder.join("not-running.exe"));
        let names = vec!["hexway.exe".to_owned()];
        assert_eq!(hands.remove_staged_copies(&names), Ok(vec![incoming.clone()]), "left and named");
        assert!(outside.join("hexway.exe").exists(), "nothing outside the install folder goes");
        assert!(incoming.exists(), "the junction itself stays");
        let linked = scratch.path.join("Linked");
        scratch.junction(&linked, &folder);
        let mut through_link = SystemHands::new(linked.clone(), linked.join("not-running.exe"));
        let left = through_link.remove_install_folder();
        assert_eq!(left, Some(linked.clone()), "an install folder that is a link stays");
        assert!(folder.exists());
    }
}
