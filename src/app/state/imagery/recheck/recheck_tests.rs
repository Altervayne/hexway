//! Rechecks applied on the UI thread, over scratch folders and fake shells:
//! an unchanged stamp asks nothing and draws nothing, a changed one reads
//! the icon in full and replaces it once, the same pixels only restamp, a
//! due weekly check reads in full, a stamp that cannot be read changes
//! nothing, a replacement drops an older pack answer, and a key keeps one
//! recheck queued however often it is trimmed and drawn again.

// -- Std Imports --
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::sync::mpsc::{Receiver, channel};
use std::time::Instant;

// -- Crate Imports --
use super::super::cache_keeper::{CacheAnswer, CacheInput};
use super::super::icon_cache_worker::CacheLink;
use super::super::job_queue::Priority;
use super::super::pack_route::PackRoute;
use super::lane_work::{LaneAnswer, LaneJob, serve_lane};
use super::{FullWhy, NO_STAMP, PackageNames, RecheckJob, RecheckLane, Rechecked, StampOf, StoredCheck, Verdict, read_stamp};
use crate::app::loop_worker::LoopInput;
use crate::app::request_worker::outcome_queue;
use crate::app::state::imagery_work::{ImageryJob, ImageryOutcome, ImageryResult, ImageryWork};
use crate::config::content_hash;
use crate::config::scratch::ScratchDirectory;
use crate::platform::{IconPass, IconResult, IconSource, ImagePixels};

/// A shortcut app's icon, its target `target`.
pub(super) fn shortcut_job(key: u64, target: &Path) -> ImageryJob {
    let link_target = Some(target.display().to_string());
    ImageryJob { key, work: ImageryWork::Icon { source: IconSource::App("Contoso.Tool".into()), pixels: 2, pass: IconPass::Cached, link_target } }
}

pub(super) fn packaged_job(key: u64) -> ImageryJob {
    let source = IconSource::App("Contoso.Notes_8wekyb3d8bbwe!App".into());
    ImageryJob { key, work: ImageryWork::Icon { source, pixels: 2, pass: IconPass::Cached, link_target: None } }
}

pub(super) fn image(fill: u8) -> ImagePixels {
    ImagePixels::new(2, 2, vec![fill; 16]).expect("2 by 2")
}

pub(super) fn no_packages(family: &str) -> Option<Vec<String>> {
    panic!("{family} was asked for")
}

/// A scratch target and the stamp it reads as now.
pub(super) fn target(scratch: &ScratchDirectory) -> (PathBuf, [u64; 2]) {
    let file = scratch.write("tool.exe", b"tool");
    let stamp = read_stamp(&StampOf::File(file.display().to_string()), no_packages).expect("a file's stamp reads");
    (file, stamp)
}

/// A route whose link goes nowhere: what it sends is read back here.
pub(super) fn route() -> (PackRoute, Receiver<LoopInput<CacheInput>>, CacheLink) {
    let (inputs, sent) = channel();
    let (answers, ended) = (outcome_queue(), Arc::new(AtomicBool::new(false)));
    let link = CacheLink { inputs: inputs.clone(), answers: Arc::clone(&answers), ended: Arc::clone(&ended) };
    (PackRoute::new(Some(link)), sent, CacheLink { inputs, answers, ended })
}

/// The generation of the next lookup sent.
fn looked_up(sent: &Receiver<LoopInput<CacheInput>>) -> u64 {
    sent.try_iter()
        .find_map(|input| match input {
            LoopInput::Work(CacheInput::LookUp { generation, .. }) => Some(generation),
            _ => None,
        })
        .expect("looked up")
}

/// `job` drawn from the pack, which keeps `stored` of it: its recheck.
pub(super) fn drawn(route: &mut PackRoute, sent: &Receiver<LoopInput<CacheInput>>, link: &CacheLink, job: &ImageryJob, stored: StoredCheck) -> RecheckJob {
    let start = Instant::now();
    assert!(route.look_up(job.clone(), Priority::Bar, start).is_none(), "held for the pack");
    let generation = looked_up(sent);
    let answer = CacheAnswer { key: job.key, generation, found: Some(image(1)), check: Some(stored) };
    link.answers.lock().expect("the answers lock").push(answer);
    let mut taken = route.take(&|_| false, start);
    assert_eq!(taken.hits.len(), 1, "drawn from the pack");
    let recheck = taken.rechecks.pop().expect("a recheck");
    assert!(taken.rechecks.is_empty());
    assert!(matches!(recheck.job.work, ImageryWork::Icon { pass: IconPass::Full, .. }), "a full pass");
    recheck
}

