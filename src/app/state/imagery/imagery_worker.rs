//! The imagery workers as the UI thread holds them: two shell lanes for icons
//! and pictures and two for file thumbnails (`thumbnail_lanes`), and one plain
//! worker that reads the Windows account, the names programs give themselves and
//! whether the quick ring's files are there, in order, so a read never waits
//! behind a slow icon and never holds one up. An icon the icon pack keeps is
//! looked up there before it is queued for the lanes (`pack_route`); the pack's
//! worker is the supervisor's to stop. A recheck lane, opened late, checks icons
//! drawn from the pack against their sources and serves the jobs of sources noted
//! as slow (`recheck`). All wake the host, which outlives them, and stop at quit.

// -- Std Imports --
use std::sync::{Arc, PoisonError};
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::super::AppState;
use super::super::icon_trace::cache_lines::{self, RecheckNote};
use super::super::icon_trace::traced;
use super::super::imagery_work::{ImageryJob, ImageryOutcome, ImageryResult, ImageryWork, serve};
use super::super::timers::surface_timers::ICON_PACK_TIMER;
use super::icon_cache_worker::{CacheSenses, spawn_icon_cache};
use super::job_queue::Priority;
use super::pack_route::PackRoute;
use super::recheck::{RECHECK_NAME, RecheckLane, RecheckReach, is_slow_source, spawn_recheck_lane};
use super::thumbnail_lanes::Lanes;
use crate::app::request_worker::{OutcomeQueue, RequestWorker, STOP_DEADLINE, ServeOrder, outcome_queue, take_outcomes};
use crate::app::session_end::SessionEndWork;
use crate::config::{PackEnvironment, icon_pack_path};
use crate::error::Error;
use crate::platform::{IconResult, SystemEvent, WindowHandle, apps_use_light_theme, package_full_names, set_session_end_action, windows_build};

/// The shell lanes, by the names their threads and the icon trace give them.
const LANE_NAMES: [&str; 2] = ["imagery", "imagery-2"];

/// The name of the worker that reads the account and the programs.
const READS_NAME: &str = "reads";

/// The imagery workers and the queues they answer through.
pub(in crate::app) struct ImageryWorker {
    lanes: Lanes,
    reads: RequestWorker<ImageryJob>,
    read_outcomes: OutcomeQueue<ImageryOutcome>,
    /// Answers given on the UI thread, without a worker.
    settled: Vec<ImageryOutcome>,
    pack: PackRoute,
    recheck: RecheckLane,
    /// The window whose timer wakes the UI thread for a lookup the pack
    /// keeps waiting.
    host: Option<WindowHandle>,
    /// When that timer is set to wake it.
    wake_at: Option<Instant>,
}

impl AppState {
    /// Start the icon cache worker, the shell lanes and the reads worker.
    /// Without the icon cache, every icon goes to the shell lanes.
    pub(in crate::app::state) fn spawn_imagery_worker(&mut self) -> Result<(), Error> {
        let poster = self.host.handle().worker_poster();
        let notify = move || {
            if let Err(error) = poster.post_signal(SystemEvent::WorkResultsReady) {
                eprintln!("hexway: an icon could not be reported: {error}");
            }
        };
        let environment = PackEnvironment { os_build: windows_build().unwrap_or(0), light_theme: apps_use_light_theme() };
        let link = match icon_pack_path().map(|path| spawn_icon_cache(path, environment, CacheSenses::system(), notify)) {
            Some(Ok((cache, link))) => {
                set_session_end_action(SessionEndWork::StopIconCache.rank(), cache.session_end_stop());
                self.workers.icon_cache = Some(cache);
                Some(link)
            }
            Some(Err(error)) => {
                eprintln!("hexway: the icon cache could not start: {error}");
                None
            }
            None => None,
        };
        let lanes = Lanes::spawn(&LANE_NAMES, notify, |name| traced(name, serve)).map_err(crate::app::Error::from)?;
        let read_outcomes = outcome_queue();
        // In order, each answer as it comes: the account is not held behind
        // a long read of the programs.
        let reads = RequestWorker::spawn(READS_NAME, ServeOrder::InOrderPromptly, Arc::clone(&read_outcomes), notify, traced(READS_NAME, serve))
            .map_err(crate::app::Error::from)?;
        let pack = PackRoute::new(link);
        let recheck = RecheckLane::new(Box::new(move |answers, panicked| {
            spawn_recheck_lane(notify, answers, panicked, traced(RECHECK_NAME, serve), package_full_names)
        }));
        let host = Some(self.host.handle());
        self.workers.imagery = Some(ImageryWorker { lanes, reads, read_outcomes, settled: Vec::new(), pack, recheck, host, wake_at: None });
        Ok(())
    }
}

