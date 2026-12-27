//! The uninstall's order on hands that only record: nothing changes before
//! every Hexway quit and the taskbar is back, the kept takeover is cleared
//! before any file goes, the running uninstaller is never removed but moved
//! aside last, the data folders go to the Recycle Bin only when asked, a refused
//! one stays and is named, and a failure stops with the record and the entry there.

// -- Std Imports --
use std::path::PathBuf;

// -- Crate Imports --
use super::steps::{
    DataFolder, FolderEnd, LinkPlace, ProgramNames, SettingsLeft, SignInStart, UninstallChoice, UninstallHands,
    UninstallStep, UninstallStop, run_steps,
};
use super::taskbar_stops::TaskbarNotBack;
use crate::app::quit_programs::ProgramsQuit;
use crate::app::takeover::Settled;
use crate::ui::Busy::UnsavedEdit;

/// Hands that record each step and answer as told.
pub(super) struct Recorder {
    pub(super) steps: Vec<String>,
    pub(super) quits: ProgramsQuit,
    pub(super) links: Vec<PathBuf>,
    pub(super) settled: Option<Settled>,
    pub(super) sign_in: SignInStart,
    pub(super) refuses: Vec<DataFolder>,
    pub(super) fails_on: Option<&'static str>,
    pub(super) folder_end: FolderEnd,
}

impl Default for Recorder {
    fn default() -> Recorder {
        Recorder {
            steps: Vec::new(),
            quits: ProgramsQuit::Ended,
            links: Vec::new(),
            settled: Some(Settled::Restored { checked: true }),
            sign_in: SignInStart::Removed,
            refuses: Vec::new(),
            fails_on: None,
            folder_end: FolderEnd::Gone,
        }
    }
}

impl Recorder {
    fn did(&mut self, step: String) -> Result<(), String> {
        let failed = self.fails_on.is_some_and(|failing| step.starts_with(failing));
        self.steps.push(step);
        if failed { Err("refused".to_owned()) } else { Ok(()) }
    }
}

impl UninstallHands for Recorder {
    fn read_names(&mut self) -> ProgramNames {
        self.steps.push("read the record".to_owned());
        ProgramNames {
            files: vec!["hexway.exe".to_owned(), "hexway-setup.exe".to_owned()],
            shortcuts: vec![(LinkPlace::StartMenu, "Hexway.lnk".to_owned()), (LinkPlace::Desktop, "Hexway.lnk".to_owned())],
            refused: vec![r"..\escape.exe".to_owned()],
        }
    }

    fn quit_running_hexways(&mut self) -> ProgramsQuit {
        self.steps.push("quit".to_owned());
        self.quits
    }

    fn settle_taskbar(&mut self) -> Option<Settled> {
        self.steps.push("settle".to_owned());
        self.settled
    }

    fn settle_taskbar_once(&mut self) -> Option<Settled> {
        self.steps.push("settle once".to_owned());
        self.settled
    }

    fn clear_kept_takeover(&mut self) -> Result<(), String> {
        self.did("clear the takeover".to_owned())
    }

    fn remove_sign_in_start(&mut self) -> Result<SignInStart, String> {
        self.did("sign-in".to_owned()).map(|()| self.sign_in.clone())
    }

    fn forget_recording(&mut self) -> Result<(), String> {
        self.did("forget recording".to_owned())
    }

    fn own_program(&self) -> String {
        "HEXWAY.EXE".to_owned()
    }

    fn remove_program_file(&mut self, name: &str) -> Result<(), String> {
        self.did(format!("file {name}"))
    }

    fn remove_staged_copies(&mut self, names: &[String]) -> Result<Vec<PathBuf>, String> {
        self.did(format!("staged {}", names.join(" "))).map(|()| self.links.clone())
    }
    fn clear_update(&mut self) { self.steps.push("update".to_owned()) }

    fn remove_shortcut(&mut self, place: LinkPlace, name: &str) -> Result<(), String> {
        self.did(format!("shortcut {place:?} {name}"))
    }

    fn recycle(&mut self, folder: DataFolder, product: &str) -> Result<(), PathBuf> {
        self.steps.push(format!("recycle {folder:?} {product}"));
        let refused = self.refuses.contains(&folder) && product == "Hexway";
        if refused { Err(PathBuf::from(format!("{folder:?}"))) } else { Ok(()) }
    }

    fn remove_record(&mut self) -> Result<(), String> {
        self.did("record".to_owned())
    }

    fn remove_apps_entry(&mut self) -> Result<(), String> {
        self.did("apps entry".to_owned())
    }

    fn restore_apps_entry(&mut self) -> Result<(), String> {
        self.did("entry back".to_owned())
    }