/// Serve `recheck` on a shell that answers `fill`'s pixels, or no icon;
/// returns the answer and the shell calls made.
fn rechecked(recheck: RecheckJob, fill: Option<u8>, packages: PackageNames) -> (Rechecked, usize) {
    let mut calls = 0;
    let mut shell = |job: ImageryJob, _: &AtomicBool| {
        calls += 1;
        let result = fill.map_or(IconResult::Unavailable, |fill| IconResult::Pixels(image(fill)));
        ImageryOutcome { job, result: ImageryResult::Pixels(result) }
    };
    let LaneAnswer::Rechecked(answer) = serve_lane(LaneJob::Recheck(recheck), &AtomicBool::new(false), &mut shell, packages) else {
        panic!("a recheck answers as one");
    };
    (answer, calls)
}

/// A `Checked` input's stamp and whether it was a full check.
type SentCheck = (Option<[u64; 2]>, bool);

/// The `Checked` inputs sent, and the keys stored with their stamps.
fn sent_after(sent: &Receiver<LoopInput<CacheInput>>) -> (Vec<SentCheck>, Vec<(u64, [u64; 2])>) {
    let (mut checked, mut stored) = (Vec::new(), Vec::new());
    for input in sent.try_iter() {
        match input {
            LoopInput::Work(CacheInput::Checked { stamp, fully, .. }) => checked.push((stamp, fully)),
            LoopInput::Work(CacheInput::Store { key, stamp, .. }) => stored.push((key, stamp)),
            _ => {}
        }
    }
    (checked, stored)
}

#[test]
fn an_unchanged_stamp_asks_the_shell_nothing_and_draws_nothing() {
    let scratch = ScratchDirectory::new("recheck_same");
    let (file, stamp) = target(&scratch);
    let (mut route, sent, link) = route();
    let recheck = drawn(&mut route, &sent, &link, &shortcut_job(7, &file), StoredCheck { stamp, content_hash: 0, full_due: false });
    let (answer, calls) = rechecked(recheck, Some(1), no_packages);
    assert_eq!((&answer.verdict, calls), (&Verdict::Same, 0), "no shell call");
    assert!(route.rechecked(vec![answer], &|_| true).is_empty(), "no repaint");
    assert_eq!(sent_after(&sent), (vec![(None, false)], vec![]), "a touch only");
}

#[test]
fn a_changed_stamp_reads_in_full_and_replaces_the_icon_once() {
    let scratch = ScratchDirectory::new("recheck_changed");
    let (file, stamp) = target(&scratch);
    let (mut route, sent, link) = route();
    let stored = StoredCheck { stamp: [stamp[0] + 1, stamp[1]], content_hash: content_hash(image(1).bytes()), full_due: false };
    let recheck = drawn(&mut route, &sent, &link, &shortcut_job(7, &file), stored);
    let (answer, calls) = rechecked(recheck.clone(), Some(2), no_packages);
    assert_eq!(answer.verdict, Verdict::Replaced { image: image(2), stamp, why: FullWhy::Stamp });
    assert_eq!(calls, 1);
    let redraw = route.rechecked(vec![answer], &|key| key == 7);
    let replaced = matches!(&redraw[..], [ImageryOutcome { job, result: ImageryResult::Pixels(IconResult::Pixels(pixels)) }] if job.key == 7 && *pixels == image(2));
    assert!(replaced, "one repaint, with the new pixels: never a blank");
    assert_eq!(sent_after(&sent), (vec![], vec![(7, stamp)]), "stored under the same key");
    let again = Rechecked { job: recheck.job, generation: recheck.generation, verdict: Verdict::Same };
    assert!(route.rechecked(vec![again], &|_| true).is_empty(), "applied once");
    assert_eq!(sent_after(&sent), (vec![], vec![]));
}

#[test]
fn a_replacement_drops_an_older_pack_answer_still_out() {
    let scratch = ScratchDirectory::new("recheck_replaced_generation");
    let (file, stamp) = target(&scratch);
    let (mut route, sent, link) = route();
    let job = shortcut_job(7, &file);
    let stored = StoredCheck { stamp: NO_STAMP, content_hash: content_hash(image(1).bytes()), full_due: false };
    let recheck = drawn(&mut route, &sent, &link, &job, stored);
    let now = Instant::now();
    assert!(route.look_up(job, Priority::Bar, now).is_none(), "asked again, the device rebuilt");
    let generation = looked_up(&sent);
    let (answer, _) = rechecked(recheck, Some(2), no_packages);
    assert!(matches!(answer.verdict, Verdict::Replaced { stamp: read, .. } if read == stamp));
    route.rechecked(vec![answer], &|_| false);
    link.answers.lock().expect("the answers lock").push(CacheAnswer { key: 7, generation, found: Some(image(1)), check: None });
    let taken = route.take(&|_| false, now);
    assert!(taken.hits.is_empty(), "the old pixels never come back");
    assert_eq!(taken.released, [7]);
}

