//! The uninstall run through its own hands on scratch places, for the
//! installer's tests: a scratch Installed apps key, a scratch state file and
//! scratch shortcut folders. What reaches the running Hexways, the taskbar,
//! Start with Windows, Hexboard's settings, the Recycle Bin and the temp folder is held back by
//! hands wrapped around the real ones, and the settings are always kept.

// -- Std Imports --
use std::path::{Path, PathBuf};

// -- Crate Imports --
use super::steps::{
    DataFolder, FolderEnd, LinkPlace, ProgramNames, SignInStart, UninstallChoice, UninstallHands,
    UninstallReport, run_steps,
};
use super::system_hands::SystemHands;
use super::taskbar_stops::TaskbarNotBack;
use crate::app::quit_programs::ProgramsQuit;
use crate::app::takeover::Settled;
use crate::platform::ComApartment;

/// The uninstall's own hands, with what reaches past the scratch places
/// held back.
struct ScratchHands(SystemHands);

impl UninstallHands for ScratchHands {
    fn read_names(&mut self) -> ProgramNames {
        self.0.read_names()
    }
    fn quit_running_hexways(&mut self) -> ProgramsQuit {
        ProgramsQuit::Ended
    }
    fn settle_taskbar(&mut self) -> Option<Settled> {
        None
    }
    fn settle_taskbar_once(&mut self) -> Option<Settled> {
        None
    }
    fn clear_kept_takeover(&mut self) -> Result<(), String> {
        self.0.clear_kept_takeover()
    }
    fn remove_sign_in_start(&mut self) -> Result<SignInStart, String> {
        Ok(SignInStart::Absent)
    }
    fn forget_recording(&mut self) -> Result<(), String> {
        Ok(())
    }
    fn own_program(&self) -> String {
        self.0.own_program()
    }
    fn remove_program_file(&mut self, name: &str) -> Result<(), String> {
        self.0.remove_program_file(name)
    }
    fn remove_staged_copies(&mut self, names: &[String]) -> Result<Vec<PathBuf>, String> {
        self.0.remove_staged_copies(names)
    }
    // It is this PC's, not the scratch install's.
    fn clear_update(&mut self) {}
    fn remove_shortcut(&mut self, place: LinkPlace, name: &str) -> Result<(), String> {
        self.0.remove_shortcut(place, name)
    }
    fn recycle(&mut self, _folder: DataFolder, _product: &str) -> Result<(), PathBuf> {
        Ok(())
    }
    fn remove_record(&mut self) -> Result<(), String> {
        self.0.remove_record()
    }
    fn remove_apps_entry(&mut self) -> Result<(), String> {
        self.0.remove_apps_entry()
    }
    fn restore_apps_entry(&mut self) -> Result<(), String> {
        self.0.restore_apps_entry()
    }
    fn move_own_program_aside(&mut self) {}
    fn remove_install_folder(&mut self) -> FolderEnd {
        self.0.remove_install_folder()
    }
}

/// Uninstall the install in `folder`, keeping the settings, as an
/// uninstaller at `own_program` outside it would: its Installed apps entry
/// under `apps_entry_key`, its kept takeover in the state file `state_path`,
/// its shortcuts in `link_folders`, the Start menu's then the desktop's.
pub(in crate::app) fn uninstall_on_scratch(
    folder: &Path,
    own_program: &Path,
    apps_entry_key: &str,
    state_path: &Path,
    link_folders: [Option<PathBuf>; 2],
) -> UninstallReport {
    // The shortcuts are read through the shell's link object, in an
    // apartment, as the uninstaller's own run enters one.
    let _apartment = ComApartment::enter_single_threaded();
    let hands = SystemHands::new(folder.to_path_buf(), own_program.to_path_buf())
        .with_link_folders(link_folders)
        .with_places(apps_entry_key, state_path.to_path_buf());
    run_steps(&mut ScratchHands(hands), UninstallChoice::KeepSettings, TaskbarNotBack::Stops)
}
