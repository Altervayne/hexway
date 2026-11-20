//! The imagery workers as the UI thread holds them: two shell lanes for
//! icons and pictures (`shell_lanes`), and one plain worker that reads the
//! Windows account and the names programs give themselves, in order, so a
//! read never waits behind a slow icon and never holds one up. All three
//! wake the host, which outlives them, and stop with the others at quit.

// -- Std Imports --
use std::sync::Arc;
use std::time::Instant;

// -- Crate Imports --
use super::super::AppState;
use super::super::icon_trace::traced;
use super::super::imagery_work::{ImageryJob, ImageryOutcome, ImageryResult, ImageryWork, serve};
use super::job_queue::Priority;
use super::shell_lanes::ShellLanes;
use crate::app::request_worker::{OutcomeQueue, RequestWorker, STOP_DEADLINE, ServeOrder, outcome_queue, take_outcomes};
use crate::error::Error;
use crate::platform::SystemEvent;

/// The shell lanes, by the names their threads and the icon trace give them.
const LANE_NAMES: [&str; 2] = ["imagery", "imagery-2"];

/// The name of the worker that reads the account and the programs.
const READS_NAME: &str = "reads";

/// The imagery workers and the queues they answer through.
pub(in crate::app) struct ImageryWorker {
    lanes: ShellLanes,
    reads: RequestWorker<ImageryJob>,
    read_outcomes: OutcomeQueue<ImageryOutcome>,
    /// Answers given on the UI thread, without a worker.
    settled: Vec<ImageryOutcome>,
}

impl AppState {
    /// Start the shell lanes and the reads worker.
    pub(in crate::app::state) fn spawn_imagery_worker(&mut self) -> Result<(), Error> {
        let poster = self.host.handle().worker_poster();
        let notify = move || {
            if let Err(error) = poster.post_signal(SystemEvent::WorkResultsReady) {
                eprintln!("hexway: an icon could not be reported: {error}");
            }
        };
        let lanes = ShellLanes::spawn(&LANE_NAMES, notify, |name| traced(name, serve)).map_err(crate::app::Error::from)?;
        let read_outcomes = outcome_queue();
        // In order, each answer as it comes: the account is not held behind
        // a long read of the programs.
        let reads = RequestWorker::spawn(READS_NAME, ServeOrder::InOrderPromptly, Arc::clone(&read_outcomes), notify, traced(READS_NAME, serve))
            .map_err(crate::app::Error::from)?;
        self.workers.imagery = Some(ImageryWorker { lanes, reads, read_outcomes, settled: Vec::new() });
        Ok(())
    }
}

impl ImageryWorker {
    /// Hand `job` over: a read of the account or of programs to the reads
    /// worker, in order; anything else to the shell lanes at `priority`.
    /// Returns false when the worker it goes to has stopped.
    pub(in crate::app) fn ask(&mut self, job: ImageryJob, priority: Priority) -> bool {
        if is_read(&job.work) {
            return self.reads.request(job);
        }
        self.lanes.ask(job, priority)
    }

    /// As `ask`, leaving a job for the shell lanes queued until `hand_out`,
    /// so a batch goes out by rank rather than in the order it was asked.
    pub(in crate::app) fn queue(&mut self, job: ImageryJob, priority: Priority) -> bool {
        if is_read(&job.work) {
            return self.reads.request(job);
        }
        self.lanes.queue(job, priority)
    }

    /// Hand each free shell lane the next queued job.
    pub(in crate::app) fn hand_out(&mut self) {
        self.lanes.hand_out();
    }

    /// Move the job under `key`, while it waits for a shell lane, up to
    /// `priority`.
    pub(in crate::app) fn promote(&mut self, key: u64, priority: Priority) {
        self.lanes.promote(key, priority);
    }

    /// Answer `job` with `result` here, without a worker: it is taken with
    /// the next answers.
    pub(in crate::app) fn settle(&mut self, job: ImageryJob, result: ImageryResult) {
        self.settled.push(ImageryOutcome { job, result });
    }

    /// Take every answer that came. The freed lanes take their next jobs at
    /// the next `hand_out`.
    pub(in crate::app) fn take_answers(&mut self) -> Vec<ImageryOutcome> {
        let mut answers = std::mem::take(&mut self.settled);
        answers.extend(self.lanes.take());
        answers.extend(take_outcomes(&self.read_outcomes));
        answers
    }

    /// Tell every lane and the reads worker to stop, without waiting.
    pub(in crate::app) fn signal_stop(&self) {
        self.lanes.signal_stop();
        self.reads.signal_stop();
    }

    /// Wait for each until `deadline`, leaving one still busy to the process
    /// exit.
    pub(in crate::app) fn finish_by(&mut self, deadline: Instant) {
        self.lanes.finish_by(deadline);
        self.reads.finish_by(deadline);
    }
}

impl Drop for ImageryWorker {
    /// All three are told first, then waited for against one deadline, so
    /// the reads worker's wait does not follow the lanes'.
    fn drop(&mut self) {
        self.signal_stop();
        self.finish_by(Instant::now() + STOP_DEADLINE);
    }
}

/// Whether `work` is the reads worker's: the account, its picture, or the
/// programs' own names. None of it asks the shell for an icon.
fn is_read(work: &ImageryWork) -> bool {
    matches!(work, ImageryWork::Account(_) | ImageryWork::AccountPicture { .. } | ImageryWork::ReadPrograms { .. })
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{ImageryWork, is_read};
    use crate::app::account::AccountAsk;
    use crate::platform::{IconPass, IconSource};

    #[test]
    fn the_account_its_picture_and_the_programs_go_to_the_reads_worker_and_icons_to_the_lanes() {
        let ask = AccountAsk { name: None, picture_side: Some(48) };
        assert!(is_read(&ImageryWork::Account(ask)));
        assert!(is_read(&ImageryWork::AccountPicture { size: (48, 48) }));
        let icon = ImageryWork::Icon { source: IconSource::App("Contoso.App".to_owned()), pixels: 24, pass: IconPass::Cached, link_target: None };
        assert!(!is_read(&icon));
        assert!(!is_read(&ImageryWork::Art { bytes: std::sync::Arc::from(vec![0u8]), pixels: 16 }));
    }
}
