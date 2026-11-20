//! What the recheck lane's thread does. It runs in its own single-threaded
//! apartment, as the shell lanes do, and in background processing mode, so
//! its CPU and disk work yield to everything else. It serves one job at a
//! time and its worker checks the stop flag between jobs. A recheck reads
//! the source's stamp first; only a changed stamp, or a weekly full check
//! that is due, reads the icon again in full, and the new pixels are told
//! apart from the kept ones by their content hash; a stamp that cannot be
//! read leaves the icon to the next run. A slow source's job is served as a
//! shell lane would serve it, its image's stamp read here too.

// -- Std Imports --
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

// -- Crate Imports --
use super::super::super::imagery_work::{ImageryJob, ImageryOutcome, ImageryResult};
use super::super::shell_lanes::PanicWake;
use super::stamps::{PackageNames, StampOf, answer_stamp, read_stamp};
use crate::app::request_worker::{OutcomeQueue, RequestWorker, ServeOrder};
use crate::app::workers::WorkerSpawnError;
use crate::config::content_hash;
use crate::platform::{IconResult, ImagePixels, enter_background_mode};

/// The recheck lane's thread name.
pub(in crate::app::state) const RECHECK_NAME: &str = "icon-recheck";

/// What the pack holds of an icon, as its lookup answered it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::app::state) struct StoredCheck {
    pub(in crate::app::state) stamp: [u64; 2],
    pub(in crate::app::state) content_hash: u64,
    /// The icon's weekly full check is due.
    pub(in crate::app::state) full_due: bool,
}

/// An icon drawn from the pack, to check against its source.
#[derive(Clone)]
pub(in crate::app::state) struct RecheckJob {
    /// The icon's full pass, under its key.
    pub(in crate::app::state) job: ImageryJob,
    /// Taken as it was drawn; its answer applies only while it is the
    /// latest word on the key.
    pub(in crate::app::state) generation: u64,
    pub(in crate::app::state) stored: StoredCheck,
    pub(in crate::app::state) stamp_of: StampOf,
}

/// A job for the recheck lane.
pub(in crate::app::state) enum LaneJob {
    Recheck(RecheckJob),
    /// A slow source's job, served as a shell lane serves it.
    Shell(ImageryJob),
}

/// Why an icon was read again in full.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::app::state) enum FullWhy {
    /// Its stamp changed.
    Stamp,
    /// Its weekly full check was due.
    Week,
}

/// What a recheck found.
#[derive(Debug, PartialEq, Eq)]
pub(in crate::app::state) enum Verdict {
    /// The stamp is as kept and no full check is due: the source was not
    /// asked for its icon.
    Same,
    /// Read in full, the source draws the kept pixels; `stamp` is its stamp
    /// now.
    Restamp { stamp: [u64; 2], why: FullWhy },
    /// Read in full, the source draws other pixels.
    Replaced { image: ImagePixels, stamp: [u64; 2], why: FullWhy },
    /// Read in full, the source gave no icon, or the lane stopped first:
    /// the pack keeps what it has.
    Unread { why: FullWhy },
    /// The stamp could not be read: the pack keeps what it has, stamp and
    /// all, until the next run.
    Unstamped,
}

/// A recheck's answer.
pub(in crate::app::state) struct Rechecked {
    pub(in crate::app::state) job: ImageryJob,
    pub(in crate::app::state) generation: u64,
    pub(in crate::app::state) verdict: Verdict,
}

/// An answer of the recheck lane.
pub(in crate::app::state) enum LaneAnswer {
    Rechecked(Rechecked),
    /// A slow source's answer, and the stamp of the source of its image.
    Shell(ImageryOutcome, Option<[u64; 2]>),
}

/// The shell call a lane makes for a job.
pub(in crate::app::state) type ShellServe<'a> = &'a mut dyn FnMut(ImageryJob, &AtomicBool) -> ImageryOutcome;

/// Serve `job`, asking the shell through `shell` and reading package names
/// through `packages`; `stop` is the lane's stop flag.
pub(in crate::app::state) fn serve_lane(job: LaneJob, stop: &AtomicBool, shell: ShellServe, packages: PackageNames) -> LaneAnswer {
    match job {
        LaneJob::Shell(job) => {
            let outcome = shell(job, stop);
            let stamp = answer_stamp(&outcome, packages);
            LaneAnswer::Shell(outcome, stamp)
        }
        LaneJob::Recheck(recheck) => LaneAnswer::Rechecked(recheck_one(recheck, stop, shell, packages)),
    }
}

fn recheck_one(recheck: RecheckJob, stop: &AtomicBool, shell: ShellServe, packages: PackageNames) -> Rechecked {
    let RecheckJob { job, generation, stored, stamp_of } = recheck;
    let Some(stamp) = read_stamp(&stamp_of, packages) else {
        return Rechecked { job, generation, verdict: Verdict::Unstamped };
    };
    let why = if stamp != stored.stamp {
        FullWhy::Stamp
    } else if stored.full_due {
        FullWhy::Week
    } else {
        return Rechecked { job, generation, verdict: Verdict::Same };
    };
    if stop.load(Ordering::SeqCst) {
        return Rechecked { job, generation, verdict: Verdict::Unread { why } };
    }
    let ImageryOutcome { job, result } = shell(job, stop);
    let verdict = match result {
        ImageryResult::Pixels(IconResult::Pixels(image)) if content_hash(image.bytes()) == stored.content_hash => {
            Verdict::Restamp { stamp, why }
        }
        ImageryResult::Pixels(IconResult::Pixels(image)) => Verdict::Replaced { image, stamp, why },
        _ => Verdict::Unread { why },
    };
    Rechecked { job, generation, verdict }
}

/// Start the recheck lane's thread, answering into `answers` and calling
/// `notify` after each answer. A job it panics in sets `panicked` and wakes
/// the UI thread, as a shell lane's does.
pub(in crate::app::state) fn spawn_recheck_lane(
    notify: impl Fn() + Clone + Send + 'static,
    answers: OutcomeQueue<LaneAnswer>,
    panicked: Arc<AtomicBool>,
    mut shell: impl FnMut(ImageryJob, &AtomicBool) -> ImageryOutcome + Send + 'static,
    packages: PackageNames,
) -> Result<RequestWorker<LaneJob>, WorkerSpawnError> {
    let wake = notify.clone();
    let mut in_background = false;
    RequestWorker::spawn(RECHECK_NAME, ServeOrder::InOrderPromptly, answers, notify, move |job, stop: &AtomicBool| {
        // On the lane's own thread, before its first job.
        if !std::mem::replace(&mut in_background, true) && !enter_background_mode() {
            eprintln!("hexway: the icon recheck runs at normal priority");
        }
        let _wake = PanicWake { panicked: &panicked, notify: &wake };
        serve_lane(job, stop, &mut shell, packages)
    })
}
