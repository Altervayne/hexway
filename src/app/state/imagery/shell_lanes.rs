//! The shell lanes: threads in their own single-threaded apartments that
//! make icons and pictures, each holding at most one job. The queue stays on
//! the UI thread (`job_queue`), and a lane is handed its next job only when
//! the UI thread hands out, after it took the answers and asked again for
//! what the cache missed. A shell call cannot be cancelled, so a source that
//! hangs holds one lane while the other serves the rest. Every shell object
//! a lane makes stays on it; only the answer crosses. A job out longer than
//! `SLOW_AFTER` is noted as slow, in memory and in the icon trace, when the
//! UI thread next takes answers or hands out. The job a lane panicked in is
//! answered as having no icon and never handed out again; a lane whose
//! thread ended otherwise gives its job back to the queue. The queue is
//! served by the lanes still running; when none runs, every job held or
//! waiting is answered as having no icon, so no key waits forever.

// -- Std Imports --
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::super::icon_trace;
use super::super::imagery_work::{ImageryJob, ImageryOutcome, ImageryResult, ImageryWork};
use super::super::picture_words::refusal_phrase;
use super::job_queue::{JobQueue, Priority};
use crate::app::request_worker::{OutcomeQueue, RequestWorker, STOP_DEADLINE, ServeOrder, outcome_queue, take_outcomes};
use crate::app::workers::WorkerSpawnError;
use crate::platform::{IconResult, PictureRefusal};

/// How long a job may be out before it is noted as slow.
const SLOW_AFTER: Duration = Duration::from_millis(1500);

/// The most slow jobs kept in memory; the oldest note goes first.
const SLOW_KEPT: usize = 64;

/// A lane's answer, and which lane gave it.
struct LaneAnswer {
    lane: usize,
    outcome: ImageryOutcome,
}

/// The job a lane is serving, kept so it can be given back.
struct Outstanding {
    job: ImageryJob,
    priority: Priority,
    handed: Instant,
    /// Already noted as slow.
    slow: bool,
    /// What the icon trace names its source by, while the trace runs.
    traced_source: Option<String>,
}

struct Lane {
    /// The thread's name, which the icon trace names the lane by.
    name: &'static str,
    worker: RequestWorker<ImageryJob>,
    out: Option<Outstanding>,
    /// Set by the lane as a job panics, before it wakes the UI thread.
    panicked: Arc<AtomicBool>,
    /// Its thread ended, so it takes no job and answers none.
    ended: bool,
}

impl Lane {
    /// Whether the lane's thread ended or is ending, noted once seen.
    fn has_ended(&mut self) -> bool {
        self.ended = self.ended || self.panicked.load(Ordering::SeqCst) || self.worker.has_ended();
        self.ended
    }
}

/// Set as the job a lane serves panics, and wakes the UI thread, which
/// would otherwise hear nothing from the lane again.
struct PanicWake<'a, Notify: Fn()> {
    panicked: &'a AtomicBool,
    notify: &'a Notify,
}

impl<Notify: Fn()> Drop for PanicWake<'_, Notify> {
    fn drop(&mut self) {
        if std::thread::panicking() {
            self.panicked.store(true, Ordering::SeqCst);
            (self.notify)();
        }
    }
}

/// A job noted as slow: its key, and how long it was out when last seen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::app::state) struct SlowJob {
    pub(in crate::app::state) key: u64,
    pub(in crate::app::state) out_for: Duration,
}

/// The lanes, the jobs waiting for them, and the slow jobs seen.
pub(in crate::app::state) struct ShellLanes {
    lanes: Vec<Lane>,
    queue: JobQueue<ImageryJob>,
    answers: OutcomeQueue<LaneAnswer>,
    slow: Vec<SlowJob>,
    /// Wakes the UI thread to take answers no lane will give.
    notify: Box<dyn Fn()>,
}

