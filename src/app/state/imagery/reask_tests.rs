//! A lost render device clears what the device holds, not what the workers
//! hold: an ask still waiting for the pack, a lane or an answer stays asked,
//! so the shell is never sent the same job twice, and an icon the pack keeps
//! is answered from it without a shell call.

// -- Std Imports --
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::IconState;
use super::cache_tests::{TODAY, WAIT, app_job, imagery, keeper, stop, store};
use super::icon_cache_worker::CacheSenses;
use super::job_queue::Priority;
use crate::config::scratch::ScratchDirectory;

#[test]
fn an_ask_is_pending_from_its_lookup_until_its_answer_is_taken_and_never_asked_twice() {
    let scratch = ScratchDirectory::new("reask_pending");
    let (mut workers, cache, served, signals) = imagery(scratch.path.join("icons.bin"), CacheSenses::system());
    assert!(!workers.pending(7));
    assert!(workers.queue(app_job(7), Priority::Bar));
    let mut icons = IconState { in_flight: vec![7, 8], ..IconState::default() };
    let deadline = Instant::now() + WAIT;
    let answers = loop {
        assert!(workers.pending(7), "waiting for the pack, queued for a lane or out on one");
        let mut kept = IconState { in_flight: vec![7, 8], ..IconState::default() };
        kept.keep_pending(|key| workers.pending(key));
        assert_eq!(kept.in_flight, [7], "a lost device keeps the ask the workers hold, and only that");
        let (answers, _) = workers.take_answers(|_| false, Instant::now());
        workers.hand_out();
        if !answers.is_empty() {
            break answers;
        }
        let left = deadline.checked_duration_since(Instant::now()).expect("an answer comes in time");
        let _ = signals.recv_timeout(left);
    };
    assert_eq!(answers.len(), 1);
    assert!(!workers.pending(7), "answered");
    icons.keep_pending(|key| workers.pending(key));
    assert!(icons.in_flight.is_empty());
    assert_eq!(served.load(Ordering::SeqCst), 1, "the shell was asked once");
    drop(workers);
    stop(cache);
}

#[test]
fn an_icon_asked_for_again_after_a_lost_device_is_answered_by_the_pack_without_the_shell() {
    let scratch = ScratchDirectory::new("reask_pack");
    let path = scratch.path.join("icons.bin");
    let mut kept = keeper(&path);
    let started = Instant::now();
    kept.serve(vec![store(&app_job(7))], started, TODAY);
    kept.save_if_due(started + Duration::from_secs(5), TODAY);
    assert!(path.exists(), "a saved pack");
    let (mut workers, cache, served, signals) = imagery(path, CacheSenses::system());
    let mut checks = Vec::new();
    for _ in 0..2 {
        assert!(workers.queue(app_job(7), Priority::InView), "asked, then asked again on the new device");
        workers.hand_out();
        let deadline = Instant::now() + WAIT;
        let answers = loop {
            let (answers, _) = workers.take_answers(|_| false, Instant::now());
            workers.hand_out();
            if !answers.is_empty() {
                break answers;
            }
            let left = deadline.checked_duration_since(Instant::now()).expect("an answer comes in time");
            let _ = signals.recv_timeout(left);
        };
        assert_eq!(answers.len(), 1);
        checks.push(workers.queued_rechecks());
    }
    assert_eq!(served.load(Ordering::SeqCst), 0, "both from the pack, no shell call");
    assert_eq!(checks[0].len(), 1, "drawn from the pack, it is checked");
    assert_eq!(checks[0], checks[1], "drawn again, it is not given another check");
    drop(workers);
    stop(cache);
}
