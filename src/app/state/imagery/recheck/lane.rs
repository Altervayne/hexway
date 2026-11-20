//! The recheck lane as the UI thread holds it: the jobs waiting for it, and
//! its thread once it runs. Its thread starts with the first slow source's
//! job or once the rechecks may go out, whichever comes first, and it holds
//! one job at a time, handed out after the last one answered: a slow
//! source's job first, by its rank, as soon as it comes, then the rechecks
//! the gate lets out, in the order asked. A key has one recheck queued at
//! most, and a key let go takes its queued recheck with it. A lane whose
//! thread ended gives its slow sources' jobs back to the shell lanes, the
//! one it panicked in answered as having no icon, and its rechecks are
//! dropped: the pack keeps what it has.

// -- Std Imports --
use std::collections::VecDeque;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

// -- Crate Imports --
use super::super::super::imagery_work::{ImageryJob, ImageryOutcome, ImageryWork};
use super::super::cache_asks::UNVERIFIED_KEPT;
use super::super::cache_source::cache_source;
use super::super::job_queue::{JobQueue, Priority};
use super::super::shell_lanes::unserved;
use super::super::slow_sources::SlowSource;
use super::RecheckReach;
use super::lane_work::{LaneAnswer, LaneJob, RecheckJob, Rechecked};
use crate::app::request_worker::{OutcomeQueue, RequestWorker, outcome_queue, take_outcomes};
use crate::app::workers::WorkerSpawnError;

/// Starts the lane's thread, answering into the queue given, its panics
/// noted on the flag given.
pub(in crate::app::state) type LaneStart =
    Box<dyn FnOnce(OutcomeQueue<LaneAnswer>, Arc<AtomicBool>) -> Result<RequestWorker<LaneJob>, WorkerSpawnError>>;

/// The job the lane holds.
enum Held {
    Slow(ImageryJob, Priority),
    Recheck,
}

/// What the lane's answers came to.
#[derive(Default)]
pub(in crate::app::state) struct LaneTaken {
    /// The slow sources' answers, and the job it panicked in, answered as
    /// having none.
    pub(in crate::app::state) shell: Vec<ImageryOutcome>,
    /// The stamps of the sources of the slow sources' images, by key.
    pub(in crate::app::state) stamps: Vec<(u64, [u64; 2])>,
    pub(in crate::app::state) rechecked: Vec<Rechecked>,
    /// The slow sources' jobs a lane that ended gives back, for the shell
    /// lanes at their ranks.
    pub(in crate::app::state) back: Vec<(ImageryJob, Priority)>,
}

pub(in crate::app::state) struct RecheckLane {
    start: Option<LaneStart>,
    worker: Option<RequestWorker<LaneJob>>,
    answers: OutcomeQueue<LaneAnswer>,
    panicked: Arc<AtomicBool>,
    slow: JobQueue<ImageryJob>,
    rechecks: VecDeque<RecheckJob>,
    held: Option<Held>,
    /// Which rechecks may go out.
    reach: RecheckReach,
    /// Its thread ended, or could not start: it takes no job again.
    ended: bool,
}

impl RecheckLane {
    /// A lane whose thread `start` starts once it is first wanted.
    pub(in crate::app::state) fn new(start: LaneStart) -> RecheckLane {
        RecheckLane::starting(Some(start))
    }

    /// A lane whose thread never starts, for a test.
    #[cfg(test)]
    pub(in crate::app::state) fn unstarted() -> RecheckLane {
        RecheckLane::starting(None)
    }

    fn starting(start: Option<LaneStart>) -> RecheckLane {
        RecheckLane {
            start,
            worker: None,
            answers: outcome_queue(),
            panicked: Arc::new(AtomicBool::new(false)),
            slow: JobQueue::new(),
            rechecks: VecDeque::new(),
            held: None,
            reach: RecheckReach::Nothing,
            ended: false,
        }
    }

