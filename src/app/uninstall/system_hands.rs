//! The uninstall's hands on this PC. Every path is the install folder, the
//! Start menu's Programs folder, the desktop or a data folder, joined with a
//! bare name the install record or the uninstaller itself holds; nothing is
//! ever removed recursively, and what is already gone counts as removed. A
//! shortcut, Start with Windows' entries and the Installed apps entry go
//! only when they name this install.

// -- Std Imports --
use std::fs::Metadata;
use std::io::ErrorKind;
use std::os::windows::fs::MetadataExt;
use std::path::{Path, PathBuf};

// -- Crate Imports --
use super::finisher::{holds_only_own, leave_install_folder};
use super::install_links::{link_folder, link_names_install, remove_entry_if_ours};
use super::program_names::program_names;
use super::spared_captures::recycle_sparing_captures;
use super::steps::{DataFolder, FolderEnd, LinkPlace, ProgramNames, SignInStart, UninstallHands};
use crate::app::quit_programs::{ProgramsQuit, quit_programs};
use crate::app::start_with_windows::{Removal, SignInHands, SystemSignIn, remove_for_install};
use crate::app::takeover::{BY_UNINSTALL, Settled, settle_record_locked, settle_record_once};
use crate::app::update::clear_update_folder;
use crate::config::{
    HEXBOARD_FILE, HEXSPAN_FILE, HEXWAY_PROGRAM, INSTALL_RECORD_FILE_NAME, InstallRecordRead, MODULE_PROGRAMS, default_state_path,
    forget_consent, load_install_record, load_state, save_shell_off, side_settings_paths,
};
use crate::platform::{
    APPS_ENTRY_KEY, AppsEntrySnapshot, Recycling, data_folders_of, recycle_folder, restore_apps_entry, running_hexways,
};

/// The folders a setup stages files in, inside the install folder.
const STAGING_FOLDERS: [&str; 3] = [".incoming", ".previous", ".replaced"];

/// The products whose folders were once accepted for captures.
const SPARING_FOLDERS: [&str; 2] = [HEXSPAN_FILE.folder, HEXBOARD_FILE.folder];

/// The attribute Windows sets on a link or a junction.
const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x400;

/// The uninstaller's hands over the install in `folder`.
pub(super) struct SystemHands {
    folder: PathBuf,
    own_program: PathBuf,
    /// End the running Hexways rather than ask them to quit: the person
    /// chose it after one would not quit.
    ending: bool,
    /// A copy in `%TEMP%` finishes removing the program and the folder.
    finisher: bool,
    /// Where the Start menu entry and the desktop shortcut live.
    link_folders: [Option<PathBuf>; 2],
    /// The Installed apps entry's key, under the current user's hive.
    apps_entry_key: String,
    /// That entry as it was, once this uninstall removed it.
    apps_entry: Option<AppsEntrySnapshot>,
    /// The state file holding the kept takeover, when Windows names one.
    state_path: Option<PathBuf>,
    /// Hexboard's settings, when Windows names their folder.
    board_settings: Option<PathBuf>,
    /// Start with Windows' entries.
    sign_in: Box<dyn SignInHands + Send>,
}

impl SystemHands {
    /// `own_program` is the running uninstaller, inside `folder`.
    pub(super) fn new(folder: PathBuf, own_program: PathBuf) -> SystemHands {
        let link_folders = [link_folder(LinkPlace::StartMenu), link_folder(LinkPlace::Desktop)];
        let (apps_entry_key, state_path) = (APPS_ENTRY_KEY.to_owned(), default_state_path());
        let board_settings = side_settings_paths(HEXBOARD_FILE).map(|paths| paths.settings_file);
        let (ending, finisher, apps_entry, sign_in) = (false, false, None, Box::new(SystemSignIn));
        SystemHands {
            folder, own_program, ending, finisher, link_folders, apps_entry_key, apps_entry, state_path, board_settings, sign_in,
        }
    }

    /// The same hands over Start with Windows' entries `sign_in`.
    #[cfg(test)]
    pub(super) fn with_sign_in(self, sign_in: Box<dyn SignInHands + Send>) -> SystemHands {
        SystemHands { sign_in, ..self }
    }

    /// The same hands over shortcuts in `link_folders`, the Start menu's
    /// then the desktop's.
    #[cfg(test)]
    pub(super) fn with_link_folders(self, link_folders: [Option<PathBuf>; 2]) -> SystemHands {
        SystemHands { link_folders, ..self }
    }

    /// The same hands over the Installed apps entry at `apps_entry_key` and
    /// the state file at `state_path`.
    #[cfg(test)]
    pub(super) fn with_places(self, apps_entry_key: &str, state_path: PathBuf) -> SystemHands {
        SystemHands { apps_entry_key: apps_entry_key.to_owned(), state_path: Some(state_path), ..self }
    }