impl ImageryWorker {
    /// Hand `job` over: a read of the account or of programs to the reads
    /// worker, in order; an icon the pack keeps to the pack first; anything
    /// else to the shell lanes at `priority`. Returns false when the worker
    /// it goes to has stopped.
    pub(in crate::app) fn ask(&mut self, job: ImageryJob, priority: Priority) -> bool {
        if is_read(&job.work) {
            return self.reads.request(job);
        }
        let queued = self.queue(job, priority);
        self.hand_out();
        queued
    }

    /// As `ask`, leaving a job for the shell lanes queued until `hand_out`,
    /// so a batch goes out by rank rather than in the order it was asked.
    pub(in crate::app) fn queue(&mut self, job: ImageryJob, priority: Priority) -> bool {
        if is_read(&job.work) {
            return self.reads.request(job);
        }
        let now = Instant::now();
        match self.pack.look_up(job, priority, now) {
            Some(job) => self.queue_for_shell(job, priority),
            None => {
                if self.wake_at.is_none() {
                    self.arm_pack_wake(now);
                }
                true
            }
        }
    }

    /// Queue `job` at `priority` for the shell: on the recheck lane when its
    /// source was noted as slow and the lane still serves, else on the shell
    /// lanes. Returns false when every lane has stopped.
    fn queue_for_shell(&mut self, job: ImageryJob, priority: Priority) -> bool {
        if is_slow_source(&job.work, self.lanes.slow_sources()) {
            self.start_recheck_lane();
            if self.recheck.takes_slow() {
                cache_lines::recheck(&job, RecheckNote::SlowRouted);
                self.recheck.queue_slow(job, priority);
                return true;
            }
        }
        self.lanes.queue(job, priority)
    }

    /// Start the recheck lane's thread, whose stop joins the work done as
    /// the session ends.
    fn start_recheck_lane(&mut self) {
        if let Some(stop) = self.recheck.start() {
            set_session_end_action(SessionEndWork::StopIconRecheck.rank(), stop);
        }
    }

    /// Imagery workers of their parts, for a test: no host is woken, and the
    /// recheck lane never starts.
    #[cfg(test)]
    pub(in crate::app::state) fn of_parts(lanes: super::shell_lanes::ShellLanes, reads: RequestWorker<ImageryJob>, read_outcomes: OutcomeQueue<ImageryOutcome>, pack: PackRoute) -> ImageryWorker {
        let recheck = RecheckLane::unstarted();
        ImageryWorker { lanes: Lanes::beside(lanes), reads, read_outcomes, settled: Vec::new(), pack, recheck, host: None, wake_at: None }
    }

    /// Let the rechecks `reach` allows go out on the recheck lane.
    pub(in crate::app::state) fn open_rechecks(&mut self, reach: RecheckReach) {
        self.recheck.allow(reach);
        self.start_recheck_lane();
        self.recheck.hand_out();
    }

