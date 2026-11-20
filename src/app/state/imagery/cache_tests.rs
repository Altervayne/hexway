//! The icon pack in front of the shell lanes, on real threads over scratch
//! folders: a hit never reaches a lane, a miss does, a stop saves nothing,
//! a damaged or set-aside pack starts empty, and a save waits for the pack
//! to go quiet. The lanes here are fakes, so nothing reaches the shell.

// -- Std Imports --
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::cache_keeper::{CacheAnswer, CacheInput, CacheKeeper};
use super::cache_source::cache_source;
use super::icon_cache_worker::{CacheLink, CacheSenses, IconCacheWorker, spawn_icon_cache};
use super::imagery_worker::ImageryWorker;
use super::job_queue::Priority;
use super::pack_route::PackRoute;
use super::shell_lanes::ShellLanes;
use crate::app::request_worker::{RequestWorker, ServeOrder, outcome_queue};
use crate::app::state::imagery_work::{ImageryJob, ImageryOutcome, ImageryResult, ImageryWork};
use crate::config::PackEnvironment;
use crate::config::scratch::ScratchDirectory;
use crate::platform::{IconPass, IconResult, IconSource, ImagePixels};

/// How long a test waits for a thread before it fails.
pub(super) const WAIT: Duration = Duration::from_secs(5);

/// The day every test runs on.
pub(super) const TODAY: u32 = 20_000;

pub(super) const ENVIRONMENT: PackEnvironment = PackEnvironment { os_build: 26_200, light_theme: false };

pub(super) fn app_job(key: u64) -> ImageryJob {
    let source = IconSource::App("Contoso.App".into());
    ImageryJob { key, work: ImageryWork::Icon { source, pixels: 2, pass: IconPass::Cached, link_target: None } }
}

fn image() -> ImagePixels {
    ImagePixels::new(2, 2, vec![9; 16]).expect("2 by 2")
}

pub(super) fn store(job: &ImageryJob) -> CacheInput {
    let source = cache_source(&job.work).expect("an app's icon is kept");
    CacheInput::Store { key: job.key, source, pixels: 2, image: image(), stamp: [0, 0] }
}

pub(super) fn look_up(job: &ImageryJob, generation: u64) -> CacheInput {
    let source = cache_source(&job.work).expect("an app's icon is kept");
    CacheInput::LookUp { key: job.key, source: source.hash, generation }
}

/// A keeper of the pack at `path`, whose apps keep the dark theme.
pub(super) fn keeper(path: &Path) -> CacheKeeper {
    CacheKeeper::open(path.to_path_buf(), ENVIRONMENT, Box::new(|| false))
}

/// A pack at `path` that holds `job`'s icon, saved.
fn saved_pack(path: &Path, job: &ImageryJob) {
    let mut keeper = keeper(path);
    let started = Instant::now();
    keeper.serve(vec![store(job)], started, TODAY);
    assert_eq!(keeper.save_if_due(started + Duration::from_secs(5), TODAY), None, "saved, nothing waits");
    assert!(path.exists());
}

/// The dark theme and a clock that stands at its start plus the
/// milliseconds the returned counter holds.
pub(super) fn held_clock() -> (Arc<AtomicU64>, CacheSenses) {
    let (start, offset) = (Instant::now(), Arc::new(AtomicU64::new(0)));
    let read = Arc::clone(&offset);
    let now = Box::new(move || start + Duration::from_millis(read.load(Ordering::SeqCst)));
    (offset, CacheSenses { now, light_theme: Box::new(|| false) })
}

/// The real cache worker on `path`, reading the world through `senses`,
/// waking `signals`.
pub(super) fn cache_worker(path: PathBuf, senses: CacheSenses) -> (IconCacheWorker, CacheLink, Receiver<()>) {
    let (signal, signals) = channel();
    let notify = move || {
        let _ = signal.send(());
    };
    let (worker, link) = spawn_icon_cache(path, ENVIRONMENT, senses, notify).expect("the cache worker starts");
    (worker, link, signals)
}

