//! What Setup finds before its first page: what is installed in the folder
//! (the program's own version resource first, the record's when there is no
//! program, and whether the record's SHA-256 names another build than the
//! one carried), the shortcuts the record lists, whether an install was left
//! half done or its new version never started, the modules carried and whether each is installed, the running
//! Hexways (where they run from, whether one holds the taskbar, what it is
//! busy with) and modules' programs, Start with Windows, the room on the
//! drive, whether settings from before are there, and whether Setup runs
//! elevated. Read quickly, on the UI thread, again for each folder the
//! person picks, the running Hexways again when the run begins; nothing
//! here changes anything.

// -- Std Imports --
use std::path::{Path, PathBuf};

// -- Crate Imports --
use super::folder_rules::FolderPlaces;
use super::module_evidence::used_here;
use super::module_run::{is_installed, left_halfway};
use super::payload::{CarriedModule, PayloadProgram, carried_modules, download_page};
use super::way_back::WayBack;
use super::versions::{dotted, flow_over, is_other_build, version_numbers};
use crate::app::busy_marks::BusyMarks;
use crate::app::install_folder::{resolved_plan, same_path_text};
use crate::config::{
    HEXWAY_PROGRAM, INSTALL_RECORD_FILE_NAME, InstallRecord, InstallRecordRead, Module, VersionChange,
    default_settings_paths, hexboard_store_path, history_left, load_install_record,
};
use crate::app::start_with_windows::SignInReadings;
use crate::platform::{free_space, program_version, running_hexways, runs_elevated};
use crate::ui::{InstallerFacts, InstallerFlow, InstallerPage, ModuleOffer};

/// The folders a setup stages files in, inside the install folder.
pub(super) const INCOMING: &str = ".incoming";
pub(super) const PREVIOUS: &str = ".previous";
/// Where a run keeps what it replaces while `PREVIOUS` holds a version that
/// can still be put back.
pub(super) const REPLACED: &str = ".replaced";

/// What Setup found, and what it shows of it.
#[derive(Clone, Debug)]
pub(super) struct SetupFacts {
    pub(super) shown: InstallerFacts,
    pub(super) flow: InstallerFlow,
    pub(super) version_change: Option<VersionChange>,
    pub(super) folder: PathBuf,
    /// Setup's own default folder, and the places a folder is checked
    /// against, found once.
    pub(super) default_folder: PathBuf,
    pub(super) places: FolderPlaces,
    /// The record as read, when there is one.
    pub(super) record: Option<InstallRecord>,
    /// The programs of the Hexways running now, to open again when a run
    /// stops after they quit.
    pub(super) running_programs: Vec<PathBuf>,
    /// The modules' programs running now, which quit for the run and are
    /// not opened again.
    pub(super) running_modules: Vec<PathBuf>,
    /// Start with Windows' entries, read once, whatever folder is shown.
    pub(super) sign_in: SignInReadings,
    pub(super) settings_found: bool,
    /// The version from before the last update, kept because the new one has
    /// not proved itself since.
    pub(super) way_back: Option<WayBack>,
}

impl SetupFacts {
    /// The page Setup opens on for these facts.
    pub(super) fn first_page(&self) -> InstallerPage {
        let offered = self.way_back.is_some() && !self.shown.elevated;
        if offered { InstallerPage::WayBack } else { InstallerPage::First }
    }
}

/// Where an install may go: the default folder and the places a folder is
/// checked against.
#[derive(Clone, Debug)]
pub(super) struct SetupPlaces {
    pub(super) default_folder: PathBuf,
    pub(super) places: FolderPlaces,
}

impl SetupPlaces {
    /// The default folder as the file system resolves it, so the record, the
    /// Installed apps entry and the shortcuts name the place the trust rule
    /// later finds, even with the profile behind a link.
    pub(super) fn new(default_folder: &Path, places: FolderPlaces) -> SetupPlaces {
        let default_folder = resolved_plan(default_folder).unwrap_or_else(|| default_folder.to_path_buf());
        SetupPlaces { default_folder, places }
    }
}

