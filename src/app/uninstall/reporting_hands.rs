//! The uninstall's hands as the window's worker runs them: each step that
//! begins a stage of the progress line says so, and wakes the window, before
//! it acts; the steps themselves are the hands' own.

// -- Std Imports --
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

// -- Crate Imports --
use super::steps::{
    DataFolder, FolderEnd, LinkPlace, ProgramNames, SignInStart, UninstallHands, UninstallReport,
};
use crate::app::quit_programs::ProgramsQuit;
use crate::app::takeover::Settled;
use crate::platform::{WorkerMessage, WorkerPoster};
use crate::ui::ProgressStep;

/// What the worker shares with the window: the stage under way, then the
/// report.
#[derive(Default)]
pub(super) struct UninstallWork {
    pub(super) step: Option<ProgressStep>,
    pub(super) report: Option<UninstallReport>,
}

/// Lock `work`, whatever a panicking holder left.
pub(super) fn work_of(work: &Mutex<UninstallWork>) -> std::sync::MutexGuard<'_, UninstallWork> {
    work.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// `hands`, saying each stage into `work` as it begins.
pub(super) struct ReportingHands<H> {
    pub(super) hands: H,
    pub(super) work: Arc<Mutex<UninstallWork>>,
    pub(super) poster: WorkerPoster,
}

impl<H> ReportingHands<H> {
    /// Say that `step` begins, and wake the window.
    fn reach(&self, step: ProgressStep) {
        work_of(&self.work).step = Some(step);
        let _ = self.poster.post(WorkerMessage { code: 0, payload: 0 });
    }
}

impl<H: UninstallHands> UninstallHands for ReportingHands<H> {
    fn read_names(&mut self) -> ProgramNames {
        self.hands.read_names()
    }

    fn quit_running_hexways(&mut self) -> ProgramsQuit {
        self.reach(ProgressStep::Close);
        self.hands.quit_running_hexways()
    }

    fn settle_taskbar(&mut self) -> Option<Settled> {
        self.reach(ProgressStep::TaskbarBack);
        self.hands.settle_taskbar()
    }

    fn settle_taskbar_once(&mut self) -> Option<Settled> {
        self.hands.settle_taskbar_once()
    }

    fn clear_kept_takeover(&mut self) -> Result<(), String> {
        self.reach(ProgressStep::Remove);
        self.hands.clear_kept_takeover()
    }

    fn remove_sign_in_start(&mut self) -> Result<SignInStart, String> {
        self.hands.remove_sign_in_start()
    }

    fn forget_recording(&mut self) -> Result<(), String> {
        self.hands.forget_recording()
    }

    fn own_program(&self) -> String {
        self.hands.own_program()
    }

    fn remove_program_file(&mut self, name: &str) -> Result<(), String> {
        self.hands.remove_program_file(name)
    }

    fn remove_staged_copies(&mut self, names: &[String]) -> Result<Vec<PathBuf>, String> {
        self.hands.remove_staged_copies(names)
    }

    fn clear_update(&mut self) {
        self.hands.clear_update();
    }

    fn remove_shortcut(&mut self, place: LinkPlace, name: &str) -> Result<(), String> {
        self.hands.remove_shortcut(place, name)
    }

    fn recycle(&mut self, folder: DataFolder, product: &str) -> Result<(), PathBuf> {
        self.reach(ProgressStep::Recycle);
        self.hands.recycle(folder, product)
    }

    fn remove_record(&mut self) -> Result<(), String> {
        self.hands.remove_record()
    }

    fn remove_apps_entry(&mut self) -> Result<(), String> {
        self.hands.remove_apps_entry()
    }

    fn restore_apps_entry(&mut self) -> Result<(), String> {
        self.hands.restore_apps_entry()
    }

    fn move_own_program_aside(&mut self) {
        self.hands.move_own_program_aside();
    }

    fn remove_install_folder(&mut self) -> FolderEnd {
        self.hands.remove_install_folder()
    }
}
