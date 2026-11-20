//! The imagery jobs waiting on the UI thread for a shell lane, in the order
//! they go out: what a bar draws first, then what an open surface shows,
//! then what is asked for before it shows. A bar's jobs go in the order they
//! were asked, which is the bar's own order; within the other ranks the
//! newest goes first, so the view that changed last is served soonest. A
//! job asked for again at an earlier rank while it waits moves up to it.

// -- Std Imports --
use std::collections::VecDeque;

/// How soon a job is wanted; an earlier rank goes first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(in crate::app) enum Priority {
    /// What a bar draws, and what the person waits on, such as a picked
    /// picture.
    Bar,
    /// What an open surface shows: Start's page in view, a flyout, Settings.
    InView,
    /// Asked for before it shows: Start's first page while Start is hidden.
    Prefetch,
}

/// The ranks, earliest first.
const RANKS: [Priority; 3] = [Priority::Bar, Priority::InView, Priority::Prefetch];

/// The waiting jobs by their keys, one line per rank.
pub(in crate::app::state) struct JobQueue<Job> {
    ranks: [VecDeque<(u64, Job)>; RANKS.len()],
}

impl<Job> JobQueue<Job> {
    pub(in crate::app::state) fn new() -> JobQueue<Job> {
        JobQueue { ranks: [VecDeque::new(), VecDeque::new(), VecDeque::new()] }
    }

    /// Queue `job`, kept under `key`, at `priority`.
    pub(in crate::app::state) fn push(&mut self, key: u64, job: Job, priority: Priority) {
        self.ranks[priority as usize].push_back((key, job));
    }

    /// The job to go out next, and its rank: of the earliest rank that holds
    /// one, a bar's oldest or another rank's newest.
    pub(in crate::app::state) fn pop(&mut self) -> Option<(Job, Priority)> {
        RANKS.into_iter().zip(&mut self.ranks).find_map(|(priority, jobs)| {
            let next = if priority == Priority::Bar { jobs.pop_front() } else { jobs.pop_back() };
            next.map(|(_, job)| (job, priority))
        })
    }

    /// Move the job under `key`, when it waits at a later rank than
    /// `priority`, up to that rank as its newest.
    pub(in crate::app::state) fn promote(&mut self, key: u64, priority: Priority) {
        let later = &mut self.ranks[priority as usize + 1..];
        let found = later.iter_mut().find_map(|jobs| {
            let at = jobs.iter().position(|(queued, _)| *queued == key)?;
            jobs.remove(at)
        });
        if let Some(entry) = found {
            self.ranks[priority as usize].push_back(entry);
        }
    }

    /// Whether a job waits under `key`, at any rank.
    pub(in crate::app::state) fn contains(&self, key: u64) -> bool {
        self.ranks.iter().any(|jobs| jobs.iter().any(|(queued, _)| *queued == key))
    }

    /// Take out the jobs waiting under `keys`, whatever their rank; returns
    /// the keys taken out.
    pub(in crate::app::state) fn remove(&mut self, keys: &[u64]) -> Vec<u64> {
        let mut removed = Vec::new();
        for jobs in &mut self.ranks {
            jobs.retain(|(key, _)| {
                let gone = keys.contains(key);
                if gone {
                    removed.push(*key);
                }
                !gone
            });
        }
        removed
    }

    /// Whether no job waits.
    pub(in crate::app::state) fn is_empty(&self) -> bool {
        self.ranks.iter().all(VecDeque::is_empty)
    }

    /// Take every waiting job, in the order they would have gone out.
    pub(in crate::app::state) fn take_all(&mut self) -> Vec<Job> {
        std::iter::from_fn(|| self.pop()).map(|(job, _)| job).collect()
    }

    /// How many jobs wait.
    #[cfg(test)]
    pub(in crate::app::state) fn len(&self) -> usize {
        self.ranks.iter().map(VecDeque::len).sum()
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{JobQueue, Priority};

    /// A queue of `jobs`, each kept under its own number.
    fn queue_of(jobs: &[(u64, Priority)]) -> JobQueue<u64> {
        let mut queue = JobQueue::new();
        for &(key, priority) in jobs {
            queue.push(key, key, priority);
        }
        queue
    }

    #[test]
    fn a_bar_s_job_goes_before_what_a_view_shows_and_that_before_a_prefetch() {
        let mut queue = queue_of(&[(1, Priority::Prefetch), (2, Priority::Bar), (3, Priority::InView), (4, Priority::Bar), (5, Priority::Prefetch), (6, Priority::InView)]);
        assert_eq!(queue.len(), 6);
        let order: Vec<_> = std::iter::from_fn(|| queue.pop()).collect();
        let expected = [(2, Priority::Bar), (4, Priority::Bar), (6, Priority::InView), (3, Priority::InView), (5, Priority::Prefetch), (1, Priority::Prefetch)];
        assert_eq!(order, expected, "a bar's in its own order, the newest first within the other ranks");
        assert!(queue.is_empty());
    }

    #[test]
    fn a_job_asked_after_others_went_out_still_goes_by_its_rank() {
        let mut queue = queue_of(&[(1, Priority::Prefetch), (2, Priority::Prefetch)]);
        assert_eq!(queue.pop(), Some((2, Priority::Prefetch)));
        queue.push(3, 3, Priority::Bar);
        assert_eq!(queue.pop(), Some((3, Priority::Bar)), "a bar's icon passes the prefetch still waiting");
        assert_eq!(queue.take_all(), [1]);
        assert_eq!(queue.pop(), None);
    }

    #[test]
    fn a_job_asked_again_at_an_earlier_rank_moves_up_and_never_down() {
        let mut queue = queue_of(&[(1, Priority::Prefetch), (2, Priority::Prefetch), (3, Priority::InView), (4, Priority::Bar)]);
        queue.promote(1, Priority::InView);
        queue.promote(4, Priority::Prefetch);
        queue.promote(9, Priority::Bar);
        assert_eq!(queue.len(), 4, "a key not queued is not added");
        assert_eq!(queue.take_all(), [4, 1, 3, 2], "Start opened: its page moves up as the newest in view; the bar's stays");
        let mut queue = queue_of(&[(1, Priority::Bar), (2, Priority::InView)]);
        queue.promote(2, Priority::Bar);
        assert_eq!(queue.take_all(), [1, 2], "moved up to the bar's rank, it goes after the bar's earlier ones");
    }

    #[test]
    fn a_dropped_key_leaves_the_queue_at_any_rank_and_the_rest_keep_their_order() {
        let mut queue = queue_of(&[(1, Priority::Prefetch), (2, Priority::InView), (3, Priority::Bar), (4, Priority::InView)]);
        assert_eq!(queue.remove(&[1, 4, 9]), [4, 1], "a key not queued is not reported");
        assert_eq!(queue.take_all(), [3, 2]);
    }
}