impl ShellLanes {
    /// Start one lane for each of `names`, serving with what `make_serve`
    /// makes for that name, and calling `notify` after each answer.
    pub(in crate::app::state) fn spawn<Serve>(
        names: &[&'static str],
        notify: impl Fn() + Clone + Send + 'static,
        make_serve: impl Fn(&'static str) -> Serve,
    ) -> Result<ShellLanes, WorkerSpawnError>
    where
        Serve: FnMut(ImageryJob, &AtomicBool) -> ImageryOutcome + Send + 'static,
    {
        let answers = outcome_queue();
        let mut lanes = Vec::with_capacity(names.len());
        for (lane, name) in names.iter().copied().enumerate() {
            let mut serve = make_serve(name);
            let panicked = Arc::new(AtomicBool::new(false));
            let (flag, wake) = (Arc::clone(&panicked), notify.clone());
            let answer = move |job, stop: &AtomicBool| {
                let _wake = PanicWake { panicked: &flag, notify: &wake };
                LaneAnswer { lane, outcome: serve(job, stop) }
            };
            let worker = RequestWorker::spawn(name, ServeOrder::InOrderPromptly, Arc::clone(&answers), notify.clone(), answer)?;
            lanes.push(Lane { name, worker, out: None, panicked, ended: false });
        }
        Ok(ShellLanes { lanes, queue: JobQueue::new(), answers, slow: Vec::new(), notify: Box::new(notify) })
    }

    /// Queue `job` at `priority`, and hand out what a free lane can take.
    /// Returns false when every lane has stopped.
    pub(in crate::app::state) fn ask(&mut self, job: ImageryJob, priority: Priority) -> bool {
        let queued = self.queue(job, priority);
        self.hand_out();
        queued
    }

    /// Queue `job` at `priority` without handing it out. Returns false when
    /// every lane has stopped.
    pub(in crate::app::state) fn queue(&mut self, job: ImageryJob, priority: Priority) -> bool {
        if self.lanes.iter_mut().all(Lane::has_ended) {
            return false;
        }
        self.queue.push(job.key, job, priority);
        true
    }

    /// Move the job under `key`, while it waits, up to `priority`.
    pub(in crate::app::state) fn promote(&mut self, key: u64, priority: Priority) {
        self.queue.promote(key, priority);
    }

    /// Take every answer the lanes gave, oldest first, each freeing its lane
    /// for the next hand-out. A lane found ended answers the job it panicked
    /// in as unserved, or else gives its job back; when no lane runs, every
    /// job waiting is answered as unserved.
    pub(in crate::app::state) fn take(&mut self) -> Vec<ImageryOutcome> {
        let now = Instant::now();
        // Seen before its answers are taken: a lane's last answer is queued
        // before its thread ends, so a job still held after them never comes.
        self.lanes.iter_mut().map(Lane::has_ended).for_each(drop);
        let answers = take_outcomes(&self.answers);
        let mut outcomes = Vec::with_capacity(answers.len());
        for LaneAnswer { lane, outcome } in answers {
            if let Some(lane) = self.lanes.get_mut(lane)
                && let Some(mut out) = lane.out.take()
            {
                note_if_slow(&mut self.slow, lane.name, &mut out, now);
            }
            outcomes.push(outcome);
        }
        for lane in self.lanes.iter_mut().filter(|lane| lane.ended) {
            // The job a lane panicked in would likely take the next lane
            // down too: it is answered here, never handed out again.
            match lane.out.take() {
                Some(out) if lane.panicked.load(Ordering::SeqCst) => outcomes.push(unserved(out.job)),
                Some(out) => self.queue.push(out.job.key, out.job, out.priority),
                None => {}
            }
        }
        if self.lanes.iter().all(|lane| lane.ended) {
            outcomes.extend(self.queue.take_all().into_iter().map(unserved));
        }
        self.note_slow_lanes(now);
        outcomes
    }

    /// Hand each free lane the next job. A lane found ended is skipped, and
    /// a job it refused goes back to the queue; with no lane left, the UI
    /// thread is woken to take the jobs as unserved.
    pub(in crate::app::state) fn hand_out(&mut self) {
        let now = Instant::now();
        self.note_slow_lanes(now);
        for lane in &mut self.lanes {
            if lane.out.is_some() || lane.has_ended() {
                continue;
            }
            let Some((job, priority)) = self.queue.pop() else {
                break;
            };
            let traced_source = icon_trace::traced_source(&job.work);
            let out = Outstanding { job: job.clone(), priority, handed: now, slow: false, traced_source };
            if lane.worker.request(job) {
                lane.out = Some(out);
            } else {
                lane.ended = true;
                self.queue.push(out.job.key, out.job, priority);
            }
        }
        let held_by_ended = self.lanes.iter().any(|lane| lane.ended && lane.out.is_some());
        if held_by_ended || (!self.queue.is_empty() && self.lanes.iter().all(|lane| lane.ended)) {
            (self.notify)();
        }
    }

    /// The jobs noted as slow, the latest last.
    #[cfg_attr(not(test), expect(dead_code, reason = "nothing keeps the slow sources past the session yet"))]
    pub(in crate::app::state) fn slow_jobs(&self) -> &[SlowJob] {
        &self.slow
    }

    /// The key of the job each lane holds, in lane order.
    #[cfg(test)]
    pub(in crate::app::state) fn held_keys(&self) -> Vec<Option<u64>> {
        self.lanes.iter().map(|lane| lane.out.as_ref().map(|out| out.job.key)).collect()
    }

    /// Tell every lane to stop, without waiting.
    pub(in crate::app::state) fn signal_stop(&self) {
        self.lanes.iter().for_each(|lane| lane.worker.signal_stop());
    }

    /// Wait for every lane until `deadline`, leaving one still in the shell
    /// to the process exit. Returns whether every lane was joined.
    pub(in crate::app::state) fn finish_by(&mut self, deadline: Instant) -> bool {
        // Every lane is waited for, even after one was left.
        let mut joined = true;
        for lane in &mut self.lanes {
            joined &= lane.worker.finish_by(deadline);
        }
        joined
    }

    /// Note each job still out that has become slow.
    fn note_slow_lanes(&mut self, now: Instant) {
        for lane in &mut self.lanes {
            if let Some(out) = &mut lane.out {
                note_if_slow(&mut self.slow, lane.name, out, now);
            }
        }
    }
}

impl Drop for ShellLanes {
    /// Every lane is told first, then each is waited for against one
    /// deadline, so two lanes stuck in the shell cost one wait, not two.
    fn drop(&mut self) {
        self.signal_stop();
        self.finish_by(Instant::now() + STOP_DEADLINE);
    }
}

/// What a job no lane will serve is answered with: a picked picture is
/// refused as unreadable, anything else has no icon.
fn unserved(job: ImageryJob) -> ImageryOutcome {
    let result = match job.work {
        ImageryWork::Import { .. } => ImageryResult::Imported(Err(refusal_phrase(PictureRefusal::Unreadable))),
        _ => ImageryResult::Pixels(IconResult::Unavailable),
    };
    ImageryOutcome { job, result }
}

/// Note `out`, which `lane` holds, as slow once it has been out
/// `SLOW_AFTER`: the first time in `slow` and the icon trace, then by how
/// long it has been out since.
fn note_if_slow(slow: &mut Vec<SlowJob>, lane: &str, out: &mut Outstanding, now: Instant) {
    let out_for = now.saturating_duration_since(out.handed);
    if out_for < SLOW_AFTER {
        return;
    }
    let key = out.job.key;
    if std::mem::replace(&mut out.slow, true) {
        if let Some(noted) = slow.iter_mut().rev().find(|noted| noted.key == key) {
            noted.out_for = out_for;
        }
        return;
    }
    icon_trace::slow(lane, out_for, out.traced_source.as_deref());
    slow.retain(|noted| noted.key != key);
    if slow.len() >= SLOW_KEPT {
        slow.remove(0);
    }
    slow.push(SlowJob { key, out_for });
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{ImageryJob, ImageryResult, ImageryWork, Outstanding, Priority, SLOW_AFTER, SLOW_KEPT, SlowJob, note_if_slow, unserved};
    use crate::platform::IconResult;
    use std::time::{Duration, Instant};

    fn out(key: u64, handed: Instant) -> Outstanding {
        let job = ImageryJob { key, work: ImageryWork::AccountPicture { size: (1, 1) } };
        Outstanding { job, priority: Priority::Bar, handed, slow: false, traced_source: None }
    }

    #[test]
    fn a_job_out_past_the_limit_is_noted_once_and_then_by_how_long_it_was_out() {
        assert_eq!(SLOW_AFTER, Duration::from_millis(1500));
        let handed = Instant::now();
        let mut slow = Vec::new();
        let mut held = out(7, handed);
        note_if_slow(&mut slow, "imagery", &mut held, handed + Duration::from_millis(1499));
        assert!(slow.is_empty() && !held.slow, "not yet slow");
        note_if_slow(&mut slow, "imagery", &mut held, handed + SLOW_AFTER);
        assert_eq!(slow, [SlowJob { key: 7, out_for: SLOW_AFTER }]);
        note_if_slow(&mut slow, "imagery", &mut held, handed + Duration::from_secs(15));
        assert_eq!(slow, [SlowJob { key: 7, out_for: Duration::from_secs(15) }], "one note, kept up to date");
        note_if_slow(&mut slow, "imagery-2", &mut out(7, handed), handed + Duration::from_secs(2));
        assert_eq!(slow, [SlowJob { key: 7, out_for: Duration::from_secs(2) }], "asked again, the newer note replaces it");
    }

    #[test]
    fn the_slow_notes_keep_the_latest_up_to_their_cap() {
        let handed = Instant::now();
        let mut slow = Vec::new();
        for key in 0..SLOW_KEPT as u64 + 3 {
            note_if_slow(&mut slow, "imagery", &mut out(key, handed), handed + SLOW_AFTER);
        }
        assert_eq!(slow.len(), SLOW_KEPT);
        assert_eq!(slow.first().map(|noted| noted.key), Some(3), "the oldest went first");
    }

    #[test]
    fn a_job_no_lane_serves_has_no_icon_and_a_picked_picture_is_refused() {
        assert!(matches!(unserved(out(1, Instant::now()).job).result, ImageryResult::Pixels(IconResult::Unavailable)));
        let import = ImageryWork::Import { path: "a.png".into(), folder: "images".into(), longest_side: 64 };
        assert!(matches!(unserved(ImageryJob { key: 0, work: import }).result, ImageryResult::Imported(Err(_))));
    }
}
