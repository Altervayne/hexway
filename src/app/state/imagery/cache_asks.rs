//! The jobs waiting on the UI thread for the icon pack's answer, and the
//! generations that keep a late answer from overwriting a fresher one. Each
//! lookup carries a generation from one counter, and each shell answer
//! applied for a key while its lookup is out takes the next one, so an
//! answer from the pack asked before the shell answered is older and is
//! dropped. A key waits once: an ask for a key already waiting only moves
//! it up. A shell answer is noted only while its key waits, and let go with
//! the wait, so the notes never outgrow the waits. An icon drawn from the
//! pack takes a generation too, which its recheck carries: a shell answer
//! applied since makes the recheck's answer stale.

// -- Std Imports --
use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::super::imagery_work::ImageryJob;
use super::job_queue::Priority;

/// The most keys noted as drawn from the pack and not checked since, and
/// the most noted as checked; past it, a key is not noted.
pub(super) const UNVERIFIED_KEPT: usize = 4096;

/// A job waiting for the pack's answer.
struct Waiting {
    job: ImageryJob,
    priority: Priority,
    generation: u64,
    /// When its lookup was sent.
    asked_at: Instant,
}

#[derive(Default)]
pub(in crate::app::state) struct CacheAsks {
    waiting: Vec<Waiting>,
    /// The last generation handed out.
    generation: u64,
    /// The generation at which a waiting key's latest shell answer was
    /// applied.
    shell_answered: HashMap<u64, u64>,
    /// Keys drawn from the pack and not read from their source since, with
    /// the generation their recheck carries.
    unverified: HashMap<u64, u64>,
    /// Keys read from their source or rechecked this run: drawn from the
    /// pack again, they are not checked again.
    checked: HashSet<u64>,
}

impl CacheAsks {
    fn next_generation(&mut self) -> u64 {
        self.generation += 1;
        self.generation
    }

    /// Whether a job for `key` waits.
    pub(in crate::app::state) fn waits(&self, key: u64) -> bool {
        self.waiting.iter().any(|waiting| waiting.job.key == key)
    }

    /// Hold `job`, wanted at `priority` and asked at `now`, until the pack
    /// answers; returns the generation its lookup carries.
    pub(in crate::app::state) fn hold(&mut self, job: ImageryJob, priority: Priority, now: Instant) -> u64 {
        let generation = self.next_generation();
        self.waiting.push(Waiting { job, priority, generation, asked_at: now });
        generation
    }

    /// Move the job under `key`, while it waits, up to `priority`.
    pub(in crate::app::state) fn promote(&mut self, key: u64, priority: Priority) {
        for waiting in self.waiting.iter_mut().filter(|waiting| waiting.job.key == key) {
            waiting.priority = waiting.priority.min(priority);
        }
    }

    /// The pack answered `key` for the lookup of `generation`: the job that
    /// waited for it and its rank, or `None` when no job waits under that
    /// generation.
    pub(in crate::app::state) fn answered(&mut self, key: u64, generation: u64) -> Option<(ImageryJob, Priority)> {
        let at = self.waiting.iter().position(|waiting| waiting.job.key == key && waiting.generation == generation)?;
        let waiting = self.waiting.remove(at);
        self.shell_answered.remove(&key);
        Some((waiting.job, waiting.priority))
    }

    /// Whether the shell answered `key` after the lookup of `generation`
    /// was asked, so the pack's answer is older than what was applied. Asked
    /// before the answer is taken back.
    pub(in crate::app::state) fn superseded(&self, key: u64, generation: u64) -> bool {
        self.shell_answered.get(&key).is_some_and(|answered| *answered > generation)
    }

    /// A shell answer for `key` is applied now: it is read from its source,
    /// so a recheck still out for it is older and is dropped.
    pub(in crate::app::state) fn shell_answer(&mut self, key: u64) {
        self.unverified.remove(&key);
        self.note_checked(key);
        if self.waits(key) {
            let generation = self.next_generation();
            self.shell_answered.insert(key, generation);
        }
    }

    /// The icon under `key` is drawn from the pack, not yet checked against
    /// its source: the generation its recheck carries, or `None` when one is
    /// out already, it was checked this run, or the notes are full.
    pub(in crate::app::state) fn drawn_from_pack(&mut self, key: u64) -> Option<u64> {
        if self.unverified.contains_key(&key) || self.checked.contains(&key) || self.unverified.len() >= UNVERIFIED_KEPT {
            return None;
        }
        let generation = self.next_generation();
        self.unverified.insert(key, generation);
        Some(generation)
    }

    /// The recheck of `generation` answered for `key`: whether it is still
    /// the latest word on the key, so it applies. It is taken once.
    pub(in crate::app::state) fn rechecked(&mut self, key: u64, generation: u64) -> bool {
        if self.unverified.get(&key) != Some(&generation) {
            return false;
        }
        self.unverified.remove(&key);
        self.note_checked(key);
        true
    }

    fn note_checked(&mut self, key: u64) {
        if self.checked.len() < UNVERIFIED_KEPT {
            self.checked.insert(key);
        }
    }

    /// Let go of the jobs waiting under `keys`, and of what is noted of
    /// them; returns the keys of the jobs.
    pub(in crate::app::state) fn forget(&mut self, keys: &[u64]) -> Vec<u64> {
        for key in keys {
            self.shell_answered.remove(key);
            self.unverified.remove(key);
        }
        let mut forgotten = Vec::new();
        self.waiting.retain(|waiting| {
            let gone = keys.contains(&waiting.job.key);
            if gone {
                forgotten.push(waiting.job.key);
            }
            !gone
        });
        forgotten
    }