    /// Start the lane's thread. Returns what stops it as the session ends,
    /// the first time only.
    pub(in crate::app::state) fn start(&mut self) -> Option<impl Fn() + Send + 'static + use<>> {
        if self.worker.is_some() || self.ended {
            return None;
        }
        match self.start.take().map(|start| start(Arc::clone(&self.answers), Arc::clone(&self.panicked))) {
            Some(Ok(worker)) => self.worker = Some(worker),
            Some(Err(error)) => {
                eprintln!("hexway: the icon recheck could not start: {error}");
                self.ended = true;
            }
            None => self.ended = true,
        }
        self.worker.as_ref().map(RequestWorker::stopper)
    }

    /// Let the rechecks `reach` allows go out; it never narrows.
    pub(in crate::app::state) fn allow(&mut self, reach: RecheckReach) {
        self.reach = self.reach.max(reach);
    }

    /// Whether the lane takes a slow source's job.
    pub(in crate::app::state) fn takes_slow(&mut self) -> bool {
        !self.has_ended()
    }

    /// Queue a slow source's `job` at `priority`.
    pub(in crate::app::state) fn queue_slow(&mut self, job: ImageryJob, priority: Priority) {
        self.slow.push(job.key, job, priority);
    }

    /// Queue `recheck`, while the lane may still serve it, in place of one
    /// queued for its key.
    pub(in crate::app::state) fn queue_recheck(&mut self, recheck: RecheckJob) {
        if self.ended {
            return;
        }
        if let Some(queued) = self.rechecks.iter_mut().find(|queued| queued.job.key == recheck.job.key) {
            *queued = recheck;
        } else if self.rechecks.len() < UNVERIFIED_KEPT {
            self.rechecks.push_back(recheck);
        }
    }

    /// Whether a slow source's job under `key` waits for the lane or is out
    /// on it.
    pub(in crate::app::state) fn holds_slow(&self, key: u64) -> bool {
        self.slow.contains(key) || matches!(&self.held, Some(Held::Slow(job, _)) if job.key == key)
    }

    /// Move the slow source's job under `key`, while it waits, up to
    /// `priority`.
    pub(in crate::app::state) fn promote(&mut self, key: u64, priority: Priority) {
        self.slow.promote(key, priority);
    }

    /// Let go of the jobs waiting under `keys`; returns the keys of the slow
    /// sources' jobs, whose answers will never come.
    pub(in crate::app::state) fn forget(&mut self, keys: &[u64]) -> Vec<u64> {
        self.rechecks.retain(|queued| !keys.contains(&queued.job.key));
        self.slow.remove(keys)
    }

    /// The keys of the rechecks queued, in order.
    #[cfg(test)]
    pub(in crate::app::state) fn queued_rechecks(&self) -> Vec<(u64, u64)> {
        self.rechecks.iter().map(|queued| (queued.job.key, queued.generation)).collect()
    }

    /// Hand the lane its next job, while its thread runs and it holds none.
    pub(in crate::app::state) fn hand_out(&mut self) {
        if self.held.is_some() || self.has_ended() {
            return;
        }
        let Some(worker) = &self.worker else {
            return;
        };
        let reach = self.reach;
        let (job, held) = match self.slow.pop() {
            Some((job, priority)) => (LaneJob::Shell(job.clone()), Held::Slow(job, priority)),
            None => match self.rechecks.iter().position(|queued| reach.allows(&queued.job.work)) {
                Some(at) => match self.rechecks.remove(at) {
                    Some(recheck) => (LaneJob::Recheck(recheck), Held::Recheck),
                    None => return,
                },
                None => return,
            },
        };
        if worker.request(job) {
            self.held = Some(held);
        } else {
            self.ended = true;
            if let Held::Slow(job, priority) = held {
                self.slow.push(job.key, job, priority);
            }
        }
    }

    /// Take every answer the lane gave, each freeing it for the next job.
    /// Once its thread ended, what it held and what waits is given up.
    pub(in crate::app::state) fn take(&mut self) -> LaneTaken {
        let mut taken = LaneTaken::default();
        // Seen before the answers are taken: the last answer is queued
        // before the thread ends.
        let ended = self.has_ended();
        for answer in take_outcomes(&self.answers) {
            self.held = None;
            match answer {
                LaneAnswer::Shell(outcome, stamp) => {
                    taken.stamps.extend(stamp.map(|stamp| (outcome.job.key, stamp)));
                    taken.shell.push(outcome);
                }
                LaneAnswer::Rechecked(rechecked) => taken.rechecked.push(rechecked),
            }
        }
        if !ended {
            return taken;
        }
        if let Some(Held::Slow(job, priority)) = self.held.take() {
            if self.panicked.load(Ordering::SeqCst) {
                taken.shell.push(unserved(job));
            } else {
                taken.back.push((job, priority));
            }
        }
        taken.back.extend(std::iter::from_fn(|| self.slow.pop()));
        self.rechecks.clear();
        taken
    }

    /// Whether the lane's thread ended or could not start, noted once seen.
    fn has_ended(&mut self) -> bool {
        let gone = self.worker.as_ref().is_some_and(RequestWorker::has_ended);
        self.ended = self.ended || gone || self.panicked.load(Ordering::SeqCst);
        self.ended
    }

    /// Tell the lane's thread to stop, without waiting.
    pub(in crate::app::state) fn signal_stop(&self) {
        if let Some(worker) = &self.worker {
            worker.signal_stop();
        }
    }

    /// Wait for the lane's thread until `deadline`, leaving one still in the
    /// shell to the process exit.
    pub(in crate::app::state) fn finish_by(&mut self, deadline: Instant) {
        if let Some(worker) = &mut self.worker {
            worker.finish_by(deadline);
        }
    }
}

/// Whether `work`'s source was noted as slow in `notes`, so it goes to the
/// recheck lane rather than holding up a shell lane.
pub(in crate::app::state) fn is_slow_source(work: &ImageryWork, notes: &[SlowSource]) -> bool {
    cache_source(work).is_some_and(|source| notes.iter().any(|noted| noted.source == source.hash))
}