    /// The programs a shortcut of this install names: Hexway's in the folder
    /// as resolved, and as this uninstaller was started, and each module's
    /// that has its own.
    pub(super) fn programs(&self) -> Vec<PathBuf> {
        let modules = MODULE_PROGRAMS.iter().filter_map(|module| Some(self.folder.join(module.file?)));
        self.hexway_programs().into_iter().chain(modules).collect()
    }

    /// Hexway's program in the folder as resolved, and as this uninstaller
    /// was started: what Start with Windows names for this install.
    pub(super) fn hexway_programs(&self) -> [PathBuf; 2] {
        [self.folder.join(HEXWAY_PROGRAM), self.own_program.clone()]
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

impl UninstallHands for SystemHands {
    fn read_names(&mut self) -> ProgramNames {
        let (programs, refused) = match load_install_record(&self.folder.join(INSTALL_RECORD_FILE_NAME)) {
            InstallRecordRead::Here { record, refused_names } => (record.programs, refused_names),
            InstallRecordRead::Absent | InstallRecordRead::Unreadable(_) => (Vec::new(), Vec::new()),
        };
        program_names(&programs, refused)
    }

    fn quit_running_hexways(&mut self) -> ProgramsQuit {
        quit_programs(running_hexways, self.ending, std::thread::sleep)
    }

    fn settle_taskbar(&mut self) -> Option<Settled> {
        settle_record_locked(BY_UNINSTALL)
    }

    fn settle_taskbar_once(&mut self) -> Option<Settled> {
        settle_record_once(BY_UNINSTALL)
    }

    fn clear_kept_takeover(&mut self) -> Result<(), String> {
        let Some(path) = &self.state_path else {
            return Ok(());
        };
        if !load_state(Some(path.as_path())).shell.kept {
            return Ok(());
        }
        save_shell_off(path)
    }

    fn remove_sign_in_start(&mut self) -> Result<SignInStart, String> {
        let programs = self.hexway_programs();
        Ok(match remove_for_install(self.sign_in.as_mut(), &programs)? {
            Removal { task_unchecked: Some(reason), other, .. } => SignInStart::Unchecked { reason, other },
            Removal { other: Some(command), .. } => SignInStart::Another(command),
            Removal { removed: true, .. } => SignInStart::Removed,
            Removal { removed: false, .. } => SignInStart::Absent,
        })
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

    fn clear_update(&mut self) {
        if !clear_update_folder() {
            eprintln!("hexway: the update downloaded could not be removed");
        }
    }

    fn remove_shortcut(&mut self, place: LinkPlace, name: &str) -> Result<(), String> {
        let slot = match place {
            LinkPlace::StartMenu => 0,
            LinkPlace::Desktop => 1,
        };
        match self.link_folders[slot].as_ref().map(|folder| folder.join(name)) {
            Some(link) if link_names_install(&link, &self.programs()) => remove_if_present(&link),
            _ => Ok(()),
        }
    }

    fn recycle(&mut self, folder: DataFolder, product: &str) -> Result<(), PathBuf> {
        let [local, roaming] = data_folders_of(product);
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
        let recycling = match SPARING_FOLDERS.contains(&product) {
            true => recycle_sparing_captures(&path, &mut recycle_folder),
            false => recycle_folder(&path),
        };
        match recycling {
            Recycling::Absent | Recycling::Recycled => Ok(()),
            Recycling::Refused => Err(path),
        }
    }

    fn forget_recording(&mut self) -> Result<(), String> {
        self.board_settings.as_deref().map_or(Ok(()), forget_consent)
    }

    fn remove_record(&mut self) -> Result<(), String> {
        remove_if_present(&self.folder.join(INSTALL_RECORD_FILE_NAME))
    }

    fn remove_apps_entry(&mut self) -> Result<(), String> {
        self.apps_entry = remove_entry_if_ours(&self.folder, &self.own_program, &self.apps_entry_key)?;
        Ok(())
    }

    fn restore_apps_entry(&mut self) -> Result<(), String> {
        let Some(before) = self.apps_entry.take() else {
            return Ok(());
        };
        restore_apps_entry(&self.apps_entry_key, &before).map_err(|error| error.to_string())
    }

    fn move_own_program_aside(&mut self) {
        self.finisher = leave_install_folder(&self.own_program, &self.folder);
    }

    fn remove_install_folder(&mut self) -> FolderEnd {
        if std::fs::symlink_metadata(&self.folder).is_ok_and(|metadata| is_link(&metadata)) {
            return FolderEnd::Stays(self.folder.clone());
        }
        match std::fs::remove_dir(&self.folder) {
            Err(error) if error.kind() == ErrorKind::NotFound => FolderEnd::Gone,
            Err(_) if self.finisher && holds_only_own(&self.folder, &self.own_program) => FolderEnd::Scheduled,
            Err(_) => FolderEnd::Stays(self.folder.clone()),
            Ok(()) => FolderEnd::Gone,
        }
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::SystemHands;
    use crate::app::start_with_windows::run_command;
    use crate::app::start_with_windows::sign_in_harness::{FakeEntries, FakeSignIn, task_for};
    use crate::app::uninstall::program_names::program_names;
    use crate::app::uninstall::scratch_harness::ScratchFolder;
    use crate::app::uninstall::steps::{FolderEnd, LinkPlace, SignInStart, UninstallHands};
    use crate::platform::{ComApartment, shortcut_target, write_shortcut};

    #[test]
    fn the_sign_in_task_and_the_run_value_go_only_when_they_name_this_install() {
        let folder = std::path::PathBuf::from(r"C:\Users\Me\AppData\Local\Programs\Hexway");
        let (here, other) = (r"C:\Users\Me\AppData\Local\Programs\Hexway\hexway.exe", r"D:\Old\Hexway\hexway.exe");
        let quoted = |program: &str| Some(format!("\"{program}\""));
        let cases = [
            (Some(here), quoted(here), SignInStart::Removed, (None, None)),
            (Some(here), None, SignInStart::Removed, (None, None)),
            (None, quoted(here), SignInStart::Removed, (None, None)),
            (Some(other), quoted(here), SignInStart::Another(quoted(other).expect("quoted")), (Some(other), None)),
            (Some(here), quoted(other), SignInStart::Another(quoted(other).expect("quoted")), (None, Some(other))),
            (None, None, SignInStart::Absent, (None, None)),
        ];
        for (task, run, said, (task_left, run_left)) in cases {
            let entries = FakeEntries { run, task: task.map(task_for), ..FakeEntries::default() };
            let sign_in = FakeSignIn::with(entries);
            let mut hands = SystemHands::new(folder.clone(), folder.join("hexway.exe")).with_sign_in(Box::new(sign_in.clone()));
            assert_eq!(hands.remove_sign_in_start(), Ok(said), "{task:?}");
            let entries = sign_in.entries();
            assert_eq!(entries.task, task_left.map(task_for), "{task:?}: another copy's task stays");
            assert_eq!(entries.run, run_left.and_then(quoted), "{task:?}: another program's value stays");
        }
        let failing = FakeSignIn::with(FakeEntries { reads_fail: true, ..FakeEntries::default() });
        let mut hands = SystemHands::new(folder.clone(), folder.join("hexway.exe")).with_sign_in(Box::new(failing));
        assert!(hands.remove_sign_in_start().is_err(), "a Run value that cannot be read stops the step");
    }

    #[test]
    fn a_task_naming_only_the_path_the_uninstaller_was_started_by_goes_too() {
        let folder = std::path::PathBuf::from(r"C:\Users\Me\AppData\Local\Programs\Hexway");
        let started = r"D:\Linked\Hexway\hexway.exe";
        let sign_in = FakeSignIn::with(FakeEntries { task: Some(task_for(started)), ..FakeEntries::default() });
        let mut hands = SystemHands::new(folder, started.into()).with_sign_in(Box::new(sign_in.clone()));
        assert_eq!(hands.remove_sign_in_start(), Ok(SignInStart::Removed));
        assert_eq!(sign_in.entries().task, None);
    }

    #[test]
    fn a_task_that_cannot_be_read_is_said_and_the_run_value_naming_this_install_still_goes() {
        let folder = std::path::PathBuf::from(r"C:\Users\Me\AppData\Local\Programs\Hexway");
        let program = folder.join("hexway.exe");
        let run = Some(run_command(&program));
        let sign_in = FakeSignIn::with(FakeEntries { run, task_unreadable: true, ..FakeEntries::default() });
        let mut hands = SystemHands::new(folder, program).with_sign_in(Box::new(sign_in.clone()));
        let said = hands.remove_sign_in_start().expect("goes on");
        assert_eq!(said, SignInStart::Unchecked { reason: "the Task Scheduler refused".to_owned(), other: None });
        assert_eq!(sign_in.entries().run, None);
    }

    #[test]
    fn a_record_that_cannot_go_leaves_hexboard_listed_with_no_yes_from_before() {
        use std::os::windows::fs::OpenOptionsExt;
        let scratch = ScratchFolder::new("uninstall_consent");
        let folder = scratch.path.join("Hexway");
        std::fs::create_dir_all(&folder).expect("scratch");
        std::fs::write(folder.join("install.ini"), b"[program.hexboard]\r\nfiles = hexway.exe\r\n").expect("written");
        let settings = scratch.path.join("settings.ini");
        std::fs::write(&settings, b"[history]\r\ncapture = true\r\nmax_items = 40\r\n").expect("written");
        let mut hands = SystemHands::new(folder.clone(), folder.join("not-running.exe"));
        hands.board_settings = Some(settings.clone());
        hands.forget_recording().expect("off");
        let held = std::fs::OpenOptions::new().read(true).share_mode(1).open(folder.join("install.ini")).expect("held");
        assert!(hands.remove_record().is_err());
        drop(held);
        assert!(folder.join("install.ini").exists());
        assert_eq!(std::fs::read(&settings).expect("kept"), b"[history]\r\ncapture = false\r\nmax_items = 40\r\n");
    }

    #[test]
    fn files_go_once_and_again_without_failing_and_a_folder_with_the_person_s_file_stays() {
        let scratch = ScratchFolder::new("files");
        let folder = scratch.path.join("Hexway");
        std::fs::create_dir_all(folder.join(".previous")).expect("scratch");
        std::fs::create_dir_all(folder.join(".replaced")).expect("scratch");
        for name in ["hexway.exe", "install.ini", ".previous/hexway.exe", ".previous/install.kept.ini", ".replaced/hexway.exe"] {
            std::fs::write(folder.join(name), b"x").expect("written");
        }
        std::fs::write(folder.join("notes.txt"), b"mine").expect("written");
        let mut hands = SystemHands::new(folder.clone(), folder.join("not-running.exe"));
        let names = program_names(&[], Vec::new()).files;
        for _ in 0..2 {
            hands.remove_program_file("hexway.exe").expect("removed");
            assert_eq!(hands.remove_staged_copies(&names), Ok(Vec::new()));
            hands.remove_record().expect("record removed");
        }
        assert!(!folder.join("hexway.exe").exists() && !folder.join("install.ini").exists());
        assert!(!folder.join(".previous").exists() && !folder.join(".replaced").exists(), "the emptied staging folders go");
        assert_eq!(hands.remove_install_folder(), FolderEnd::Stays(folder.clone()), "never a recursive delete");
        assert!(folder.join("notes.txt").exists());
        std::fs::remove_file(folder.join("notes.txt")).expect("removed");
        assert_eq!(hands.remove_install_folder(), FolderEnd::Gone);
        assert_eq!(hands.remove_install_folder(), FolderEnd::Gone, "a folder already gone is removed");
    }

    #[test]
    fn a_folder_holding_only_the_running_uninstaller_goes_with_the_finisher() {
        let scratch = ScratchFolder::new("scheduled");
        let folder = scratch.path.join("Hexway");
        std::fs::create_dir_all(&folder).expect("scratch");
        std::fs::write(folder.join("hexway.exe"), b"own").expect("written");
        let mut hands = SystemHands::new(folder.clone(), folder.join("hexway.exe"));
        assert_eq!(hands.remove_install_folder(), FolderEnd::Stays(folder.clone()), "no finisher: it stays");
        hands.finisher = true;
        assert_eq!(hands.remove_install_folder(), FolderEnd::Scheduled);
        std::fs::write(folder.join("notes.txt"), b"mine").expect("written");
        assert_eq!(hands.remove_install_folder(), FolderEnd::Stays(folder.clone()), "a file of the person's");
    }

    #[test]
    fn a_shortcut_goes_only_when_it_names_this_install_and_the_person_s_own_stays() {
        let _apartment = ComApartment::enter_single_threaded();
        let scratch = ScratchFolder::new("uninstall_links");
        let folder = scratch.path.join("Hexway");
        let (programs, desktop) = (scratch.path.join("Programs"), scratch.path.join("Desktop"));
        for made in [&folder, &programs, &desktop] {
            std::fs::create_dir_all(made).expect("scratch");
        }
        write_shortcut(&programs.join("Hexway.lnk"), &folder.join("hexway.exe"), &folder, "Hexway").expect("ours");
        let mine = scratch.path.join("mine.exe");
        write_shortcut(&desktop.join("Hexway.lnk"), &mine, &scratch.path, "Mine").expect("the person's own");
        let mut hands = SystemHands::new(folder.clone(), folder.join("hexway.exe"))
            .with_link_folders([Some(programs.clone()), Some(desktop.clone())]);
        hands.remove_shortcut(LinkPlace::StartMenu, "Hexway.lnk").expect("removed");
        hands.remove_shortcut(LinkPlace::Desktop, "Hexway.lnk").expect("left");
        assert!(!programs.join("Hexway.lnk").exists(), "Hexway's own goes");
        assert_eq!(shortcut_target(&desktop.join("Hexway.lnk")), Some(mine), "the person's own stays");
        hands.remove_shortcut(LinkPlace::StartMenu, "Hexway.lnk").expect("gone counts as removed");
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
        assert_eq!(left, FolderEnd::Stays(linked.clone()), "an install folder that is a link stays");
        assert!(folder.exists());
    }
}
