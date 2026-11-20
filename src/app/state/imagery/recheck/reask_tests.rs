//! An icon asked for again, as after a lost device or Start's trim, is
//! answered from the pack and never from the shell, and a key already
//! checked this run is not queued for another check.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::super::cache_keeper::{CacheAnswer, CacheInput};
use super::super::icon_cache_worker::CacheLink;
use super::super::job_queue::Priority;
use super::super::pack_route::{PackRoute, PackTaken};
use super::recheck_tests::{drawn, image, packaged_job, route};
use super::{Rechecked, StoredCheck, Verdict};
use crate::app::loop_worker::LoopInput;
use crate::app::state::imagery_work::ImageryJob;
use std::sync::mpsc::Receiver;

const STORED: StoredCheck = StoredCheck { stamp: [2, 9], content_hash: 0, full_due: false };

/// `job` asked for again, and the pack answering with a hit.
fn asked_again(route: &mut PackRoute, sent: &Receiver<LoopInput<CacheInput>>, link: &CacheLink, job: &ImageryJob) -> PackTaken {
    let now = Instant::now();
    assert!(route.look_up(job.clone(), Priority::InView, now).is_none(), "held for the pack");
    let generation = sent
        .try_iter()
        .find_map(|input| match input {
            LoopInput::Work(CacheInput::LookUp { generation, .. }) => Some(generation),
            _ => None,
        })
        .expect("looked up");
    let answer = CacheAnswer { key: job.key, generation, found: Some(image(1)), check: Some(STORED) };
    link.answers.lock().expect("the answers lock").push(answer);
    route.take(&|_| false, now)
}

#[test]
fn an_icon_asked_for_again_while_its_check_is_out_is_drawn_from_the_pack_and_not_checked_twice() {
    let (mut route, sent, link) = route();
    let job = packaged_job(7);
    let first = drawn(&mut route, &sent, &link, &job, STORED);
    let again = asked_again(&mut route, &sent, &link, &job);
    assert_eq!(again.hits.len(), 1, "drawn from the pack");
    assert!(again.misses.is_empty(), "no shell call");
    assert!(again.rechecks.is_empty(), "the check already out is the one");
    let answer = Rechecked { job: first.job, generation: first.generation, verdict: Verdict::Same };
    assert!(route.rechecked(vec![answer], &|_| true).is_empty());
}

#[test]
fn an_icon_checked_this_run_is_drawn_from_the_pack_again_after_a_trim_without_a_new_check() {
    let (mut route, sent, link) = route();
    let job = packaged_job(7);
    let first = drawn(&mut route, &sent, &link, &job, STORED);
    let answer = Rechecked { job: first.job, generation: first.generation, verdict: Verdict::Same };
    route.rechecked(vec![answer], &|_| true);
    assert_eq!(route.forget(&[7]), Vec::<u64>::new(), "Start trimmed it");
    let shown = asked_again(&mut route, &sent, &link, &job);
    assert_eq!(shown.hits.len(), 1, "drawn from the pack");
    assert!(shown.misses.is_empty(), "no shell call");
    assert!(shown.rechecks.is_empty(), "checked this run: not again");
}
