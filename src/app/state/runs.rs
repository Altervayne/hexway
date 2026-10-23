//! What `AppState` keeps for running quick commands and routines and for
//! custom pictures: the routine runner and its chip, the trust read from
//! `trust.ini` and the trust given for this session only, what was opened
//! lately, and the Open dialog's state. Launch history is Hexway's own, in
//! memory: it ranks what was opened lately first and is never written.

// -- Std Imports --
use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Instant;

// -- Crate Imports --
use super::launch_serve::LiveTicket;
use super::routines::run_windows::RunWindows;
use super::run_chip::ChipInstance;
use crate::app::routine::RoutineRunner;
use crate::config::{TileTarget, TrustFile, default_images_folder, default_trust_path, load_trust};
use crate::error::Error;
use crate::platform::{Monitor, WindowHandle};
use crate::render::RenderDevice;

/// How many launches the history keeps, and how many Start ranks first.
const HISTORY_KEPT: usize = 200;
const RECENT_SHOWN: usize = 20;

/// What a pick from the Open dialog came to, waiting for the UI thread.
pub(super) type PickSlot = Rc<RefCell<Option<Result<Option<PathBuf>, String>>>>;
/// A path picked for a tile or a chip, with what it is for.
pub(super) type PathPickSlot =
    Rc<RefCell<Option<(super::setup::PathUse, Result<Option<PathBuf>, String>)>>>;

/// Running, trusting and picturing. Field order is drop order: the chip's
/// surface releases before its window.
pub(super) struct Runs {
    pub(super) runner: RoutineRunner,
    /// The attempt launches may belong to, shared with the launcher worker,
    /// which drops a step launch queued for any other unrun.
    pub(super) live: Arc<LiveTicket>,
    /// The bar whose Start button the run started from: the chip sits by it.
    pub(super) started_from: Option<WindowHandle>,
    /// The windows the run waits for, took and placed.
    pub(super) windows: RunWindows,
    /// A routine waiting for the installed apps before it starts, and when it
    /// starts regardless.
    pub(super) apps_wait: Option<(String, Instant)>,
    pub(super) trust: TrustFile,
    pub(super) session_trust: TrustFile,
    pub(super) trust_path: Option<PathBuf>,
    pub(super) images_folder: Option<PathBuf>,
    pub(super) history: LaunchHistory,
    /// The Open dialog is up: Start stays while it is, whatever happens.
    pub(super) dialog_open: Rc<Cell<bool>>,
    pub(super) picked: PickSlot,
    pub(super) picked_path: PathPickSlot,
    /// The window a watch line's Switch to brings forward.
    pub(super) switch_to: Option<isize>,
    pub(super) chip: ChipInstance,
    /// Hexway quits: the loop's end was asked for.
    pub(super) quit_asked: bool,
}

impl Runs {
    /// Read `trust.ini` and make the chip's window, hidden.
    pub(super) fn new(render_device: &RenderDevice, monitors: &[Monitor]) -> Result<Runs, Error> {
        let trust_path = default_trust_path();
        Ok(Runs {
            runner: RoutineRunner::default(),
            live: Arc::new(LiveTicket::default()),
            started_from: None,
            windows: RunWindows::default(),
            apps_wait: None,
            trust: load_trust(trust_path.as_deref()),
            session_trust: TrustFile::default(),
            trust_path,
            images_folder: default_images_folder(),
            history: LaunchHistory::default(),
            dialog_open: Rc::new(Cell::new(false)),
            picked: Rc::new(RefCell::new(None)),
            picked_path: Rc::new(RefCell::new(None)),
            switch_to: None,
            chip: ChipInstance::new(render_device, monitors)?,
            quit_asked: false,
        })
    }

    /// Whether `record` is trusted at `fingerprint`, on this machine or for
    /// this session.
    pub(super) fn trusts(&self, record: &str, fingerprint: &str) -> bool {
        self.trust.trusts(record, fingerprint) || self.session_trust.trusts(record, fingerprint)
    }
}

// ###########
// # History #
// ###########

/// What Hexway opened lately, most recent last.
#[derive(Debug, Default)]
pub(super) struct LaunchHistory {
    entries: Vec<(TileTarget, u32, Instant)>,
}

impl LaunchHistory {
    /// `target` was opened now.
    pub(super) fn record(&mut self, target: TileTarget) {
        let count = match self
            .entries
            .iter()
            .position(|(opened, ..)| *opened == target)
        {
            Some(index) => self.entries.remove(index).1 + 1,
            None => 1,
        };
        self.entries.push((target, count, Instant::now()));
        if self.entries.len() > HISTORY_KEPT {
            self.entries.remove(0);
        }
    }

    /// The targets opened lately, most recent first.
    pub(super) fn recent(&self) -> Vec<TileTarget> {
        self.entries
            .iter()
            .rev()
            .take(RECENT_SHOWN)
            .map(|(target, ..)| target.clone())
            .collect()
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::LaunchHistory;
    use crate::config::TileTarget;

    #[test]
    fn the_latest_launch_comes_first_and_a_repeat_moves_up() {
        let mut history = LaunchHistory::default();
        let app = |name: &str| TileTarget::App(name.to_owned());
        history.record(app("a"));
        history.record(app("b"));
        history.record(app("a"));
        assert_eq!(history.recent(), [app("a"), app("b")]);
    }
}
