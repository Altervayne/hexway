//! The icon pack in front of the shell lanes, on the UI thread. An icon the
//! pack can keep is looked up there first, its job held here (`cache_asks`)
//! until the answer comes, so it is neither lost nor asked twice: a hit is
//! answered as the shell would answer it, unverified; a miss goes to the
//! lanes at its rank. A hit for a key the device already holds, or older
//! than a shell answer applied since it was asked, is dropped. Every image
//! the shell gives for a kept kind is stored; an answer of no icon never
//! is. A lookup the pack has not answered within `PACK_PATIENCE`, the
//! worker busy saving or reading its index, goes to the lanes, and the
//! pack's answer is dropped when it comes. When the cache worker is gone,
//! the jobs still waiting go to the lanes and every later one goes there at
//! once. A hit not checked this run comes back as a recheck for the recheck
//! lane, and the lane's answers are applied here: what it found goes to the
//! pack, and other pixels are drawn in place of the kept ones.

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::super::icon_trace::cache_lines::{self, PackAnswer, RecheckNote};
use super::super::imagery_work::{ImageryJob, ImageryOutcome, ImageryResult, ImageryWork};
use super::cache_asks::CacheAsks;
use super::cache_keeper::{CacheAnswer, CacheInput};
use super::cache_source::{cache_source, pack_asked_first};
use super::icon_cache_worker::CacheLink;
use super::job_queue::Priority;
use super::recheck::{FullWhy, NO_STAMP, RecheckJob, Rechecked, StoredCheck, Verdict, stamp_of};
use crate::platform::{IconPass, IconResult};

/// How long a lookup waits for the pack before its job goes to the lanes.
const PACK_PATIENCE: Duration = Duration::from_millis(400);

pub(in crate::app::state) struct PackRoute {
    link: Option<CacheLink>,
    asks: CacheAsks,
    /// How long a lookup waits for the pack: `PACK_PATIENCE` but in tests.
    patience: Duration,
}

/// What the pack's answers came to.
#[derive(Default)]
pub(in crate::app::state) struct PackTaken {
    /// The hits, answered as the shell would answer them.
    pub(in crate::app::state) hits: Vec<ImageryOutcome>,
    /// The misses, for the shell lanes at their ranks.
    pub(in crate::app::state) misses: Vec<(ImageryJob, Priority)>,
    /// The keys whose wait ended with nothing to draw: the device holds a
    /// fresher image already.
    pub(in crate::app::state) released: Vec<u64>,
    /// The hits to check against their sources.
    pub(in crate::app::state) rechecks: Vec<RecheckJob>,
}

impl PackRoute {
    /// A route through `link`, or straight to the lanes without one.
    pub(in crate::app::state) fn new(link: Option<CacheLink>) -> PackRoute {
        PackRoute { link, asks: CacheAsks::default(), patience: PACK_PATIENCE }
    }

    /// This route, its lookups waiting `patience` for the pack: for a test
    /// on real threads, which a busy machine may slow past `PACK_PATIENCE`.
    #[cfg(test)]
    pub(in crate::app::state) fn with_patience(self, patience: Duration) -> PackRoute {
        PackRoute { patience, ..self }
    }

    /// Ask the pack for `job`, wanted at `priority`, before the shell, at
    /// `now`. The job comes back when it goes to the lanes instead: its icon
    /// is never kept, it is a full pass after a miss, or the cache worker is
    /// gone.
    pub(in crate::app::state) fn look_up(&mut self, job: ImageryJob, priority: Priority, now: Instant) -> Option<ImageryJob> {
        let (Some(link), Some(source)) = (&self.link, pack_asked_first(&job.work)) else {
            return Some(job);
        };
        if self.asks.waits(job.key) {
            self.asks.promote(job.key, priority);
            return None;
        }
        let key = job.key;
        let generation = self.asks.hold(job, priority, now);
        if link.send(CacheInput::LookUp { key, source: source.hash, generation }) {
            return None;
        }
        self.asks.answered(key, generation).map(|(job, _)| job)
    }

    /// Whether a job under `key` waits for the pack.
    pub(in crate::app::state) fn waits(&self, key: u64) -> bool {
        self.asks.waits(key)
    }

    /// Move the job under `key`, while it waits for the pack, up to
    /// `priority`.
    pub(in crate::app::state) fn promote(&mut self, key: u64, priority: Priority) {
        self.asks.promote(key, priority);
    }

    /// Let go of the jobs waiting for the pack under `keys`; returns their
    /// keys.
    pub(in crate::app::state) fn forget(&mut self, keys: &[u64]) -> Vec<u64> {
        self.asks.forget(keys)
    }

