//! The icon cache worker at its edges: the session ending with a save due,
//! the lookups that arrive while a save is due, a worker that panics, and
//! lanes that have all stopped. Every pack lives in a scratch folder.

// -- Std Imports --
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::channel;
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::cache_tests::{TODAY, WAIT, app_job, cache_answers, cache_worker, first_answers, held_clock, imagery, keeper, look_up, store};
use super::icon_cache_worker::{CacheSenses, Next, serve_batch};
use super::job_queue::Priority;
use crate::app::loop_worker::{Batch, LoopInput};
use crate::app::state::imagery_work::{ImageryOutcome, ImageryResult};
use crate::config::scratch::ScratchDirectory;
use crate::platform::IconResult;

/// A batch that brought nothing: the wait ran out.
fn waited_out<Input>() -> Batch<Input> {
    Batch { inputs: Vec::new(), stop: false, timed_out: true }
}

#[test]
fn a_save_due_as_the_session_ends_never_runs() {
    let scratch = ScratchDirectory::new("icon_cache_session_end");
    let path = scratch.path.join("icons.bin");
    let (offset, senses) = held_clock();
    let (mut cache, link, signals) = cache_worker(path.clone(), senses);
    assert!(link.send(store(&app_job(7))));
    assert!(link.send(look_up(&app_job(7), 1)));
    assert!(cache_answers(&link, &signals).iter().any(|answer| answer.found.is_some()), "the store was served");
    offset.store(10_000, Ordering::SeqCst);
    let end_session = cache.session_end_stop();
    end_session();
    assert!(cache.finish_by(Instant::now() + WAIT), "the worker stops at once");
    assert!(!path.exists(), "the save it was due is not written");
}

#[test]
fn a_save_due_with_a_stop_begun_never_runs() {
    let scratch = ScratchDirectory::new("icon_cache_stopping");
    let path = scratch.path.join("icons.bin");
    let mut opened = keeper(&path);
    let start = Instant::now();
    opened.serve(vec![store(&app_job(7))], start, TODAY);
    let (_sender, receiver) = channel();
    let stopping = AtomicBool::new(true);
    let next = serve_batch(&mut opened, waited_out(), &receiver, (start + Duration::from_secs(5), TODAY), &stopping, &mut |_| {});
    assert_eq!(next, Next::Stop);
    assert!(!path.exists());
}

#[test]
fn every_lookup_waiting_is_answered_before_a_save_starts() {
    let scratch = ScratchDirectory::new("icon_cache_answer_first");
    let path = scratch.path.join("icons.bin");
    let mut opened = keeper(&path);
    let start = Instant::now();
    opened.serve(vec![store(&app_job(7))], start, TODAY);
    let (sender, receiver) = channel();
    sender.send(LoopInput::Work(look_up(&app_job(7), 1))).expect("the channel is open");
    sender.send(LoopInput::Work(look_up(&app_job(8), 2))).expect("the channel is open");
    let mut delivered = Vec::new();
    let mut deliver = |answers: Vec<_>| delivered.push((answers.len(), path.exists()));
    let due = (start + Duration::from_secs(5), TODAY);
    let next = serve_batch(&mut opened, waited_out(), &receiver, due, &AtomicBool::new(false), &mut deliver);
    assert_eq!(delivered, [(2, false)], "both answered while the file was not yet written");
    assert_eq!(next, Next::Wait(None), "then saved");
    assert!(path.exists());
}

#[test]
fn a_worker_that_panics_wakes_the_ui_and_its_waiting_jobs_reach_the_lanes() {
    let scratch = ScratchDirectory::new("icon_cache_panic");
    let senses = CacheSenses { now: Box::new(|| -> Instant { panic!("the clock breaks on purpose") }), light_theme: Box::new(|| false) };
    let (mut workers, mut cache, served, signals) = imagery(scratch.path.join("icons.bin"), senses);
    assert!(workers.queue(app_job(7), Priority::Bar));
    let answers = first_answers(&mut workers, &signals);
    assert!(matches!(&answers[..], [ImageryOutcome { job, result: ImageryResult::Pixels(IconResult::Pixels(_)) }] if job.key == 7));
    assert_eq!(served.load(Ordering::SeqCst), 1, "the lane served it");
    assert!(workers.queue(app_job(8), Priority::Bar), "a later ask goes to the lanes at once");
    drop(workers);
    assert!(cache.finish_by(Instant::now() + WAIT));
}

#[test]
fn with_every_lane_stopped_a_pack_miss_has_no_icon() {
    let scratch = ScratchDirectory::new("icon_cache_lanes_stopped");
    let (mut workers, mut cache, served, signals) = imagery(scratch.path.join("icons.bin"), CacheSenses::system());
    workers.signal_stop();
    workers.finish_by(Instant::now() + WAIT);
    assert!(workers.queue(app_job(7), Priority::Bar), "the pack still takes the lookup");
    let answers = first_answers(&mut workers, &signals);
    assert!(matches!(&answers[..], [ImageryOutcome { job, result: ImageryResult::Pixels(IconResult::Unavailable) }] if job.key == 7));
    assert_eq!(served.load(Ordering::SeqCst), 0);
    drop(workers);
    cache.signal_stop();
    assert!(cache.finish_by(Instant::now() + WAIT));
}