/// Imagery workers with the real cache worker on `path` and one fake lane
/// that answers every job with an image and counts the jobs it served. A
/// lookup waits for the pack as long as a test waits for anything.
pub(super) fn imagery(path: PathBuf, senses: CacheSenses) -> (ImageryWorker, IconCacheWorker, Arc<AtomicUsize>, Receiver<()>) {
    let (signal, signals) = channel();
    let notify = move || {
        let _ = signal.send(());
    };
    let (cache, link) = spawn_icon_cache(path, ENVIRONMENT, senses, notify.clone()).expect("the cache worker starts");
    let served = Arc::new(AtomicUsize::new(0));
    let count = Arc::clone(&served);
    let lanes = ShellLanes::spawn(&["cache-test-lane"], notify.clone(), |_| {
        let count = Arc::clone(&count);
        move |job: ImageryJob, _: &_| {
            count.fetch_add(1, Ordering::SeqCst);
            ImageryOutcome { job, result: ImageryResult::Pixels(IconResult::Pixels(image())) }
        }
    })
    .expect("the lane starts");
    let read_outcomes = outcome_queue();
    let reads = RequestWorker::spawn("cache-test-reads", ServeOrder::InOrderPromptly, Arc::clone(&read_outcomes), notify, |job, _| {
        ImageryOutcome { job, result: ImageryResult::Pixels(IconResult::Unavailable) }
    })
    .expect("the reads worker starts");
    let pack = PackRoute::new(Some(link)).with_patience(WAIT * 2);
    let workers = ImageryWorker::of_parts(lanes, reads, read_outcomes, pack);
    (workers, cache, served, signals)
}

/// The first answers taken, handing out after each take as the drain does.
pub(super) fn first_answers(workers: &mut ImageryWorker, signals: &Receiver<()>) -> Vec<ImageryOutcome> {
    let deadline = Instant::now() + WAIT;
    loop {
        let (answers, released) = workers.take_answers(|_| false, Instant::now());
        assert!(released.is_empty(), "nothing is held, nothing is stale");
        workers.hand_out();
        if !answers.is_empty() {
            return answers;
        }
        let left = deadline.checked_duration_since(Instant::now()).expect("an answer comes in time");
        let _ = signals.recv_timeout(left);
    }
}

/// The cache worker's first answers.
pub(super) fn cache_answers(link: &CacheLink, signals: &Receiver<()>) -> Vec<CacheAnswer> {
    signals.recv_timeout(WAIT).expect("the cache worker answers in time");
    link.take()
}

pub(super) fn stop(mut cache: IconCacheWorker) {
    cache.signal_stop();
    assert!(cache.finish_by(Instant::now() + WAIT), "the cache worker stops in time");
}

#[test]
fn a_hit_is_drawn_from_the_pack_and_never_reaches_a_lane() {
    let scratch = ScratchDirectory::new("icon_cache_hit");
    let path = scratch.path.join("icons.bin");
    saved_pack(&path, &app_job(7));
    let (mut workers, cache, served, signals) = imagery(path, CacheSenses::system());
    assert!(workers.queue(app_job(7), Priority::Bar));
    workers.hand_out();
    let answers = first_answers(&mut workers, &signals);
    assert!(matches!(&answers[..], [ImageryOutcome { job, result: ImageryResult::Pixels(IconResult::Pixels(_)) }] if job.key == 7));
    assert_eq!(served.load(Ordering::SeqCst), 0, "no shell call");
    drop(workers);
    stop(cache);
}

#[test]
fn a_miss_falls_through_to_a_lane_once() {
    let scratch = ScratchDirectory::new("icon_cache_miss");
    let (mut workers, cache, served, signals) = imagery(scratch.path.join("icons.bin"), CacheSenses::system());
    assert!(workers.queue(app_job(7), Priority::Bar));
    assert!(workers.queue(app_job(7), Priority::Bar), "asked again while it waits");
    workers.hand_out();
    let answers = first_answers(&mut workers, &signals);
    assert!(matches!(&answers[..], [ImageryOutcome { job, result: ImageryResult::Pixels(IconResult::Pixels(_)) }] if job.key == 7));
    assert_eq!(served.load(Ordering::SeqCst), 1, "the shell is asked once");
    drop(workers);
    stop(cache);
}

#[test]
fn a_stop_saves_nothing_even_with_a_change_waiting() {
    let scratch = ScratchDirectory::new("icon_cache_quit");
    let path = scratch.path.join("icons.bin");
    let (cache, link, signals) = cache_worker(path.clone(), CacheSenses::system());
    assert!(link.send(store(&app_job(7))));
    assert!(link.send(look_up(&app_job(7), 1)));
    let answers = cache_answers(&link, &signals);
    assert!(answers.iter().any(|answer| answer.key == 7 && answer.found.is_some()), "the store was served");
    stop(cache);
    assert!(link.has_ended());
    assert!(!path.exists(), "no pack is written at quit");
    let left = std::fs::read_dir(&scratch.path).expect("the scratch folder reads").count();
    assert_eq!(left, 0, "and no temporary file either");
}

#[test]
fn a_damaged_pack_starts_empty_and_every_lookup_misses() {
    let scratch = ScratchDirectory::new("icon_cache_damaged");
    let path = scratch.write("icons.bin", b"not an icon pack at all, just some words");
    let mut opened = keeper(&path);
    assert_eq!(opened.entry_count(), 0);
    let answers = opened.serve(vec![look_up(&app_job(7), 1)], Instant::now(), TODAY);
    assert!(matches!(&answers[..], [CacheAnswer { key: 7, generation: 1, found: None, check: None }]));
    let (cache, link, signals) = cache_worker(path, CacheSenses::system());
    assert!(link.send(look_up(&app_job(7), 2)));
    let answers = cache_answers(&link, &signals);
    assert!(matches!(&answers[..], [CacheAnswer { key: 7, generation: 2, found: None, check: None }]), "the worker misses too");
    stop(cache);
}

