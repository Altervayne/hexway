//! How long a program of the install takes to quit, and how long Setup and
//! the uninstaller wait for it. A quit waits for a recording's file, and for
//! a still on its way to its save and its history note, at most `EXIT_CAP`
//! from the ask; a save still under way then may land as the state drops,
//! the file kept with no note. Then every worker is told to stop at once and waited for
//! against one budget (`StopBudget`), so the stops together take no longer
//! than one. A worker that holds nothing of the person's gets `STOP_DEADLINE`
//! from the stop. A writer of what the person made gets more: on a quit of
//! its own, `DATA_CAP` from the stop, shared by every writer; on a quit Setup
//! asked for, whatever is left of `SETUP_SPAN` from Setup's ask, so the
//! program is gone before Setup gives up on it. Once that passed, each writer
//! still gets `STOP_FLOOR`, at most `STOP_FLOORS` times in one quit. A worker
//! still busy at its end is left to the process exit and named on stderr;
//! the settings, the side files, the pick history, the save points, the
//! history's records, every capture and every edited image, and each file of
//! the clipboard history, land by a rename, so a cut leaves the file as it was
//! and never a half-written one under a real name.
//!
//! On a quit Setup asked for, from the ask: the quit's own steps (Bluetooth
//! turned back on, the tray given back, auto-hide put back once more) run
//! inside the recording's `EXIT_CAP`; the stops end by `SETUP_SPAN` and the
//! floors, a tray role still held at the drop given back beside them within
//! the stop deadline; what is left of `QUIT_LIMIT` is the windows' and the
//! process's own end, the bars' last appbar calls to Explorer among them,
//! which a frozen Explorer never holds up (`platform/explorer_quit.rs`).
//! Every stop is over before the state's fields drop.

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::request_worker::STOP_DEADLINE;

/// How long Setup and the uninstaller wait for the running programs of the
/// install to quit, together.
pub(in crate::app) const QUIT_LIMIT: Duration = Duration::from_secs(15);

/// What `QUIT_LIMIT` keeps past the stops' deadline on a quit Setup asked
/// for: the floors, the windows, the apartment and the process ending.
const QUIT_MARGIN: Duration = Duration::from_secs(2);

/// From Setup's ask, when every stop of the program it asked to quit gives
/// up, the floors aside.
const SETUP_SPAN: Duration = QUIT_LIMIT.saturating_sub(QUIT_MARGIN);

/// The longest a quit waits for a recording's file, or a still's save.
pub(in crate::app) const EXIT_CAP: Duration = Duration::from_secs(10);

/// How long the writers of what the person made share on a quit of the
/// program's own: a disk that hangs holds the process no longer.
const DATA_CAP: Duration = Duration::from_secs(30);

/// The least a writer of what the person made is given once its deadline
/// passed.
const STOP_FLOOR: Duration = Duration::from_millis(100);

/// How many floors one quit gives: one per such writer a program holds (the
/// settings, four side files, the pick history, the capture saves, the
/// modules' history, the editor's saves, the clipboard history).
const STOP_FLOORS: u32 = 10;

/// The deadlines every stop of one quit shares, and the floors left.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::app) struct StopBudget {
    /// When the wait for a worker that holds nothing of the person's ends.
    others: Instant,
    /// When the wait for a writer of what the person made ends.
    data: Instant,
    floors_left: u32,
}

impl StopBudget {
    /// The budget of stops told at `now`, of a quit Setup asked for at
    /// `setup_asked` when it did.
    pub(in crate::app) fn starting(now: Instant, setup_asked: Option<Instant>) -> StopBudget {
        let (others, data) = match setup_asked {
            Some(asked) => {
                let end = asked + SETUP_SPAN;
                ((now + STOP_DEADLINE).min(end), end)
            }
            None => (now + STOP_DEADLINE, now + DATA_CAP),
        };
        StopBudget { others, data, floors_left: STOP_FLOORS }
    }

    /// When the wait for a worker that holds nothing of the person's gives up.
    pub(in crate::app) fn deadline(&self) -> Instant {
        self.others
    }

