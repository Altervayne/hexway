//! The shell lanes with fake work on real threads: the order jobs go out
//! in, one job per lane, a stuck lane beside a free one, a lane whose job
//! panicked, the stop, and one run through the real job hands on scratch
//! data. No job here is an icon, so nothing can reach the shell even if the
//! network screen broke.

// -- Std Imports --
use std::sync::atomic::AtomicBool;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::job_queue::Priority;
use super::shell_lanes::ShellLanes;
use crate::app::state::icon_trace::traced;
use crate::app::state::imagery_work::{ImageryJob, ImageryOutcome, ImageryResult, ImageryWork, serve};
use crate::app::uninstall::scratch_harness::ScratchFolder;
use crate::platform::{IconResult, PictureFit};

/// How long a test waits for a thread before it fails.
const WAIT: Duration = Duration::from_secs(5);

/// A job of no real work under `key`.
fn job(key: u64) -> ImageryJob {
    ImageryJob { key, work: ImageryWork::AccountPicture { size: (1, 1) } }
}

/// What a fake lane does with a job: says which lane took it, waits at the
/// gate when the key is in `gated`, panics the first time it is handed a
/// key in `panics`, then answers that it has no icon.
struct Fake {
    started: Sender<(&'static str, u64)>,
    gate: Arc<Mutex<Receiver<()>>>,
    gated: Vec<u64>,
    panics: Arc<Mutex<Vec<u64>>>,
}

impl Fake {
    fn serve(&self, name: &'static str) -> impl FnMut(ImageryJob, &AtomicBool) -> ImageryOutcome + Send + 'static {
        let (started, gate, gated, panics) = (self.started.clone(), Arc::clone(&self.gate), self.gated.clone(), Arc::clone(&self.panics));
        move |job, _| {
            let _ = started.send((name, job.key));
            if gated.contains(&job.key) {
                let _ = gate.lock().unwrap().recv_timeout(WAIT * 2);
            }
            let panics_now = {
                let mut panics = panics.lock().unwrap();
                let at = panics.iter().position(|key| *key == job.key);
                at.map(|at| panics.remove(at)).is_some()
            };
            assert!(!panics_now, "job {} panics on purpose", job.key);
            ImageryOutcome { job, result: ImageryResult::Pixels(IconResult::Unavailable) }
        }
    }
}

/// Fake lanes, the gate's sender, the lanes' starts and their signals.
type FakeLanes = (ShellLanes, Sender<()>, Receiver<(&'static str, u64)>, Receiver<()>);

/// Lanes named `names` doing fake work, holding the jobs `gated` names at
/// the gate and panicking once on each job `panics` names.
fn fake_lanes(names: &[&'static str], gated: &[u64], panics: &[u64]) -> FakeLanes {
    let (release, gate) = channel();
    let (started, starts) = channel();
    let (signal, signals) = channel();
    let panics = Arc::new(Mutex::new(panics.to_vec()));
    let fake = Fake { started, gate: Arc::new(Mutex::new(gate)), gated: gated.to_vec(), panics };
    let notify = move || {
        let _ = signal.send(());
    };
    let lanes = ShellLanes::spawn(names, notify, |name| fake.serve(name)).expect("the lanes start");
    (lanes, release, starts, signals)
}

/// `count` answers in the order the UI thread took them, handing out after
/// each take as the drain does.
fn gather(lanes: &mut ShellLanes, signals: &Receiver<()>, count: usize) -> Vec<ImageryOutcome> {
    let deadline = Instant::now() + WAIT;
    let mut outcomes = Vec::new();
    while outcomes.len() < count && Instant::now() < deadline {
        let _ = signals.recv_timeout(Duration::from_millis(50));
        outcomes.extend(lanes.take());
        lanes.hand_out();
    }
    outcomes
}

/// The keys of `count` answers, in the order the UI thread took them.
fn gather_keys(lanes: &mut ShellLanes, signals: &Receiver<()>, count: usize) -> Vec<u64> {
    gather(lanes, signals, count).into_iter().map(|outcome| outcome.job.key).collect()
}

#[test]
fn a_bar_s_jobs_go_out_in_order_before_a_view_s_and_a_prefetch_last() {
    let (mut lanes, release, starts, signals) = fake_lanes(&["test-rank"], &[1], &[]);
    assert!(lanes.ask(job(1), Priority::Prefetch));
    assert_eq!(starts.recv_timeout(WAIT), Ok(("test-rank", 1)), "the free lane takes the first job at once");
    assert!(lanes.ask(job(10), Priority::Prefetch));
    assert!(lanes.ask(job(20), Priority::Bar));
    assert!(lanes.ask(job(30), Priority::InView));
    assert!(lanes.ask(job(40), Priority::Bar));
    lanes.promote(10, Priority::InView);
    release.send(()).expect("job 1 waits at the gate");
    assert_eq!(gather_keys(&mut lanes, &signals, 5), [1, 20, 40, 10, 30], "the bar's in order, then the view's, newest first");
    assert!(lanes.slow_sources().is_empty(), "no job was out long enough to be slow");
}

#[test]
fn a_taken_answer_frees_its_lane_only_at_the_next_hand_out() {
    let (mut lanes, _release, starts, signals) = fake_lanes(&["test-hand"], &[], &[]);
    assert!(lanes.ask(job(1), Priority::Bar));
    assert!(lanes.queue(job(2), Priority::Prefetch));
    let _ = signals.recv_timeout(WAIT);
    let deadline = Instant::now() + WAIT;
    let mut taken = Vec::new();
    while taken.is_empty() && Instant::now() < deadline {
        taken = lanes.take();
    }
    assert_eq!(taken.len(), 1);
    assert!(lanes.queue(job(3), Priority::Bar), "a miss asked again in full");
    assert_eq!(lanes.held_keys(), [None], "taking hands out nothing");
    lanes.hand_out();
    let keys: Vec<_> = (0..2).filter_map(|_| starts.recv_timeout(WAIT).ok()).map(|(_, key)| key).collect();
    assert_eq!(keys, [1, 3], "the bar's job queued after the take goes before the prefetch");
}

#[test]
fn each_lane_holds_one_job_and_takes_the_next_only_once_its_answer_was_taken() {
    let (mut lanes, release, starts, signals) = fake_lanes(&["test-one-a", "test-one-b"], &[1, 2, 3, 4], &[]);
    for key in 1..=4 {
        assert!(lanes.ask(job(key), Priority::Bar));
    }
    let first: Vec<_> = (0..2).map(|_| starts.recv_timeout(WAIT).expect("each lane takes one")).collect();
    assert_ne!(first[0].0, first[1].0, "one job on each lane");
    assert!(starts.recv_timeout(Duration::from_millis(200)).is_err(), "no lane is handed a second job while it holds one");
    assert_eq!(lanes.held_keys(), [Some(1), Some(2)], "the bar's first two, in order");
    for _ in 0..4 {
        release.send(()).expect("the jobs wait at the gate");
    }
    let mut answered = gather_keys(&mut lanes, &signals, 4);
    answered.sort_unstable();
    assert_eq!(answered, [1, 2, 3, 4]);
    assert_eq!(lanes.held_keys(), [None, None]);
}

#[test]
fn a_lane_stuck_in_one_job_leaves_the_rest_to_the_other() {
    let (mut lanes, release, _starts, signals) = fake_lanes(&["test-stuck-a", "test-stuck-b"], &[1], &[]);
    for key in 1..=4 {
        assert!(lanes.ask(job(key), Priority::Bar));
    }
    assert_eq!(gather_keys(&mut lanes, &signals, 3), [2, 3, 4], "every other job is answered while job 1 hangs");
    assert_eq!(lanes.held_keys(), [Some(1), None]);
    release.send(()).expect("job 1 waits at the gate");
    assert_eq!(gather_keys(&mut lanes, &signals, 1), [1]);
}

#[test]
fn the_job_a_lane_panicked_in_has_no_icon_and_the_lane_still_running_serves_the_queue() {
    let (mut lanes, release, starts, signals) = fake_lanes(&["test-live-a", "test-live-b"], &[2], &[1]);
    for key in 1..=3 {
        assert!(lanes.ask(job(key), Priority::Bar));
    }
    let first = gather(&mut lanes, &signals, 1);
    assert_eq!(first.iter().map(|outcome| outcome.job.key).collect::<Vec<_>>(), [1], "answered while lane b still holds job 2");
    assert!(matches!(first[0].result, ImageryResult::Pixels(IconResult::Unavailable)));
    release.send(()).expect("job 2 waits at the gate");
    assert_eq!(gather_keys(&mut lanes, &signals, 2), [2, 3], "the queue is served by lane b");
    let mut served: Vec<_> = std::iter::from_fn(|| starts.try_recv().ok()).collect();
    served.sort_unstable();
    assert_eq!(served, [("test-live-a", 1), ("test-live-b", 2), ("test-live-b", 3)], "job 1 is never handed out again");
    assert_eq!(lanes.held_keys(), [None, None]);
    assert!(lanes.ask(job(4), Priority::Bar), "one lane still runs");
    assert_eq!(gather_keys(&mut lanes, &signals, 1), [4]);
}

#[test]
fn with_no_lane_left_the_job_held_and_those_queued_are_answered_as_unserved() {
    let (mut lanes, release, _starts, signals) = fake_lanes(&["test-dead"], &[1], &[1]);
    for key in 1..=3 {
        assert!(lanes.ask(job(key), Priority::Bar));
    }
    release.send(()).expect("job 1 waits at the gate, then panics");
    let outcomes = gather(&mut lanes, &signals, 3);
    let keys: Vec<_> = outcomes.iter().map(|outcome| outcome.job.key).collect();
    assert_eq!(keys, [1, 2, 3], "the job it panicked in, then the queue");
    assert!(outcomes.iter().all(|outcome| matches!(outcome.result, ImageryResult::Pixels(IconResult::Unavailable))));
    assert_eq!(lanes.held_keys(), [None]);
    assert!(!lanes.ask(job(4), Priority::Bar), "no lane takes another job");
}

#[test]
fn the_lanes_stop_by_one_shared_deadline_and_both_stuck_in_the_shell_are_left() {
    // Two waits one after the other would take twice `LIMIT`; one shared
    // deadline takes `LIMIT`, and `MARGIN`, under `LIMIT`, absorbs a slow
    // scheduler without letting the second wait through.
    const LIMIT: Duration = Duration::from_millis(600);
    const MARGIN: Duration = Duration::from_millis(400);
    let (mut lanes, release, starts, _signals) = fake_lanes(&["test-stop-a", "test-stop-b"], &[1, 2], &[]);
    assert!(lanes.ask(job(1), Priority::Bar));
    assert!(lanes.ask(job(2), Priority::Bar));
    for _ in 0..2 {
        starts.recv_timeout(WAIT).expect("both jobs are out");
    }
    let begun = Instant::now();
    lanes.signal_stop();
    assert!(!lanes.finish_by(begun + LIMIT), "the stuck lanes are left to the process exit");
    let elapsed = begun.elapsed();
    assert!(elapsed < LIMIT + MARGIN, "one deadline for both: {elapsed:?}");
    drop(release);
    let (mut idle, _release, _starts, _signals) = fake_lanes(&["test-idle-a", "test-idle-b"], &[], &[]);
    idle.signal_stop();
    assert!(idle.finish_by(Instant::now() + WAIT), "free lanes stop and are joined");
    assert!(!idle.ask(job(3), Priority::Bar), "stopped lanes take no job");
}

#[test]
fn the_real_job_hands_answer_on_the_lanes() {
    let scratch = ScratchFolder::new("shell_lanes_real_hands");
    let (signal, signals) = channel();
    let notify = move || {
        let _ = signal.send(());
    };
    let mut lanes = ShellLanes::spawn(&["test-real-a", "test-real-b"], notify, |name| traced(name, serve)).expect("the lanes start");
    let missing = ImageryWork::Picture { path: scratch.path.join("missing.png"), size: (16, 16), fit: PictureFit::Contain };
    let import = ImageryWork::Import { path: scratch.path.join("missing.jpg"), folder: scratch.path.join("images"), longest_side: 64 };
    assert!(lanes.ask(ImageryJob { key: 1, work: missing }, Priority::Bar));
    assert!(lanes.ask(ImageryJob { key: 2, work: import }, Priority::InView));
    let mut outcomes = gather(&mut lanes, &signals, 2);
    outcomes.sort_unstable_by_key(|outcome| outcome.job.key);
    assert_eq!(outcomes.len(), 2);
    assert!(matches!(outcomes[0].result, ImageryResult::Pixels(IconResult::Unavailable)), "a picture that is not there");
    assert!(matches!(outcomes[1].result, ImageryResult::Imported(Err(_))), "nor is the picked one");
}