/// Find what Setup needs, for `payload` going into `folder`, Start with
/// Windows' entries read as `sign_in`.
pub(super) fn gather(
    payload: &PayloadProgram,
    folder: PathBuf,
    setting: &SetupPlaces,
    sign_in: &SignInReadings,
) -> SetupFacts {
    let program = folder.join(HEXWAY_PROGRAM);
    let record = match load_install_record(&folder.join(INSTALL_RECORD_FILE_NAME)) {
        InstallRecordRead::Here { record, .. } => Some(record),
        InstallRecordRead::Absent | InstallRecordRead::Unreadable(_) => None,
    };
    let installed = program_version(&program)
        .map(dotted)
        .or_else(|| record.as_ref().map(|record| record.version.clone()).filter(|version| !version.is_empty()));
    let hexway = record.as_ref().and_then(|record| record.programs.iter().find(|program| program.token == "hexway"));
    let other_build = is_other_build(hexway.map(|program| program.sha256.as_str()), payload.sha256);
    let (flow, version_change) = flow_over(payload.version, installed.as_deref(), other_build);
    let way_back = WayBack::offered(&folder, record.as_ref());
    let unfinished = record.as_ref().is_some_and(InstallRecord::interrupted)
        || [INCOMING, REPLACED].iter().any(|staging| folder.join(staging).exists())
        || way_back.is_none() && folder.join(PREVIOUS).exists();
    let run_other = sign_in.starts_other(&program);
    let settings_found = default_settings_paths().is_some_and(|paths| paths.settings_file.exists());
    let shown = InstallerFacts {
        version: payload.version.to_owned(),
        other_build: other_build && installed.as_deref().is_some_and(|installed| {
            version_numbers(installed) == version_numbers(payload.version)
        }),
        installed,
        folder: folder.display().to_string(),
        folder_default: same_path_text(&folder, &setting.default_folder),
        start_menu_recorded: hexway.is_some_and(|program| !program.shortcuts.is_empty()),
        desktop_recorded: hexway.is_some_and(|program| program.desktop.is_some()),
        size: payload.bytes.len() as u64,
        drive: drive_of(&folder),
        elevated: runs_elevated(),
        unfinished,
        updates_answer: record.as_ref().and_then(|record| record.look_for_updates),
        way_back: way_back.as_ref().map(|kept| kept.record.version.clone()),
        run_other,
        download_page: download_page().is_some(),
        history_there: hexboard_store_path().is_some_and(|store| history_left(&store)),
        modules: offers(carried_modules(), record.as_ref(), used_here),
        ..InstallerFacts::default()
    };
    let mut facts = SetupFacts {
        shown,
        flow,
        version_change,
        folder,
        default_folder: setting.default_folder.clone(),
        places: setting.places.clone(),
        record,
        running_programs: Vec::new(),
        running_modules: Vec::new(),
        sign_in: sign_in.clone(),
        settings_found: settings_found && flow == InstallerFlow::Install,
        way_back,
    };
    read_running(&mut facts);
    check_space(&mut facts.shown, &facts.folder);
    facts
}

/// The modules of `carried` as the modules page shows them, in its order: each
/// installed or asked again as `record` lists it, offered when it says so, and
/// used here when `used` finds a file of its own.
fn offers(carried: Vec<CarriedModule>, record: Option<&InstallRecord>, used: fn(Module) -> bool) -> Vec<ModuleOffer> {
    let offer = |(module, program): CarriedModule| ModuleOffer {
        token: module.token,
        name: module.name,
        size: program.map(|program| program.bytes.len() as u64),
        installed: is_installed(record, module),
        offered: record.is_some_and(|record| record.modules_offered.iter().any(|token| token == module.token)),
        asks_again: left_halfway(record, module),
        used_here: used(module.module),
    };
    carried.into_iter().map(offer).collect()
}

