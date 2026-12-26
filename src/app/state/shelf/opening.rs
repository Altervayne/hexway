//! Opening a file from the card, as a tile of Start does: what runs something
//! and is not trusted yet asks in Start. Whether Windows calls an ending
//! dangerous is asked on the reads worker and remembered. A file opened before
//! that answer lands waits for it a moment, its card still open, and asks when
//! none comes. It is forgotten when the card closes, the file leaves the shelf
//! or something else on the card is used.

// -- Std Imports --
use std::path::{Path, PathBuf};
use std::time::Duration;

// -- Crate Imports --
use super::super::AppState;
use super::super::imagery::Priority;
use super::super::imagery_work::{ImageryJob, ImageryWork};
use super::content::shown_name;
use crate::config::{TileTarget, name_ending, shelf_record};
use crate::platform::{TimerId, WindowHandle};
use crate::ui::StartRun;

/// The imagery job key the endings of the shelf's files travel under.
const SHELF_ENDINGS: u64 = 6;
/// The end of a file's wait for the answer: a one-shot timer on the notch.
const ANSWER_TIMER: TimerId = TimerId(87);
/// How long it waits: longer than the registry takes to answer, and short
/// enough that the click still seems to have opened it.
pub(super) const ANSWER_WAIT: Duration = Duration::from_millis(800);

/// What Windows said of endings, and the file that waits to hear of its own.
#[derive(Debug, Default)]
pub(super) struct Endings {
    /// Each ending asked of, and whether it is dangerous to open.
    known: Vec<(String, bool)>,
    waiting: Option<PathBuf>,
}

impl Endings {
    /// Whether the file at `path` is dangerous to open; `None` while Windows
    /// has not said. A name without an ending never is.
    fn danger(&self, path: &Path) -> Option<bool> {
        let Some(ending) = name_ending(path) else {
            return Some(false);
        };
        self.known.iter().find(|(known, _)| *known == ending).map(|(_, dangerous)| *dangerous)
    }

    /// Take what Windows said of some endings.
    pub(super) fn learn(&mut self, answers: Vec<(String, bool)>) {
        self.known.retain(|(known, _)| answers.iter().all(|(ending, _)| ending != known));
        self.known.extend(answers);
    }

    /// The person opens `path`. It waits here until `next` lets it go.
    pub(super) fn open(&mut self, path: PathBuf) {
        self.waiting = Some(path);
    }

    pub(super) fn forget(&mut self) {
        self.waiting = None;
    }

    /// The file to open now, and whether it counts as dangerous: one Windows
    /// spoke of, or any once it waited `long_enough`. One that `is_on_shelf`
    /// no longer is forgotten.
    pub(super) fn next(&mut self, is_on_shelf: impl FnOnce(&Path) -> bool, long_enough: bool) -> Option<(PathBuf, bool)> {
        let path = self.waiting.take()?;
        if !is_on_shelf(&path) {
            return None;
        }
        let Some(danger) = self.danger(&path).or(long_enough.then_some(true)) else {
            self.waiting = Some(path);
            return None;
        };
        Some((path, danger))
    }
}

impl AppState {
    /// Ask Windows about the endings of `paths`, touching none of the files.
    pub(super) fn ask_endings(&mut self, paths: &[PathBuf]) {
        let mut endings: Vec<String> = paths.iter().filter_map(|path| name_ending(path)).collect();
        endings.sort_unstable();
        endings.dedup();
        if !endings.is_empty() {
            let job = ImageryJob { key: SHELF_ENDINGS, work: ImageryWork::RateEndings { endings } };
            // Not asked, a file that is opened waits, then asks for trust.
            self.workers.imagery.as_mut().map(|imagery| imagery.ask(job, Priority::InView));
        }
    }

    /// Take what Windows said of the endings on the shelf.
    pub(in crate::app::state) fn shelf_endings_rated(&mut self, answers: Vec<(String, bool)>) {
        self.shelf.endings.learn(answers);
        self.open_waiting_file(false);
    }