    /// Take the jobs asked `patience` or longer before `now`, with their
    /// ranks, oldest first: their answers are dropped when they come.
    pub(in crate::app::state) fn overdue(&mut self, now: Instant, patience: Duration) -> Vec<(ImageryJob, Priority)> {
        let (late, waiting) = std::mem::take(&mut self.waiting)
            .into_iter()
            .partition(|waiting| now.saturating_duration_since(waiting.asked_at) >= patience);
        self.waiting = waiting;
        late.into_iter()
            .map(|waiting: Waiting| {
                self.shell_answered.remove(&waiting.job.key);
                (waiting.job, waiting.priority)
            })
            .collect()
    }

    /// When the oldest job waiting runs out of `patience`.
    pub(in crate::app::state) fn next_overdue(&self, patience: Duration) -> Option<Instant> {
        self.waiting.iter().map(|waiting| waiting.asked_at + patience).min()
    }

    /// Take every waiting job with its rank, oldest first.
    pub(in crate::app::state) fn take_all(&mut self) -> Vec<(ImageryJob, Priority)> {
        self.shell_answered.clear();
        self.waiting.drain(..).map(|waiting| (waiting.job, waiting.priority)).collect()
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{CacheAsks, ImageryJob, Priority, UNVERIFIED_KEPT};
    use crate::app::state::imagery_work::ImageryWork;
    use std::time::{Duration, Instant};

    fn job(key: u64) -> ImageryJob {
        ImageryJob { key, work: ImageryWork::AccountPicture { size: (1, 1) } }
    }

    #[test]
    fn an_answer_takes_back_the_job_of_its_own_generation_only() {
        let mut asks = CacheAsks::default();
        let generation = asks.hold(job(7), Priority::Prefetch, Instant::now());
        assert!(asks.waits(7));
        asks.promote(7, Priority::Bar);
        asks.promote(7, Priority::InView);
        assert!(asks.answered(7, generation + 1).is_none(), "an answer to another lookup");
        let (back, priority) = asks.answered(7, generation).expect("the job waited");
        assert_eq!((back.key, priority), (7, Priority::Bar), "moved up, never down");
        assert!(!asks.waits(7) && asks.answered(7, generation).is_none(), "taken once");
    }

    #[test]
    fn a_shell_answer_applied_after_the_lookup_supersedes_the_pack_s_answer() {
        let mut asks = CacheAsks::default();
        asks.shell_answer(7);
        let generation = asks.hold(job(7), Priority::Bar, Instant::now());
        assert!(!asks.superseded(7, generation), "the shell answered before the lookup");
        asks.shell_answer(7);
        assert!(asks.superseded(7, generation), "the shell answered while the lookup was out");
        assert!(!asks.superseded(8, generation), "another key");
        asks.answered(7, generation);
        assert!(asks.shell_answered.is_empty(), "the note goes with the wait");
    }

    #[test]
    fn a_recheck_applies_once_and_only_while_no_shell_answer_came_since() {
        let mut asks = CacheAsks::default();
        let generation = asks.drawn_from_pack(7).expect("noted");
        assert_eq!(asks.drawn_from_pack(7), None, "one recheck at a time");
        assert!(!asks.rechecked(7, generation + 1), "another generation");
        assert!(asks.rechecked(7, generation));
        assert!(!asks.rechecked(7, generation), "taken once");
        assert_eq!(asks.drawn_from_pack(7), None, "checked this run");
        let later = asks.drawn_from_pack(8).expect("noted");
        asks.shell_answer(8);
        assert!(!asks.rechecked(8, later), "the shell answered since: the recheck is stale");
        assert_eq!(asks.drawn_from_pack(8), None, "read from its source this run");
    }

    #[test]
    fn the_notes_are_bounded_and_go_with_a_dropped_key() {
        let mut asks = CacheAsks::default();
        (0..UNVERIFIED_KEPT as u64 + 10).for_each(|key| {
            asks.drawn_from_pack(key);
        });
        assert_eq!(asks.unverified.len(), UNVERIFIED_KEPT);
        (0..100).for_each(|key| asks.shell_answer(key));
        assert!(asks.shell_answered.is_empty(), "no key waits: nothing to supersede");
        asks.hold(job(5000), Priority::Bar, Instant::now());
        asks.shell_answer(5000);
        asks.forget(&[100, 5000]);
        assert!(asks.shell_answered.is_empty() && !asks.unverified.contains_key(&100));
    }

    #[test]
    fn a_dropped_key_stops_waiting_and_the_rest_are_taken_in_order() {
        let mut asks = CacheAsks::default();
        let now = Instant::now();
        asks.hold(job(1), Priority::Bar, now);
        asks.hold(job(2), Priority::Prefetch, now);
        asks.hold(job(3), Priority::InView, now);
        assert_eq!(asks.forget(&[2, 9]), [2]);
        let left: Vec<_> = asks.take_all().into_iter().map(|(job, priority)| (job.key, priority)).collect();
        assert_eq!(left, [(1, Priority::Bar), (3, Priority::InView)]);
    }

    #[test]
    fn a_job_waits_out_its_patience_then_is_taken_and_its_answer_finds_nothing() {
        let mut asks = CacheAsks::default();
        let (start, patience) = (Instant::now(), Duration::from_millis(400));
        let first = asks.hold(job(1), Priority::Bar, start);
        asks.hold(job(2), Priority::Bar, start + Duration::from_millis(100));
        assert_eq!(asks.next_overdue(patience), Some(start + patience));
        assert!(asks.overdue(start + Duration::from_millis(399), patience).is_empty());
        let late = asks.overdue(start + patience, patience);
        assert!(matches!(&late[..], [(job, Priority::Bar)] if job.key == 1));
        assert!(asks.answered(1, first).is_none(), "its answer is dropped");
        assert_eq!(asks.next_overdue(patience), Some(start + Duration::from_millis(500)));
    }
}