    fn move_own_program_aside(&mut self) {
        self.steps.push("move aside".to_owned());
    }

    fn remove_install_folder(&mut self) -> FolderEnd {
        self.steps.push("folder".to_owned());
        self.folder_end.clone()
    }
}

pub(super) const KEPT_ORDER: [&str; 15] = [
    "read the record",
    "quit",
    "settle",
    "clear the takeover",
    "sign-in",
    "forget recording",
    "file hexway-setup.exe",
    "staged hexway.exe hexway-setup.exe", "update",
    "shortcut StartMenu Hexway.lnk",
    "shortcut Desktop Hexway.lnk",
    "apps entry",
    "record",
    "move aside", "folder",
];

#[test]
fn keeping_the_settings_runs_every_step_in_order_and_never_removes_the_running_program() {
    let mut hands = Recorder::default();
    let report = run_steps(&mut hands, UninstallChoice::KeepSettings, TaskbarNotBack::Stops);
    assert_eq!(hands.steps, KEPT_ORDER);
    assert_eq!(report.stopped, None);
    assert_eq!(report.settings, SettingsLeft::Kept);
    assert_eq!(report.refused_names, [r"..\escape.exe"], "a refused name is reported, never acted on");
}

#[test]
fn removing_the_settings_recycles_local_then_roaming_after_the_programs_and_before_the_record() {
    let mut hands = Recorder::default();
    let report = run_steps(&mut hands, UninstallChoice::RemoveSettings, TaskbarNotBack::Stops);
    let mut expected: Vec<&str> = KEPT_ORDER.to_vec();
    expected.splice(11..11, TEN_FOLDERS);
    assert_eq!(hands.steps, expected);
    assert_eq!(report.settings, SettingsLeft::Recycled);
}

#[test]
fn a_folder_the_recycle_bin_refuses_stays_named_and_the_rest_goes_on() {
    let mut hands = Recorder { refuses: vec![DataFolder::Roaming], ..Recorder::default() };
    let report = run_steps(&mut hands, UninstallChoice::RemoveSettings, TaskbarNotBack::Stops);
    assert_eq!(report.settings, SettingsLeft::NotRecycled(vec![PathBuf::from("Roaming")]));
    assert_eq!(report.stopped, None);
    assert_eq!(hands.steps.last().map(String::as_str), Some("folder"));
}

/// The data folders Remove my settings sends, in order: Hexway's, then each
/// module's.
const TEN_FOLDERS: [&str; 10] = [
    "recycle Local Hexway",
    "recycle Roaming Hexway",
    "recycle Local Hexpick",
    "recycle Roaming Hexpick",
    "recycle Local Hexsnap",
    "recycle Roaming Hexsnap",
    "recycle Local Hexspan",
    "recycle Roaming Hexspan",
    "recycle Local Hexboard",
    "recycle Roaming Hexboard",
];

#[test]
fn removing_the_settings_sends_each_module_s_two_folders_too_and_keeping_them_sends_none() {
    let mut hands = Recorder::default();
    run_steps(&mut hands, UninstallChoice::RemoveSettings, TaskbarNotBack::Stops);
    let recycled: Vec<&str> = hands.steps.iter().filter(|step| step.starts_with("recycle")).map(String::as_str).collect();
    assert_eq!(recycled, TEN_FOLDERS);
    let mut kept = Recorder::default();
    run_steps(&mut kept, UninstallChoice::KeepSettings, TaskbarNotBack::Stops);
    assert!(!kept.steps.iter().any(|step| step.starts_with("recycle")));
}

#[test]
fn a_hexway_that_will_not_quit_or_a_taskbar_not_free_yet_changes_nothing() {
    for (quits, stop, steps) in [
        (ProgramsQuit::StillRunning, UninstallStop::HexwayRunning, &["read the record", "quit", "settle once"][..]),
        (ProgramsQuit::Unwatched, UninstallStop::HexwayUnwatched, &["read the record", "quit"][..]),
        (ProgramsQuit::Busy(UnsavedEdit), UninstallStop::Unsaved(UnsavedEdit), &["read the record", "quit", "settle once"][..]),
    ] {
        let mut running = Recorder { quits, ..Recorder::default() };
        let report = run_steps(&mut running, UninstallChoice::RemoveSettings, TaskbarNotBack::Stops);
        assert_eq!(report.stopped, Some(stop));
        assert_eq!(running.steps, steps, "one not asked keeps its taskbar");
    }
    for (settled, stop) in [
        (Settled::HolderRuns, UninstallStop::HolderRuns),
        (Settled::LockHeld, UninstallStop::TaskbarBusy),
        (Settled::Restored { checked: false }, UninstallStop::TaskbarUnchecked),
    ] {
        let mut holder = Recorder { settled: Some(settled), ..Recorder::default() };
        let report = run_steps(&mut holder, UninstallChoice::RemoveSettings, TaskbarNotBack::Stops);
        assert_eq!(report.stopped, Some(stop));
        assert_eq!(holder.steps, ["read the record", "quit", "settle"]);
    }
}

