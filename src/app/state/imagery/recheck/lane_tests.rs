//! The recheck lane and the pack's side of a recheck: the keeper keeps each
//! stamp a lane read and spreads the first full checks over the week, a slow
//! source's job is served before any recheck may go out, a lane that ended
//! gives its slow jobs back, it stops between jobs, and a recheck's findings
//! are never saved at quit.

// -- Std Imports --
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::super::cache_keeper::{CacheInput, spread};
use super::super::cache_source::cache_source;
use super::super::cache_tests::{TODAY, WAIT, cache_answers, cache_worker, keeper, look_up, stop};
use super::super::icon_cache_worker::CacheSenses;
use super::super::job_queue::Priority;
use super::super::slow_sources::SlowSource;
use super::lane_work::LaneJob;
use super::recheck_tests::{drawn, image, no_packages, packaged_job, route, shortcut_job, target};
use super::{RecheckLane, RecheckReach, Rechecked, StoredCheck, Verdict, is_slow_source, spawn_recheck_lane};
use crate::app::request_worker::{outcome_queue, take_outcomes};
use crate::app::state::imagery_work::{ImageryJob, ImageryOutcome, ImageryResult, ImageryWork};
use crate::config::scratch::ScratchDirectory;
use crate::config::FULL_CHECK_DAYS;
use crate::platform::{ForeignWindow, IconResult};

/// What tells the UI thread the lane answered, and where it is heard.
fn signal() -> (impl Fn() + Clone + Send + 'static, Receiver<()>) {
    let (signal, signals) = channel();
    let notify = move || {
        let _ = signal.send(());
    };
    (notify, signals)
}

/// `job`, for the keeper to keep with `stamp`.
fn store(job: &ImageryJob, stamp: [u64; 2]) -> CacheInput {
    let source = cache_source(&job.work).expect("an app's icon is kept");
    CacheInput::Store { key: job.key, source, pixels: 2, image: image(1), stamp }
}

#[test]
fn the_keeper_keeps_each_stamp_says_when_a_week_is_due_and_keeps_a_check() {
    let scratch = ScratchDirectory::new("recheck_keeper");
    let (old, fresh) = (packaged_job(7), shortcut_job(14, &scratch.path.join("gone.exe")));
    assert_eq!((spread(7), spread(14)), (0, 0));
    let mut kept = keeper(&scratch.path.join("icons.bin"));
    let now = Instant::now();
    kept.serve(vec![store(&old, [2, 9])], now, TODAY - FULL_CHECK_DAYS);
    kept.serve(vec![store(&fresh, [0, 0])], now, TODAY - FULL_CHECK_DAYS + 1);
    let answers = kept.serve(vec![look_up(&old, 1), look_up(&fresh, 2)], now, TODAY);
    let checks: Vec<Option<StoredCheck>> = answers.iter().map(|answer| answer.check).collect();
    assert!(matches!(checks[..], [Some(StoredCheck { stamp: [2, 9], full_due: true, .. }), Some(StoredCheck { stamp: [0, 0], full_due: false, .. })]));
    kept.serve(vec![CacheInput::Checked { key: 7, stamp: Some([5, 5]), fully: true }], now, TODAY);
    assert_eq!(kept.checks(7), Some(([5, 5], TODAY)));
    let answers = kept.serve(vec![look_up(&old, 3)], now, TODAY);
    assert!(answers[0].check.is_some_and(|check| !check.full_due), "checked this week");
}

#[test]
fn icons_stored_together_fall_due_over_the_week() {
    let scratch = ScratchDirectory::new("recheck_spread");
    let mut kept = keeper(&scratch.path.join("icons.bin"));
    let jobs: Vec<ImageryJob> = (0..u64::from(FULL_CHECK_DAYS)).map(|key| shortcut_job(key, &scratch.path.join(format!("{key}.exe")))).collect();
    kept.serve(jobs.iter().map(|job| store(job, [1, 1])).collect(), Instant::now(), TODAY);
    let days: Vec<Option<u32>> = jobs.iter().map(|job| kept.checks(job.key).map(|(_, day)| day)).collect();
    let spread: Vec<Option<u32>> = (0..FULL_CHECK_DAYS).map(|key| Some(TODAY - key)).collect();
    assert_eq!(days, spread, "one day apart, none due today");
}