    /// Note the shell's `outcomes` before they are applied: each image or
    /// answer of no icon for a kept kind supersedes the lookups asked
    /// before it, and each image is stored with its source's stamp from
    /// `stamps`, by key, read on the lane that read it.
    pub(in crate::app::state) fn keep(&mut self, outcomes: &[ImageryOutcome], stamps: &[(u64, [u64; 2])]) {
        for ImageryOutcome { job, result } in outcomes {
            let ImageryResult::Pixels(result @ (IconResult::Pixels(_) | IconResult::Unavailable)) = result else {
                continue;
            };
            let Some(source) = cache_source(&job.work) else {
                continue;
            };
            self.asks.shell_answer(job.key);
            let (IconResult::Pixels(image), ImageryWork::Icon { pixels, .. }, Some(link)) = (result, &job.work, &self.link) else {
                continue;
            };
            let stamp = stamps.iter().find(|(key, _)| *key == job.key).map_or(NO_STAMP, |(_, stamp)| *stamp);
            let store = CacheInput::Store { key: job.key, source, pixels: *pixels, image: image.clone(), stamp };
            if link.send(store) {
                cache_lines::stored(job);
            }
        }
    }

    /// Apply the recheck lane's `answers`: each still the latest word on its
    /// key tells the pack what it found, and other pixels are kept under the
    /// same key; they come back as answers to draw when `holds` says the
    /// device holds the key's image, which they replace in place.
    pub(in crate::app::state) fn rechecked(&mut self, answers: Vec<Rechecked>, holds: &dyn Fn(u64) -> bool) -> Vec<ImageryOutcome> {
        let mut redraw = Vec::new();
        for Rechecked { job, generation, verdict } in answers {
            if !self.asks.rechecked(job.key, generation) {
                cache_lines::recheck(&job, RecheckNote::Stale);
                continue;
            }
            let full = |why: &FullWhy| RecheckNote::Full { stamp_changed: *why == FullWhy::Stamp };
            match verdict {
                Verdict::Same => {
                    cache_lines::recheck(&job, RecheckNote::Same);
                    self.send(CacheInput::Checked { key: job.key, stamp: None, fully: false });
                }
                Verdict::Restamp { stamp, why } => {
                    cache_lines::recheck(&job, full(&why));
                    cache_lines::recheck(&job, RecheckNote::Restamp);
                    self.send(CacheInput::Checked { key: job.key, stamp: Some(stamp), fully: true });
                }
                Verdict::Replaced { image, stamp, why } => {
                    cache_lines::recheck(&job, full(&why));
                    cache_lines::recheck(&job, RecheckNote::Replaced);
                    let (Some(source), ImageryWork::Icon { pixels, .. }) = (cache_source(&job.work), &job.work) else {
                        continue;
                    };
                    self.send(CacheInput::Store { key: job.key, source, pixels: *pixels, image: image.clone(), stamp });
                    // A pack lookup still out for the key is older: dropped.
                    self.asks.shell_answer(job.key);
                    if holds(job.key) {
                        redraw.push(ImageryOutcome { job, result: ImageryResult::Pixels(IconResult::Pixels(image)) });
                    }
                }
                Verdict::Unread { why } => {
                    cache_lines::recheck(&job, full(&why));
                    cache_lines::recheck(&job, RecheckNote::Unread);
                }
                Verdict::Unstamped => cache_lines::recheck(&job, RecheckNote::Unstamped),
            }
        }
        redraw
    }

    fn send(&self, input: CacheInput) {
        if let Some(link) = &self.link {
            link.send(input);
        }
    }

    /// When the oldest lookup still out runs out of patience.
    pub(in crate::app::state) fn next_overdue(&self) -> Option<Instant> {
        self.asks.next_overdue(self.patience)
    }

    /// Take the pack's answers at `now`, and the jobs it kept waiting too
    /// long as misses; `holds` says whether the device holds a key's image
    /// already.
    pub(in crate::app::state) fn take(&mut self, holds: &dyn Fn(u64) -> bool, now: Instant) -> PackTaken {
        let mut taken = PackTaken::default();
        let Some(link) = &self.link else {
            return taken;
        };
        // Seen before the answers are taken: the worker's last answers are
        // queued before it ends.
        let ended = link.has_ended();
        for CacheAnswer { key, generation, found, check } in link.take() {
            let superseded = self.asks.superseded(key, generation);
            let Some((job, priority)) = self.asks.answered(key, generation) else {
                continue;
            };
            if holds(key) || superseded {
                cache_lines::answered(&job, PackAnswer::Stale);
                taken.released.push(key);
                continue;
            }
            match found {
                Some(image) => {
                    cache_lines::answered(&job, PackAnswer::Hit);
                    if let Some(stored) = check
                        && let Some(generation) = self.asks.drawn_from_pack(key)
                    {
                        taken.rechecks.extend(recheck_job(&job, generation, stored));
                    }
                    taken.hits.push(ImageryOutcome { job, result: ImageryResult::Pixels(IconResult::Pixels(image)) });
                }
                None => {
                    cache_lines::answered(&job, PackAnswer::Miss);
                    taken.misses.push((job, priority));
                }
            }
        }
        for (job, priority) in self.asks.overdue(now, self.patience) {
            cache_lines::answered(&job, PackAnswer::Late);
            taken.misses.push((job, priority));
        }
        if ended {
            taken.misses.extend(self.asks.take_all());
            self.link = None;
        }
        taken
    }
}