/// Read the running Hexways into `facts`: where they run from, whether one
/// holds the taskbar, what they are busy with. Again when the run begins,
/// so a Hexway started since the first page counts.
pub(super) fn read_running(facts: &mut SetupFacts) {
    let running = running_hexways();
    let programs = |hexway: bool| {
        running.iter().filter(move |program| program.is_hexway() == hexway).filter_map(|program| program.program())
    };
    facts.running_programs = programs(true).collect();
    facts.running_modules = programs(false).collect();
    let marks = running
        .iter()
        .fold(BusyMarks::default(), |marks, hexway| marks.joined(BusyMarks::from_bits(hexway.busy_marks())));
    let shown = &mut facts.shown;
    shown.running = running.iter().any(|program| program.is_hexway());
    shown.holding = marks.holds_taskbar;
    shown.busy = marks.busy();
    shown.bluetooth_guard = marks.bluetooth;
    shown.other_folder = facts
        .running_programs
        .iter()
        .filter_map(|running| running.parent())
        .find(|parent| !same_folder(parent, &facts.folder))
        .map(|parent| parent.display().to_string());
}

/// What a Setup that carries nothing whole shows: only that, and where to
/// download it again.
pub(super) fn damaged(setting: &SetupPlaces) -> SetupFacts {
    SetupFacts {
        shown: InstallerFacts { download_page: download_page().is_some(), ..InstallerFacts::default() },
        flow: InstallerFlow::Install,
        version_change: None,
        folder: setting.default_folder.clone(),
        default_folder: setting.default_folder.clone(),
        places: setting.places.clone(),
        record: None,
        running_programs: Vec::new(),
        running_modules: Vec::new(),
        sign_in: SignInReadings::default(),
        settings_found: false,
        way_back: None,
    }
}

/// Read the room on the install's drive again into `shown`.
pub(super) fn check_space(shown: &mut InstallerFacts, folder: &Path) {
    shown.free = free_space(folder);
    // The new program is staged beside the installed one, which frees its
    // room only after the swap.
    shown.space_short = shown.free.is_some_and(|free| free < shown.size);
}

/// Whether two folders are one, as the file system names them.
fn same_folder(first: &Path, second: &Path) -> bool {
    let resolved = |path: &Path| {
        std::fs::canonicalize(path).map_or_else(|_| path.to_string_lossy().to_lowercase(), |path| path.to_string_lossy().to_lowercase())
    };
    resolved(first) == resolved(second)
}