#[test]
fn a_slow_source_s_job_is_served_before_any_recheck_may_go_out() {
    let scratch = ScratchDirectory::new("recheck_slow");
    let (file, stamp) = target(&scratch);
    let slow = shortcut_job(9, &file);
    let notes = [SlowSource { source: cache_source(&slow.work).expect("kept").hash, out_for: Duration::from_secs(2) }];
    assert!(is_slow_source(&slow.work, &notes));
    assert!(!is_slow_source(&packaged_job(7).work, &notes), "another source");
    let window = ImageryWork::WindowIcon { window: ForeignWindow::for_test(1, 7), pixels: 2 };
    assert!(!is_slow_source(&window, &notes), "a window's own icon is never noted");
    let (notify, signals) = signal();
    let served = Arc::new(AtomicUsize::new(0));
    let count = Arc::clone(&served);
    let shell = move |job: ImageryJob, _: &AtomicBool| {
        count.fetch_add(1, Ordering::SeqCst);
        ImageryOutcome { job, result: ImageryResult::Pixels(IconResult::Pixels(image(1))) }
    };
    let mut lane = RecheckLane::new(Box::new(move |answers, panicked| spawn_recheck_lane(notify, answers, panicked, shell, no_packages)));
    let (mut route, sent, link) = route();
    let stored = StoredCheck { stamp, content_hash: 0, full_due: false };
    lane.queue_recheck(drawn(&mut route, &sent, &link, &shortcut_job(7, &file), stored));
    assert!(lane.takes_slow());
    lane.queue_slow(slow, Priority::Bar);
    assert!(lane.start().is_some(), "started: its stop for the session's end");
    assert!(lane.start().is_none(), "the first time only");
    lane.hand_out();
    signals.recv_timeout(WAIT).expect("the slow job is answered while the gate is shut");
    let first = lane.take();
    assert!(matches!(&first.shell[..], [ImageryOutcome { job, .. }] if job.key == 9) && first.rechecked.is_empty());
    assert_eq!(first.stamps, [(9, stamp)], "stamped on the lane that read it");
    lane.hand_out();
    assert!(signals.recv_timeout(Duration::from_millis(50)).is_err(), "no recheck before the gate opens");
    lane.allow(RecheckReach::All);
    lane.hand_out();
    signals.recv_timeout(WAIT).expect("the recheck is answered");
    let second = lane.take();
    assert!(matches!(&second.rechecked[..], [Rechecked { verdict: Verdict::Same, .. }]) && second.shell.is_empty());
    assert_eq!(served.load(Ordering::SeqCst), 1, "the recheck asked the shell nothing");
    lane.signal_stop();
    lane.finish_by(Instant::now() + WAIT);
}

#[test]
fn a_lane_that_panicked_answers_its_job_as_none_and_gives_the_rest_back() {
    let scratch = ScratchDirectory::new("recheck_panicked");
    let (notify, signals) = signal();
    let shell = |job: ImageryJob, _: &AtomicBool| -> ImageryOutcome { panic!("job {} broke the shell", job.key) };
    let mut lane = RecheckLane::new(Box::new(move |answers, panicked| spawn_recheck_lane(notify, answers, panicked, shell, no_packages)));
    lane.queue_slow(shortcut_job(1, &scratch.path), Priority::Bar);
    lane.queue_slow(shortcut_job(2, &scratch.path), Priority::InView);
    assert!(lane.start().is_some());
    lane.hand_out();
    signals.recv_timeout(WAIT).expect("the panic wakes the UI thread");
    let taken = lane.take();
    let none = matches!(&taken.shell[..], [ImageryOutcome { job, result: ImageryResult::Pixels(IconResult::Unavailable) }] if job.key == 1);
    assert!(none, "the job it panicked in has no icon");
    assert!(matches!(&taken.back[..], [(job, Priority::InView)] if job.key == 2), "the rest go to the shell lanes");
    assert!(!lane.takes_slow());
    lane.finish_by(Instant::now() + WAIT);
}