#[test]
fn the_same_pixels_only_restamp_and_a_fresher_shell_answer_wins() {
    let scratch = ScratchDirectory::new("recheck_restamp");
    let (file, stamp) = target(&scratch);
    let (mut route, sent, link) = route();
    let stored = StoredCheck { stamp: NO_STAMP, content_hash: content_hash(image(1).bytes()), full_due: false };
    let (answer, calls) = rechecked(drawn(&mut route, &sent, &link, &shortcut_job(7, &file), stored), Some(1), no_packages);
    assert_eq!((&answer.verdict, calls), (&Verdict::Restamp { stamp, why: FullWhy::Stamp }, 1));
    assert!(route.rechecked(vec![answer], &|_| true).is_empty(), "no repaint");
    assert_eq!(sent_after(&sent), (vec![(Some(stamp), true)], vec![]), "restamped and fully checked");
    let (answer, _) = rechecked(drawn(&mut route, &sent, &link, &shortcut_job(8, &file), stored), Some(2), no_packages);
    let shell = ImageryOutcome { job: ImageryJob { key: 8, work: answer.job.work.clone() }, result: ImageryResult::Pixels(IconResult::Pixels(image(3))) };
    route.keep(&[shell], &[]);
    sent_after(&sent);
    assert!(route.rechecked(vec![answer], &|_| true).is_empty(), "the shell answered since: stale");
    assert_eq!(sent_after(&sent), (vec![], vec![]));
}

#[test]
fn a_due_weekly_check_reads_in_full_under_an_unchanged_stamp() {
    let scratch = ScratchDirectory::new("recheck_week");
    let (file, stamp) = target(&scratch);
    let (mut route, sent, link) = route();
    let stored = StoredCheck { stamp, content_hash: content_hash(image(1).bytes()), full_due: true };
    let (answer, calls) = rechecked(drawn(&mut route, &sent, &link, &shortcut_job(7, &file), stored), Some(1), no_packages);
    assert_eq!((&answer.verdict, calls), (&Verdict::Restamp { stamp, why: FullWhy::Week }, 1));
}

#[test]
fn a_changed_stamp_whose_source_gives_no_icon_leaves_the_pack_as_it_is() {
    let scratch = ScratchDirectory::new("recheck_unread");
    let (file, _) = target(&scratch);
    let (mut route, sent, link) = route();
    let stored = StoredCheck { stamp: NO_STAMP, content_hash: 0, full_due: false };
    let (answer, calls) = rechecked(drawn(&mut route, &sent, &link, &shortcut_job(7, &file), stored), None, no_packages);
    assert_eq!((&answer.verdict, calls), (&Verdict::Unread { why: FullWhy::Stamp }, 1));
    assert!(route.rechecked(vec![answer], &|_| true).is_empty(), "no repaint");
    assert_eq!(sent_after(&sent), (vec![], vec![]), "the old stamp stands");
}

#[test]
fn package_names_that_cannot_be_read_change_nothing() {
    let (mut route, sent, link) = route();
    let stored = StoredCheck { stamp: [2, 9], content_hash: 0, full_due: true };
    let (answer, calls) = rechecked(drawn(&mut route, &sent, &link, &packaged_job(7), stored), Some(1), |_| None);
    assert_eq!((&answer.verdict, calls), (&Verdict::Unstamped, 0), "neither changed nor read in full");
    assert!(route.rechecked(vec![answer], &|_| true).is_empty());
    assert_eq!(sent_after(&sent), (vec![], vec![]), "no restamp to no stamp");
}

#[test]
fn repeated_trims_leave_one_recheck_and_a_trim_takes_it_away() {
    let scratch = ScratchDirectory::new("recheck_dedupe");
    let (file, stamp) = target(&scratch);
    let (mut route, sent, link) = route();
    let mut lane = RecheckLane::unstarted();
    let job = shortcut_job(7, &file);
    let stored = StoredCheck { stamp, content_hash: 0, full_due: false };
    let mut last = 0;
    for _ in 0..3 {
        let recheck = drawn(&mut route, &sent, &link, &job, stored);
        last = recheck.generation;
        lane.queue_recheck(recheck.clone());
        lane.queue_recheck(recheck);
        assert_eq!(route.forget(&[7]), Vec::<u64>::new(), "trimmed from Start's view");
    }
    assert_eq!(lane.queued_rechecks(), [(7, last)], "one, the latest");
    assert_eq!(lane.forget(&[7]), Vec::<u64>::new(), "no slow job waited");
    assert!(lane.queued_rechecks().is_empty());
}