#[test]
fn a_pack_written_under_another_build_or_theme_is_set_aside() {
    let scratch = ScratchDirectory::new("icon_cache_set_aside");
    let path = scratch.path.join("icons.bin");
    saved_pack(&path, &app_job(7));
    let light = PackEnvironment { light_theme: true, ..ENVIRONMENT };
    let mut opened = CacheKeeper::open(path, light, Box::new(|| true));
    assert_eq!(opened.entry_count(), 0, "its icons may draw differently now");
    let answers = opened.serve(vec![look_up(&app_job(7), 1)], Instant::now(), TODAY);
    assert!(answers[0].found.is_none());
}

#[test]
fn a_save_waits_for_quiet_and_then_for_the_spacing() {
    let scratch = ScratchDirectory::new("icon_cache_debounce");
    let path = scratch.path.join("icons.bin");
    let mut opened = keeper(&path);
    let started = Instant::now();
    let at = |seconds: u64| started + Duration::from_secs(seconds);
    opened.serve(vec![store(&app_job(7))], started, TODAY);
    assert_eq!(opened.save_if_due(at(4), TODAY), Some(Duration::from_secs(1)));
    assert!(!path.exists(), "not quiet long enough");
    assert_eq!(opened.save_if_due(at(5), TODAY), None);
    assert!(path.exists(), "saved once quiet");
    opened.serve(vec![store(&app_job(8))], at(6), TODAY);
    assert_eq!(opened.save_if_due(at(11), TODAY), Some(Duration::from_secs(54)), "a minute after the last save");
    let hit = opened.serve(vec![look_up(&app_job(7), 1)], at(12), TODAY);
    assert!(hit[0].found.is_some(), "a hit reads back what was stored");
    assert_eq!(opened.save_if_due(at(65), TODAY), None);
    assert_eq!(keeper(&path).entry_count(), 2, "both kept");
}

#[test]
fn a_key_held_for_another_source_answers_as_a_miss() {
    let scratch = ScratchDirectory::new("icon_cache_collision");
    let mut opened = keeper(&scratch.path.join("icons.bin"));
    let now = Instant::now();
    opened.serve(vec![store(&app_job(7))], now, TODAY);
    let CacheInput::LookUp { key, source, .. } = look_up(&app_job(7), 1) else {
        unreachable!("a lookup")
    };
    let other = CacheInput::LookUp { key, source: source ^ 1, generation: 2 };
    let answers = opened.serve(vec![other, look_up(&app_job(7), 3)], now, TODAY);
    assert!(matches!(&answers[..], [CacheAnswer { generation: 2, found: None, .. }, CacheAnswer { generation: 3, found: Some(_), .. }]));
}

#[test]
fn a_touch_on_a_hit_makes_a_save_due() {
    let scratch = ScratchDirectory::new("icon_cache_touch");
    let path = scratch.path.join("icons.bin");
    saved_pack(&path, &app_job(7));
    let mut opened = keeper(&path);
    let started = Instant::now();
    assert_eq!(opened.save_if_due(started, TODAY + 1), None, "nothing changed yet");
    let hit = opened.serve(vec![look_up(&app_job(7), 1)], started, TODAY + 1);
    assert!(hit[0].found.is_some());
    assert_eq!(opened.save_if_due(started, TODAY + 1), Some(Duration::from_secs(5)), "used on a new day: due once quiet");
    assert_eq!(opened.save_if_due(started + Duration::from_secs(5), TODAY + 1), None, "saved: a failed save tries again later");
}

#[test]
fn a_theme_changed_under_the_session_sets_the_pack_aside_unsaved() {
    let scratch = ScratchDirectory::new("icon_cache_theme");
    let path = scratch.path.join("icons.bin");
    let mut opened = CacheKeeper::open(path.clone(), ENVIRONMENT, Box::new(|| true));
    let started = Instant::now();
    opened.serve(vec![store(&app_job(7))], started, TODAY);
    assert_eq!(opened.save_if_due(started + Duration::from_secs(5), TODAY), None, "nothing waits any more");
    assert!(!path.exists(), "no file mixes the two themes");
    let answers = opened.serve(vec![store(&app_job(8)), look_up(&app_job(7), 1)], started + Duration::from_secs(6), TODAY);
    assert!(answers[0].found.is_none(), "nothing is served");
    assert_eq!(opened.save_if_due(started + Duration::from_secs(120), TODAY), None, "nor saved");
    assert!(!path.exists());
}