/// The drive `folder` is on, as the page names it: `C:\`.
fn drive_of(folder: &Path) -> String {
    folder
        .components()
        .next()
        .map(|component| format!("{}\\", component.as_os_str().to_string_lossy()))
        .unwrap_or_default()
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{SetupPlaces, drive_of, gather, offers, same_folder};
    use crate::app::install_folder::{resolved_folder, trusted_record_against};
    use crate::app::installer::folder_rules::FolderPlaces;
    use crate::app::installer::payload::{PayloadProgram, modules_in};
    use crate::app::start_with_windows::{SignInReadings, run_command};
    use crate::app::uninstall::scratch_harness::ScratchFolder;
    use crate::config::{InstallRecord, Module, ProgramRecord};
    use crate::platform::program_command;
    use std::path::Path;

    #[test]
    fn a_default_folder_behind_a_link_is_named_where_it_really_is_and_trusted_there() {
        let scratch = ScratchFolder::new("facts_default");
        let real = scratch.path.join("Real");
        std::fs::create_dir_all(real.join("Programs")).expect("scratch");
        let linked = scratch.path.join("Profile");
        scratch.junction(&linked, &real);
        let written = linked.join("Programs").join("Hexway");
        let setting = SetupPlaces::new(&written, FolderPlaces::default());
        let resolved = resolved_folder(&real).expect("real").join("Programs").join("Hexway");
        assert_eq!(setting.default_folder, resolved, "the record and the Apps entry name this");
        std::fs::create_dir_all(&resolved).expect("installed");
        let record = format!("[install]\r\nfolder = {}\r\nversion = 1.0.0\r\n", setting.default_folder.display());
        std::fs::write(resolved.join("install.ini"), record).expect("record");
        assert!(trusted_record_against(&written, Some(&written)).is_some(), "found through the link");
        assert!(trusted_record_against(&resolved, Some(&written)).is_some(), "and where it really is");
    }

    #[test]
    fn only_an_entry_turned_on_that_starts_another_copy_is_pointed_here() {
        let scratch = ScratchFolder::new("facts_run_other");
        let folder = scratch.path.join("Hexway");
        let program = folder.join("hexway.exe");
        let setting = SetupPlaces { default_folder: folder.clone(), places: FolderPlaces::default() };
        let payload = PayloadProgram { name: "hexway.exe", bytes: b"", sha256: "", version: "1.0.0" };
        let run_other = |run: String, run_turned_off: bool| {
            let found = SignInReadings { run: Some(run), run_turned_off, ..SignInReadings::default() };
            gather(&payload, folder.clone(), &setting, &found).shown.run_other
        };
        assert!(!run_other(run_command(&program), false), "on and starting this program: not pointed again");
        assert!(!run_other(program_command(&program), false), "the same without the sign-in argument");
        let other = r#""D:\Old\Hexway\hexway.exe""#.to_owned();
        assert!(run_other(other.clone(), false), "another copy's: pointed here");
        assert!(!run_other(other, true), "turned off: left as it is");
    }

    #[test]
    fn the_page_offers_each_module_with_its_own_program_as_the_record_and_its_files_say() {
        let program = |name| PayloadProgram { name, bytes: b"abc", sha256: "", version: "1.4.0" };
        let names = ["hexway.exe", "hexpick.exe", "hexsnap.exe", "hexspan.exe"];
        let payload: &'static [PayloadProgram] = Box::leak(Box::new(names.map(program)));
        let shown = |record: Option<&InstallRecord>| -> Vec<_> {
            let rows = offers(modules_in(payload), record, |module| module == Module::Hexsnap);
            rows.iter().map(|row| (row.token, row.size, row.installed, row.offered, row.used_here)).collect()
        };
        let none = [("hexpick", Some(3), false, false, false), ("hexsnap", Some(3), false, false, true), ("hexspan", Some(3), false, false, false), ("hexboard", None, false, false, false)];
        assert_eq!(shown(None), none, "Hexboard has a row, and no size of its own");
        let hexpick = ProgramRecord { token: "hexpick".to_owned(), ..ProgramRecord::default() };
        let mut record = InstallRecord { programs: vec![hexpick], ..InstallRecord::default() };
        assert_eq!(shown(Some(&record))[0], ("hexpick", Some(3), true, false, false), "an older Setup offered nothing");
        record.modules_offered = vec!["hexspan".to_owned()];
        assert_eq!(shown(Some(&record))[2], ("hexspan", Some(3), false, true, false), "offered, and left out");
        // Of an install that stopped halfway, Hexboard alone is asked again.
        record.programs.push(ProgramRecord { token: "hexboard".to_owned(), ..ProgramRecord::default() });
        let asked = |record: &InstallRecord| -> Vec<_> {
            let rows = offers(modules_in(payload), Some(record), |_| false);
            rows.iter().map(|row| (row.installed, row.asks_again)).collect()
        };
        let none = (false, false);
        assert_eq!(asked(&record), [(true, false), none, none, (true, false)]);
        record.installing = Some("1.4.0".to_owned());
        assert_eq!(asked(&record), [(true, false), none, none, (false, true)]);
    }

    #[test]
    fn the_drive_is_named_as_the_page_writes_it() {
        assert_eq!(drive_of(Path::new(r"C:\Users\Me\AppData\Local\Programs\Hexway")), r"C:\");
        assert_eq!(drive_of(Path::new(r"D:\Hexway")), r"D:\");
    }

    #[test]
    fn a_folder_is_the_same_in_any_case_and_another_is_not() {
        let temp = std::env::temp_dir();
        let upper = Path::new(&temp.to_string_lossy().to_uppercase()).to_path_buf();
        assert!(same_folder(&temp, &upper));
        assert!(!same_folder(&temp, &temp.join("elsewhere")));
    }
}