    /// When the wait for a writer of what the person made, begun at `now`,
    /// gives up: the writers' deadline, or `STOP_FLOOR` from `now` when that
    /// is later and a floor is left.
    pub(in crate::app) fn writer_deadline(&mut self, now: Instant) -> Instant {
        let floored = now + STOP_FLOOR;
        if floored <= self.data || self.floors_left == 0 {
            return self.data;
        }
        self.floors_left -= 1;
        floored
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{DATA_CAP, EXIT_CAP, QUIT_LIMIT, QUIT_MARGIN, SETUP_SPAN, STOP_FLOOR, STOP_FLOORS, StopBudget};
    use crate::app::request_worker::{RequestWorker, STOP_DEADLINE, ServeOrder, outcome_queue};
    use crate::app::state::BLUETOOTH_QUIT_WAIT;
    use crate::app::takeover::RETRY_AFTER;
    use crate::platform::{QUIT_PING_LIMIT, TRAY_STOP_WAIT};
    use std::sync::atomic::AtomicBool;
    use std::time::{Duration, Instant};

    #[test]
    fn a_quit_of_its_own_gives_the_writers_the_data_cap_and_the_rest_the_stop_deadline() {
        let told = Instant::now();
        let mut budget = StopBudget::starting(told, None);
        assert_eq!(budget.deadline(), told + STOP_DEADLINE);
        assert_eq!(budget.writer_deadline(told + Duration::from_secs(5)), told + DATA_CAP, "a slow save still lands");
        assert_eq!(budget, StopBudget::starting(told, None), "no floor is spent before the deadline");
        assert_eq!(DATA_CAP, Duration::from_secs(30));
    }

    #[test]
    fn on_a_quit_of_its_own_a_writer_waited_for_past_the_data_cap_gets_only_its_floor_ten_times_at_most() {
        let told = Instant::now();
        let mut budget = StopBudget::starting(told, None);
        let past = told + DATA_CAP + Duration::from_secs(1);
        let floored = (0..20).filter(|_| budget.writer_deadline(past) == past + STOP_FLOOR).count();
        assert_eq!(floored, STOP_FLOORS as usize);
        assert_eq!(budget.writer_deadline(past), told + DATA_CAP, "then no wait at all");
        assert_eq!(STOP_FLOORS, 10, "the clipboard history has a floor of its own");
    }

    #[test]
    fn a_quit_setup_asked_for_ends_every_stop_by_one_deadline_counted_from_the_ask() {
        let asked = Instant::now();
        // No recording: the stops begin a moment after the ask.
        let soon = asked + Duration::from_millis(300);
        let mut budget = StopBudget::starting(soon, Some(asked));
        assert_eq!(budget.deadline(), soon + STOP_DEADLINE, "the rest keep their stop deadline");
        assert_eq!(budget.writer_deadline(soon), asked + SETUP_SPAN, "the writers may use the rest of the span");
        // A recording used its whole cap first.
        let late = asked + EXIT_CAP;
        let mut budget = StopBudget::starting(late, Some(asked));
        assert_eq!(budget.deadline(), late + STOP_DEADLINE);
        assert_eq!(budget.writer_deadline(late), asked + SETUP_SPAN, "what is left after the cap");
        // The steps ran past the span: nothing waits but the floors.
        let past = asked + SETUP_SPAN + Duration::from_secs(1);
        let mut budget = StopBudget::starting(past, Some(asked));
        assert_eq!(budget.deadline(), asked + SETUP_SPAN);
        assert_eq!(budget.writer_deadline(past), past + STOP_FLOOR);
    }

    #[test]
    fn a_stop_that_overran_leaves_each_writer_its_floor_until_the_floors_run_out() {
        let told = Instant::now();
        let mut budget = StopBudget::starting(told, Some(told));
        let overran = told + SETUP_SPAN + Duration::from_secs(3);
        for _ in 0..STOP_FLOORS {
            assert_eq!(budget.writer_deadline(overran), overran + STOP_FLOOR);
        }
        assert_eq!(budget.writer_deadline(overran), told + SETUP_SPAN, "every floor spent: no wait");
        let mut fresh = StopBudget::starting(told, Some(told));
        let near = told + SETUP_SPAN - STOP_FLOOR / 2;
        assert_eq!(fresh.writer_deadline(near), near + STOP_FLOOR, "half a floor left is topped up");
    }

    #[test]
    fn workers_that_never_stop_waited_for_through_one_budget_end_by_its_deadlines() {
        let (gate, held) = std::sync::mpsc::channel::<()>();
        let held = std::sync::Arc::new(std::sync::Mutex::new(held));
        let (began, beginnings) = std::sync::mpsc::channel::<()>();
        let stuck = |name: &str| {
            let (held, began) = (std::sync::Arc::clone(&held), began.clone());
            let serve = move |(): (), _: &AtomicBool| {
                let _ = began.send(());
                let _ = held.lock().map(|held| held.recv());
            };
            let worker = RequestWorker::spawn(name, ServeOrder::InOrder, outcome_queue(), || {}, serve).expect("started");
            assert!(worker.request(()));
            worker
        };
        let mut others: Vec<_> = (0..6).map(|_| stuck("test-stuck")).collect();
        let mut writers: Vec<_> = (0..3).map(|_| stuck("test-stuck-writer")).collect();
        // Every one is inside its request, so a stop cannot end it early.
        for _ in 0..9 {
            beginnings.recv_timeout(Duration::from_secs(30)).expect("each request begins");
        }
        let told = Instant::now();
        // A Setup quit asked long ago: every deadline has passed but the floors.
        let mut budget = StopBudget::starting(told, Some(told - SETUP_SPAN + Duration::from_millis(200)));
        others.iter().chain(&writers).for_each(RequestWorker::signal_stop);
        for writer in &mut writers {
            assert!(!writer.finish_by(budget.writer_deadline(Instant::now())));
        }
        for worker in &mut others {
            assert!(!worker.finish_by(budget.deadline()));
        }
        let waited = told.elapsed();
        assert!(waited >= Duration::from_millis(200), "the writers were given their time: {waited:?}");
        // Generous: the suite runs in parallel under load.
        assert!(waited < Duration::from_millis(200) + STOP_FLOOR * 3 + Duration::from_secs(3), "{waited:?}");
        drop(gate);
    }

    #[test]
    fn a_quit_an_explorer_never_answers_ends_within_five_seconds_with_nothing_to_write() {
        // The ping, the tray's own stop, then the workers', the sets of
        // auto-hide and the bars' calls not waited for.
        let ends = QUIT_PING_LIMIT + TRAY_STOP_WAIT + STOP_DEADLINE;
        assert!(ends <= Duration::from_secs(5), "{ends:?}");
    }

    #[test]
    fn a_quit_setup_asked_for_ends_within_its_limit_with_every_wait_counted() {
        // The quit's own steps, one after another, inside the recording's cap.
        let steps = BLUETOOTH_QUIT_WAIT + TRAY_STOP_WAIT + RETRY_AFTER;
        assert!(steps <= EXIT_CAP, "{steps:?}");
        // The loop ends by the cap, the stops by the span and every floor.
        assert!(EXIT_CAP + STOP_DEADLINE <= SETUP_SPAN, "a stop after the cap keeps its whole deadline");
        let stops_end = SETUP_SPAN + STOP_FLOOR * STOP_FLOORS;
        assert_eq!(stops_end, Duration::from_secs(14), "ten floors past the span");
        assert!(stops_end < QUIT_LIMIT, "{stops_end:?}");
        assert!(QUIT_LIMIT - stops_end >= Duration::from_secs(1), "a second is left for the windows and the process");
        assert_eq!((QUIT_LIMIT, QUIT_MARGIN, EXIT_CAP), (Duration::from_secs(15), Duration::from_secs(2), Duration::from_secs(10)));
    }
}