#[test]
fn a_lane_that_ended_gives_its_waiting_slow_jobs_back() {
    let scratch = ScratchDirectory::new("recheck_ended");
    let (notify, signals) = signal();
    let (entered, in_shell) = channel();
    let (release, gate) = channel::<()>();
    let shell = move |job: ImageryJob, _: &AtomicBool| {
        let _ = entered.send(());
        let _ = gate.recv_timeout(WAIT);
        ImageryOutcome { job, result: ImageryResult::Pixels(IconResult::Unavailable) }
    };
    let mut lane = RecheckLane::new(Box::new(move |answers, panicked| spawn_recheck_lane(notify, answers, panicked, shell, no_packages)));
    lane.queue_slow(shortcut_job(1, &scratch.path), Priority::Bar);
    lane.queue_slow(shortcut_job(2, &scratch.path), Priority::Bar);
    assert!(lane.start().is_some());
    lane.hand_out();
    in_shell.recv_timeout(WAIT).expect("the first job is in the shell");
    lane.signal_stop();
    release.send(()).expect("the lane waits");
    lane.finish_by(Instant::now() + WAIT);
    let _ = signals.try_iter().count();
    let taken = lane.take();
    assert!(matches!(&taken.shell[..], [ImageryOutcome { job, .. }] if job.key == 1), "the first was answered");
    assert!(matches!(&taken.back[..], [(job, Priority::Bar)] if job.key == 2), "the second goes back");
}

#[test]
fn the_lane_stops_between_jobs() {
    let (notify, _signals) = signal();
    let (entered, in_shell) = channel();
    let (release, gate) = channel::<()>();
    let served = Arc::new(AtomicUsize::new(0));
    let count = Arc::clone(&served);
    let shell = move |job: ImageryJob, _: &AtomicBool| {
        count.fetch_add(1, Ordering::SeqCst);
        let _ = entered.send(());
        let _ = gate.recv_timeout(WAIT);
        ImageryOutcome { job, result: ImageryResult::Pixels(IconResult::Unavailable) }
    };
    let answers = outcome_queue();
    let panicked = Arc::new(AtomicBool::new(false));
    let mut worker = spawn_recheck_lane(notify, Arc::clone(&answers), panicked, shell, no_packages).expect("the lane starts");
    let scratch = ScratchDirectory::new("recheck_stop");
    assert!(worker.request(LaneJob::Shell(shortcut_job(1, &scratch.path))));
    assert!(worker.request(LaneJob::Shell(shortcut_job(2, &scratch.path))));
    in_shell.recv_timeout(WAIT).expect("the first job is in the shell");
    worker.signal_stop();
    release.send(()).expect("the lane waits");
    assert!(worker.finish_by(Instant::now() + WAIT), "the lane stops in time");
    assert_eq!(served.load(Ordering::SeqCst), 1, "the second job is never served");
    assert_eq!(take_outcomes(&answers).len(), 1);
}

#[test]
fn a_recheck_s_findings_are_never_saved_at_quit() {
    let scratch = ScratchDirectory::new("recheck_quit");
    let path = scratch.path.join("icons.bin");
    let job = packaged_job(7);
    let mut kept = keeper(&path);
    let start = Instant::now();
    kept.serve(vec![store(&job, [1, 1])], start, TODAY);
    assert_eq!(kept.save_if_due(start + Duration::from_secs(5), TODAY), None, "saved, nothing waits");
    let before = std::fs::read(&path).expect("the pack reads");
    let (cache, link, signals) = cache_worker(path.clone(), CacheSenses::system());
    assert!(link.send(CacheInput::Checked { key: 7, stamp: Some([5, 5]), fully: true }));
    assert!(link.send(look_up(&job, 1)));
    let deadline = Instant::now() + WAIT;
    let mut answers = cache_answers(&link, &signals);
    while answers.is_empty() && Instant::now() < deadline {
        let _ = signals.recv_timeout(Duration::from_millis(50));
        answers = link.take();
    }
    assert!(answers.iter().any(|answer| answer.check.is_some_and(|check| check.stamp == [5, 5])), "the check was kept in time");
    stop(cache);
    assert_eq!(std::fs::read(&path).expect("the pack reads"), before, "the file is as it was");
}