    /// Open the file at `index`, at once or when Windows has said what its
    /// ending is.
    pub(super) fn open_from_shelf(&mut self, index: usize) {
        let Some(path) = self.shelf.path_at(index) else {
            return;
        };
        self.shelf.endings.open(path);
        if !self.open_waiting_file(false) {
            let waits = self.shelf.notch.as_ref().is_some_and(|instance| instance.handle.start_interval_timer(ANSWER_TIMER, ANSWER_WAIT).is_ok());
            if !waits {
                self.open_waiting_file(true);
            }
        }
    }

    /// Open the file that waits, if it may be now, the card closing first.
    /// Returns whether it was opened.
    fn open_waiting_file(&mut self, long_enough: bool) -> bool {
        let record = &self.shelf.kept().record.clone();
        let Some((path, dangerous)) = self.shelf.endings.next(|path| record.has(path), long_enough) else {
            return false;
        };
        let run = StartRun::Open {
            target: TileTarget::Path(path.to_string_lossy().into_owned()),
            label: shown_name(&path),
            record: Some(shelf_record(&path, dangerous)),
        };
        self.close_shelf_card(true);
        if let StartRun::Open { target, .. } = &run {
            self.allow_program_forward(target);
        }
        self.run_or_ask_in_start(run);
        true
    }

    /// The wait for Windows' answer is over, when `timer` is it. Returns
    /// whether it was.
    pub(super) fn on_answer_timer(&mut self, window: WindowHandle, timer: TimerId) -> bool {
        if timer != ANSWER_TIMER {
            return self.on_shelf_drag_timer(window, timer);
        }
        window.stop_timer(ANSWER_TIMER);
        self.open_waiting_file(true);
        true
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::Endings;
    use std::path::{Path, PathBuf};

    const PDF: &str = r"C:\a\Plan.PDF";

    fn rated(ending: &str, dangerous: bool) -> Vec<(String, bool)> {
        vec![(ending.to_owned(), dangerous)]
    }

    #[test]
    fn a_file_opens_at_once_when_its_ending_is_known_or_it_has_none() {
        let mut endings = Endings::default();
        endings.open(PathBuf::from(r"C:\a\folder"));
        assert_eq!(endings.next(|_| true, false), Some((PathBuf::from(r"C:\a\folder"), false)));
        endings.learn(rated("pdf", false));
        endings.open(PathBuf::from(PDF));
        assert_eq!(endings.next(|_| true, false), Some((PathBuf::from(PDF), false)), "a document asks nothing");
        assert_eq!(endings.next(|_| true, true), None, "once");
        endings.learn(rated("pdf", true));
        endings.open(PathBuf::from(PDF));
        assert_eq!(endings.next(|_| true, false), Some((PathBuf::from(PDF), true)), "the newest answer holds");
    }

    #[test]
    fn an_early_click_waits_for_the_answer_and_counts_as_dangerous_only_when_none_comes() {
        let mut endings = Endings::default();
        endings.open(PathBuf::from(PDF));
        assert_eq!(endings.next(|_| true, false), None);
        endings.learn(rated("txt", false));
        assert_eq!(endings.next(|_| true, false), None, "not its answer");
        endings.learn(rated("pdf", false));
        assert_eq!(endings.next(|_| true, false), Some((PathBuf::from(PDF), false)));
        let mut unheard = Endings::default();
        unheard.open(PathBuf::from(PDF));
        assert_eq!(unheard.next(|_| true, true), Some((PathBuf::from(PDF), true)));
    }

    #[test]
    fn a_file_that_waits_is_forgotten_with_the_card_or_once_it_left_the_shelf() {
        let mut endings = Endings::default();
        endings.open(PathBuf::from(PDF));
        assert_eq!(endings.next(|path| path != Path::new(PDF), true), None);
        assert_eq!(endings.next(|_| true, true), None, "even if it comes back");
        endings.open(PathBuf::from(PDF));
        endings.forget();
        assert_eq!(endings.next(|_| true, true), None);
        let card = include_str!("card.rs");
        for name in ["fn close_shelf_card(", "fn act_on_card_outcome("] {
            let body = &card[card.find(name).expect("it")..];
            assert!(body[..body.find("\n    }\n").expect("its end")].contains("self.shelf.endings.forget();"), "{name}");
        }
    }
}