/// The recheck of `job`, drawn from the pack at `generation` and kept as
/// `stored`: its icon's full pass, or `None` for work that is not an icon.
fn recheck_job(job: &ImageryJob, generation: u64, stored: StoredCheck) -> Option<RecheckJob> {
    let ImageryWork::Icon { source, pixels, link_target, .. } = &job.work else {
        return None;
    };
    let work = ImageryWork::Icon { source: source.clone(), pixels: *pixels, pass: IconPass::Full, link_target: link_target.clone() };
    let stamp_of = stamp_of(&work);
    Some(RecheckJob { job: ImageryJob { key: job.key, work }, generation, stored, stamp_of })
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{CacheAnswer, CacheInput, CacheLink, ImageryJob, ImageryOutcome, ImageryResult, ImageryWork, PACK_PATIENCE, PackRoute, Priority};
    use std::time::{Duration, Instant};
    use crate::app::loop_worker::LoopInput;
    use crate::app::request_worker::outcome_queue;
    use crate::platform::{ForeignWindow, IconPass, IconResult, IconSource, ImagePixels};
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::mpsc::{Receiver, channel};

    /// A route whose link goes nowhere: what it sends is read back here,
    /// and answers are put in by hand.
    fn route() -> (PackRoute, Receiver<LoopInput<CacheInput>>, CacheLink) {
        let (inputs, sent) = channel();
        let (answers, ended) = (outcome_queue(), Arc::new(AtomicBool::new(false)));
        let link = CacheLink { inputs: inputs.clone(), answers: Arc::clone(&answers), ended: Arc::clone(&ended) };
        (PackRoute::new(Some(link)), sent, CacheLink { inputs, answers, ended })
    }

    fn app_job(key: u64, pass: IconPass) -> ImageryJob {
        ImageryJob { key, work: ImageryWork::Icon { source: IconSource::App("Contoso.App".into()), pixels: 2, pass, link_target: None } }
    }

    fn image() -> ImagePixels {
        ImagePixels::new(2, 2, vec![9; 16]).expect("2 by 2")
    }

    fn pixels(job: ImageryJob, result: IconResult) -> ImageryOutcome {
        ImageryOutcome { job, result: ImageryResult::Pixels(result) }
    }

    /// The generation of each lookup sent.
    fn lookups(sent: &Receiver<LoopInput<CacheInput>>) -> Vec<(u64, u64)> {
        sent.try_iter()
            .filter_map(|input| match input {
                LoopInput::Work(CacheInput::LookUp { key, generation, .. }) => Some((key, generation)),
                _ => None,
            })
            .collect()
    }

    fn answer(link: &CacheLink, key: u64, generation: u64, found: Option<ImagePixels>) {
        link.answers.lock().unwrap().push(CacheAnswer { key, generation, found, check: None });
    }

    #[test]
    fn a_kept_kind_waits_for_the_pack_once_and_other_work_goes_to_the_lanes() {
        let (mut route, sent, _link) = route();
        let start = Instant::now();
        assert!(route.look_up(app_job(7, IconPass::Cached), Priority::Prefetch, start).is_none(), "held for the pack");
        assert!(route.look_up(app_job(7, IconPass::Cached), Priority::Bar, start).is_none(), "asked again, not doubled");
        assert_eq!(lookups(&sent).len(), 1);
        assert!(route.look_up(app_job(8, IconPass::Full), Priority::Bar, start).is_some(), "a full pass follows a miss");
        let window = ImageryJob { key: 9, work: ImageryWork::WindowIcon { window: ForeignWindow::for_test(1, 7), pixels: 2 } };
        assert!(route.look_up(window, Priority::Bar, start).is_some(), "a window's own icon is never kept");
        assert!(lookups(&sent).is_empty());
    }

    #[test]
    fn a_hit_is_answered_as_the_shell_would_and_a_miss_goes_to_the_lanes_at_its_rank() {
        let (mut route, sent, link) = route();
        let start = Instant::now();
        route.look_up(app_job(7, IconPass::Cached), Priority::Bar, start);
        route.look_up(app_job(8, IconPass::Cached), Priority::Prefetch, start);
        route.promote(8, Priority::InView);
        let asked = lookups(&sent);
        answer(&link, 7, asked[0].1, Some(image()));
        answer(&link, 8, asked[1].1, None);
        let taken = route.take(&|_| false, start);
        assert!(matches!(&taken.hits[..], [ImageryOutcome { job, result: ImageryResult::Pixels(IconResult::Pixels(_)) }] if job.key == 7));
        assert!(matches!(&taken.misses[..], [(job, Priority::InView)] if job.key == 8));
        assert!(taken.released.is_empty());
        answer(&link, 7, asked[0].1, Some(image()));
        assert!(route.take(&|_| false, start).hits.is_empty(), "an answer comes once");
    }

    #[test]
    fn a_pack_answer_older_than_the_shell_s_or_for_a_held_key_is_dropped() {
        let (mut route, sent, link) = route();
        let start = Instant::now();
        route.look_up(app_job(7, IconPass::Cached), Priority::Bar, start);
        route.look_up(app_job(8, IconPass::Cached), Priority::Bar, start);
        let asked = lookups(&sent);
        route.keep(&[pixels(app_job(7, IconPass::Full), IconResult::Pixels(image()))], &[]);
        answer(&link, 7, asked[0].1, Some(image()));
        answer(&link, 8, asked[1].1, Some(image()));
        let taken = route.take(&|key| key == 8, start);
        assert!(taken.hits.is_empty(), "neither overwrites what the device has");
        assert_eq!(taken.released, [7, 8]);
    }

    #[test]
    fn only_the_images_of_kept_kinds_are_stored_never_an_answer_of_no_icon() {
        let (mut route, sent, _link) = route();
        let window = ImageryJob { key: 9, work: ImageryWork::WindowIcon { window: ForeignWindow::for_test(1, 7), pixels: 2 } };
        let picture = ImageryJob { key: 10, work: ImageryWork::AccountPicture { size: (2, 2) } };
        route.keep(&[
            pixels(window, IconResult::Pixels(image())),
            pixels(picture, IconResult::Pixels(image())),
            pixels(app_job(11, IconPass::Full), IconResult::Unavailable),
            pixels(app_job(12, IconPass::Cached), IconResult::NotCached),
            pixels(app_job(13, IconPass::Full), IconResult::Pixels(image())),
            pixels(app_job(14, IconPass::Full), IconResult::Pixels(image())),
        ], &[(13, [4, 5])]);
        let stored: Vec<(u64, [u64; 2])> = sent
            .try_iter()
            .filter_map(|input| match input {
                LoopInput::Work(CacheInput::Store { key, stamp, .. }) => Some((key, stamp)),
                _ => None,
            })
            .collect();
        assert_eq!(stored, [(13, [4, 5]), (14, [0, 0])], "stored with the stamp the lane read, or none");
    }

    #[test]
    fn a_dropped_key_s_answer_is_ignored_and_an_ended_worker_hands_the_rest_to_the_lanes() {
        let (mut route, sent, link) = route();
        let start = Instant::now();
        route.look_up(app_job(7, IconPass::Cached), Priority::Bar, start);
        route.look_up(app_job(8, IconPass::Cached), Priority::InView, start);
        let asked = lookups(&sent);
        assert_eq!(route.forget(&[7]), [7]);
        answer(&link, 7, asked[0].1, Some(image()));
        link.ended.store(true, Ordering::SeqCst);
        let taken = route.take(&|_| false, start);
        assert!(taken.hits.is_empty(), "the dropped key draws nothing");
        assert!(matches!(&taken.misses[..], [(job, Priority::InView)] if job.key == 8), "the worker ended: to the lanes");
        assert!(route.look_up(app_job(7, IconPass::Cached), Priority::Bar, start).is_some(), "and every later ask goes there at once");
    }

    #[test]
    fn a_lookup_the_pack_keeps_waiting_goes_to_the_lanes_and_its_late_answer_is_dropped() {
        let (mut route, sent, link) = route();
        let start = Instant::now();
        route.look_up(app_job(7, IconPass::Cached), Priority::InView, start);
        assert_eq!(route.next_overdue(), Some(start + PACK_PATIENCE));
        let asked = lookups(&sent);
        let waited = route.take(&|_| false, start + PACK_PATIENCE - Duration::from_millis(1));
        assert!(waited.misses.is_empty(), "still within patience");
        let late = route.take(&|_| false, start + PACK_PATIENCE);
        assert!(matches!(&late.misses[..], [(job, Priority::InView)] if job.key == 7), "to the lanes at its rank");
        assert_eq!(route.next_overdue(), None);
        answer(&link, 7, asked[0].1, Some(image()));
        let after = route.take(&|_| false, start + PACK_PATIENCE * 2);
        assert!(after.hits.is_empty() && after.misses.is_empty() && after.released.is_empty(), "the late answer is dropped");
    }
}