    /// Wake the host as the oldest lookup the pack has not answered runs
    /// out of patience, so its job goes to the lanes even when nothing else
    /// wakes it; or stop the wake when no lookup is out.
    fn arm_pack_wake(&mut self, now: Instant) {
        let (Some(host), next) = (self.host, self.pack.next_overdue()) else {
            return;
        };
        if next == self.wake_at {
            return;
        }
        self.wake_at = next;
        match next {
            Some(at) => {
                let wait = at.saturating_duration_since(now).max(Duration::from_millis(1));
                if let Err(error) = host.start_interval_timer(ICON_PACK_TIMER, wait) {
                    eprintln!("hexway: the wait for the icon cache could not be timed: {error}");
                }
            }
            None => host.stop_timer(ICON_PACK_TIMER),
        }
    }

    /// Hand each free lane the next queued job.
    pub(in crate::app) fn hand_out(&mut self) {
        self.lanes.hand_out();
        self.recheck.hand_out();
    }

    /// Move the job under `key`, while it waits for the pack or a lane, up
    /// to `priority`.
    pub(in crate::app) fn promote(&mut self, key: u64, priority: Priority) {
        self.pack.promote(key, priority);
        self.lanes.promote(key, priority);
        self.recheck.promote(key, priority);
    }

    /// Whether a job under `key` waits for the pack or a lane, is out on
    /// one, or has answered and not been taken: asking again would double it.
    pub(in crate::app) fn pending(&self, key: u64) -> bool {
        let read = self.read_outcomes.lock().unwrap_or_else(PoisonError::into_inner);
        let answered = self.settled.iter().chain(read.iter()).any(|outcome| outcome.job.key == key);
        answered || self.pack.waits(key) || self.lanes.holds(key) || self.recheck.holds_slow(key)
    }

    /// The generation of each recheck queued, by key, for a test.
    #[cfg(test)]
    pub(in crate::app::state) fn queued_rechecks(&self) -> Vec<(u64, u64)> {
        self.recheck.queued_rechecks()
    }

    /// Let go of the jobs under `keys` no longer wanted, while they wait for
    /// the pack or a lane; returns the keys let go, whose answers will never
    /// come. A job a lane holds already is answered as usual.
    pub(in crate::app) fn forget(&mut self, keys: &[u64]) -> Vec<u64> {
        let mut forgotten = self.pack.forget(keys);
        forgotten.extend(self.lanes.forget(keys));
        forgotten.extend(self.recheck.forget(keys));
        forgotten
    }

    /// Answer `job` with `result` here, without a worker: it is taken with
    /// the next answers.
    pub(in crate::app) fn settle(&mut self, job: ImageryJob, result: ImageryResult) {
        self.settled.push(ImageryOutcome { job, result });
    }

    /// Take every answer that came, and the keys whose wait for the pack
    /// ended with nothing to draw; `holds` says whether the device holds a
    /// key's image already. The shell's answers are noted by the pack before
    /// its own, so a pack answer they supersede is dropped; its misses are
    /// queued for the lanes, which take their next jobs at the next
    /// `hand_out`, with the lookups it kept waiting too long by `now`. The
    /// rechecks still the latest word on their keys apply after, and those
    /// that found other pixels for a held key come back to draw.
    pub(in crate::app) fn take_answers(&mut self, holds: impl Fn(u64) -> bool, now: Instant) -> (Vec<ImageryOutcome>, Vec<u64>) {
        let mut answers = std::mem::take(&mut self.settled);
        let lane = self.recheck.take();
        let mut from_shell = self.lanes.take();
        let mut stamps = self.lanes.take_stamps();
        from_shell.extend(lane.shell);
        stamps.extend(lane.stamps);
        self.pack.keep(&from_shell, &stamps);
        answers.extend(from_shell);
        answers.extend(take_outcomes(&self.read_outcomes));
        let taken = self.pack.take(&holds, now);
        self.arm_pack_wake(now);
        answers.extend(taken.hits);
        answers.extend(self.pack.rechecked(lane.rechecked, &holds));
        for (job, priority) in taken.misses.into_iter().chain(lane.back) {
            // With every lane stopped, the miss has no icon, as a job they
            // will never serve.
            if !self.queue_for_shell(job.clone(), priority) {
                answers.push(ImageryOutcome { job, result: ImageryResult::Pixels(IconResult::Unavailable) });
            }
        }
        for recheck in taken.rechecks {
            self.recheck.queue_recheck(recheck);
        }
        (answers, taken.released)
    }