#[test]
fn a_sign_in_start_naming_another_program_is_left_and_said() {
    let other = r#""F:\Dev\hexway\target\release\hexway.exe""#.to_owned();
    let mut hands = Recorder { sign_in: SignInStart::Another(other.clone()), ..Recorder::default() };
    let report = run_steps(&mut hands, UninstallChoice::KeepSettings, TaskbarNotBack::Stops);
    assert_eq!(report.other_sign_in, Some(other));
    assert_eq!(report.stopped, None);
}

#[test]
fn a_sign_in_task_that_cannot_be_checked_is_said_and_the_uninstall_goes_on() {
    let unchecked = SignInStart::Unchecked { reason: "refused".to_owned(), other: None };
    let mut hands = Recorder { sign_in: unchecked, ..Recorder::default() };
    let report = run_steps(&mut hands, UninstallChoice::KeepSettings, TaskbarNotBack::Stops);
    assert_eq!((report.stopped, report.sign_in_unchecked.as_deref()), (None, Some("refused")));
    assert_eq!(hands.steps, KEPT_ORDER, "every step still runs");
}

#[test]
fn a_failure_leaves_the_record_and_the_apps_entry_so_it_can_run_again() {
    for (failing, step) in [
        ("clear the takeover", UninstallStep::ClearTakeover),
        ("sign-in", UninstallStep::SignInStart),
        ("file", UninstallStep::ProgramFiles),
        ("staged", UninstallStep::ProgramFiles),
        ("shortcut", UninstallStep::Shortcut),
        ("apps entry", UninstallStep::AppsEntry),
        ("record", UninstallStep::Record),
    ] {
        let mut hands = Recorder { fails_on: Some(failing), ..Recorder::default() };
        let report = run_steps(&mut hands, UninstallChoice::KeepSettings, TaskbarNotBack::Stops);
        assert_eq!(report.stopped, Some(UninstallStop::Failed { step, reason: "refused".to_owned() }), "{failing}");
        let did = |step: &str| hands.steps.iter().any(|done| done == step);
        assert_eq!((did("record"), did("entry back")), (failing == "record", failing == "record"), "{failing}: both left");
        assert!(!did("apps entry") || matches!(failing, "apps entry" | "record"), "{failing}");
        assert!(!hands.steps.iter().any(|done| done == "move aside"), "{failing}");
    }
}

#[test]
fn a_taskbar_without_a_record_to_read_or_already_given_back_goes_on() {
    for settled in [None, Some(Settled::Nothing), Some(Settled::ShownOnly), Some(Settled::Foreign)] {
        let mut hands = Recorder { settled, ..Recorder::default() };
        let report = run_steps(&mut hands, UninstallChoice::KeepSettings, TaskbarNotBack::Stops);
        assert_eq!(report.stopped, None, "{settled:?}");
        assert_eq!(report.taskbar, settled);
    }
}

#[test]
fn a_folder_the_finisher_takes_reads_as_scheduled_and_one_that_stays_is_named() {
    let mut finishing = Recorder { folder_end: FolderEnd::Scheduled, ..Recorder::default() };
    let report = run_steps(&mut finishing, UninstallChoice::KeepSettings, TaskbarNotBack::Stops);
    assert!(report.folder_scheduled && report.folder_left.is_none());
    let folder = PathBuf::from(r"D:\Apps\Hexway");
    let mut staying = Recorder { folder_end: FolderEnd::Stays(folder.clone()), ..Recorder::default() };
    let report = run_steps(&mut staying, UninstallChoice::KeepSettings, TaskbarNotBack::Stops);
    assert_eq!((report.folder_scheduled, report.folder_left), (false, Some(folder)));
}

#[test]
fn a_staging_folder_that_is_a_link_is_left_named_and_the_rest_goes_on() {
    let link = PathBuf::from(r"C:\Programs\Hexway\.incoming");
    let mut hands = Recorder { links: vec![link.clone()], ..Recorder::default() };
    let report = run_steps(&mut hands, UninstallChoice::KeepSettings, TaskbarNotBack::Stops);
    assert_eq!(report.links_left, [link]);
    assert_eq!(report.stopped, None);
    assert_eq!(hands.steps, KEPT_ORDER);
}