    /// Tell every lane and the reads worker to stop, without waiting.
    pub(in crate::app) fn signal_stop(&self) {
        self.lanes.signal_stop();
        self.recheck.signal_stop();
        self.reads.signal_stop();
    }

    /// Wait for each until `deadline`, leaving one still busy to the process
    /// exit.
    pub(in crate::app) fn finish_by(&mut self, deadline: Instant) {
        self.lanes.finish_by(deadline);
        self.recheck.finish_by(deadline);
        self.reads.finish_by(deadline);
    }
}

impl Drop for ImageryWorker {
    /// All are told first, then waited for against one deadline, so the
    /// reads worker's wait does not follow the lanes'.
    fn drop(&mut self) {
        self.signal_stop();
        self.finish_by(Instant::now() + STOP_DEADLINE);
    }
}

/// Whether `work` is the reads worker's: the account, its picture, the
/// programs' own names, whether files are there, or what Windows says of
/// their endings. None of it asks the shell for an icon.
fn is_read(work: &ImageryWork) -> bool {
    use ImageryWork::{Account, AccountPicture, LookAtFiles, ProbePaths, RateEndings, ReadPrograms};
    matches!(work, Account(_) | AccountPicture { .. } | ReadPrograms { .. } | ProbePaths { .. } | LookAtFiles { .. } | RateEndings { .. })
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::super::cache_tests::{app_job, imagery, stop};
    use super::super::icon_cache_worker::CacheSenses;
    use super::{ImageryOutcome, ImageryResult, ImageryWork, is_read};
    use crate::app::account::AccountAsk;
    use crate::config::scratch::ScratchDirectory;
    use crate::platform::{IconPass, IconResult, IconSource};
    use std::time::Instant;

    #[test]
    fn an_answer_given_and_not_yet_taken_is_still_pending() {
        let scratch = ScratchDirectory::new("pending_untaken");
        let (mut workers, cache, _served, _signals) = imagery(scratch.path.join("icons.bin"), CacheSenses::system());
        let unavailable = || ImageryResult::Pixels(IconResult::Unavailable);
        workers.settle(app_job(7), unavailable());
        let outcome = ImageryOutcome { job: app_job(8), result: unavailable() };
        workers.read_outcomes.lock().expect("the answers lock").push(outcome);
        assert!(workers.pending(7) && workers.pending(8), "answered here, not yet taken");
        assert!(!workers.pending(9));
        let (answers, _) = workers.take_answers(|_| false, Instant::now());
        assert_eq!(answers.len(), 2);
        assert!(!workers.pending(7) && !workers.pending(8), "taken");
        drop(workers);
        stop(cache);
    }

    #[test]
    fn the_account_its_picture_and_the_programs_go_to_the_reads_worker_and_icons_to_the_lanes() {
        let ask = AccountAsk { name: None, picture_side: Some(48) };
        assert!(is_read(&ImageryWork::Account(ask)));
        assert!(is_read(&ImageryWork::AccountPicture { size: (48, 48) }));
        assert!(is_read(&ImageryWork::ProbePaths { paths: Vec::new() }));
        assert!(is_read(&ImageryWork::LookAtFiles { paths: Vec::new() }));
        assert!(is_read(&ImageryWork::RateEndings { endings: Vec::new() }));
        let icon = ImageryWork::Icon { source: IconSource::App("Contoso.App".to_owned()), pixels: 24, pass: IconPass::Cached, link_target: None };
        assert!(!is_read(&icon));
        assert!(!is_read(&ImageryWork::Art { bytes: std::sync::Arc::from(vec![0u8]), pixels: 16 }));
    }
}
