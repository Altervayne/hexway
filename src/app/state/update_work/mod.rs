//! The update worker's side of the desk: it is started with Hexway, asked on
//! the clock's tick and by the person's acts, and what it answers becomes the
//! events the update's state hears (`state::update`). With no page to look at
//! (`update_source`), and in a module's own program, none of it runs. While
//! Setup runs, no recording, editor or routine starts: Setup is about to ask
//! Hexway to quit.

// Submodules.
mod events;
mod schedule;

// -- Std Imports --
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::{Instant, SystemTime};

// -- Crate Imports --
use super::AppState;
use super::run_chip::LINE_SHOWN_FOR;
use crate::app::request_worker::{OutcomeQueue, outcome_queue, take_outcomes};
use crate::app::uninstall::is_installed_copy;
use crate::app::update::{DownloadLink, UpdateOutcome, UpdateRequest, spawn_update_worker, update_source};
use crate::config::{Module, UpdateVersion};
use crate::platform::{REHEARSAL, SystemEvent};
use crate::ui::copy::{Phrase, WHILE_UPDATING};
use crate::ui::{CardShown, CheckFailure, Needs, UpdateAct, UpdateCommand, UpdateEvent};
use events::events_of;
use schedule::Schedule;

/// What the desk keeps of the worker's work.
pub(super) struct UpdateWork {
    schedule: Schedule,
    outcomes: OutcomeQueue<UpdateOutcome>,
    download: Option<Arc<DownloadLink>>,
    /// Setup was asked for, or runs.
    setup_runs: bool,
}

impl Default for UpdateWork {
    fn default() -> UpdateWork {
        UpdateWork { schedule: Schedule::starting(Instant::now()), outcomes: outcome_queue(), download: None, setup_runs: false }
    }
}

impl AppState {
    /// Start looking after updates, when there is somewhere to look. A copy
    /// Setup did not install, or a debug build, is only told of a version.
    pub(super) fn begin_update_work(&mut self) {
        let running = UpdateVersion::parse(env!("CARGO_PKG_VERSION"));
        let Some((source, running)) = update_source().filter(|_| !self.role.is_module()).zip(running) else {
            return;
        };
        let poster = self.host.handle().worker_poster();
        let notify = move || {
            let _ = poster.post_signal(SystemEvent::WorkResultsReady);
        };
        match spawn_update_worker(source, running, Arc::clone(&self.update_work.outcomes), notify) {
            Ok(worker) => self.workers.update = Some(worker),
            Err(error) => return eprintln!("hexway: nothing looks for updates: {error}"),
        }
        self.begin_updates(running, is_installed_copy() && (!cfg!(debug_assertions) || REHEARSAL));
        self.request_update(UpdateRequest::Begin);
    }

    fn request_update(&self, request: UpdateRequest) {
        if let Some(worker) = &self.workers.update {
            worker.request(request);
        }
    }

    /// Carry out what the update's state asks of the worker.
    pub(super) fn ask_update_worker(&mut self, command: UpdateCommand) {
        match command {
            UpdateCommand::Check => {
                if self.update_work.schedule.check_by_hand(Instant::now()) {
                    self.request_update(UpdateRequest::Check { by_hand: true });
                }
            }
            UpdateCommand::Download => {
                let Some(notice) = self.update.state.as_ref().and_then(|state| state.offer().cloned()) else {
                    return;
                };
                let link = Arc::new(DownloadLink::default());
                self.update_work.download = Some(Arc::clone(&link));
                self.request_update(UpdateRequest::Download { notice: Box::new(notice), link });
            }
            UpdateCommand::StopDownload => {
                if let Some(link) = self.update_work.download.take() {
                    link.cancel();
                }
            }
            UpdateCommand::StartSetup => {
                if let Some(version) = self.update.state.as_ref().and_then(|state| Some(state.offer()?.version)) {
                    self.update_work.setup_runs = true;
                    self.request_update(UpdateRequest::Start(version));
                }
            }
            UpdateCommand::Skip(version) => self.request_update(UpdateRequest::Skip(version)),
            UpdateCommand::OpenDownloadPage | UpdateCommand::ShowEditor => {}
        }
    }

    /// The person put the version found off for a day, or went to its page.
    pub(super) fn note_update_act(&mut self, act: UpdateAct) {
        if matches!(act, UpdateAct::Later | UpdateAct::DownloadPage) {
            self.update_work.schedule.put_off(SystemTime::now());
        }
    }

    /// The clock went on: what is due now is asked for.
    pub(super) fn tick_update_work(&mut self) {
        if self.workers.update.is_none() {
            return;
        }
        let (now, wall) = (Instant::now(), SystemTime::now());
        let allowed = self.settings.effective.updates.check;
        let found = self.update.state.as_ref().and_then(|state| state.card(now));
        let work = &mut self.update_work;
        if work.download.is_some() || work.setup_runs {
            // The worker does one thing at a time.
            work.schedule.hold_the_check(now);
            return;
        }
        if work.schedule.overdue(now) {
            let offer = Err(CheckFailure::NoConnection);
            self.take_update_outcome(UpdateOutcome::Checked { offer, metered: None });
        }
        let schedule = &mut self.update_work.schedule;
        let check = schedule.check_by_itself(allowed, now, wall).then_some(UpdateRequest::Check { by_hand: false });
        let shown = matches!(found, Some(CardShown::Found { .. }));
        let look = schedule.look_at_connection(shown, now).then_some(UpdateRequest::Connection);
        let clear = schedule.clear(now).then_some(UpdateRequest::Clear);
        let later_ended = schedule.later_ended(wall);
        [clear, check, look].into_iter().flatten().for_each(|request| self.request_update(request));
        if later_ended {
            self.hear_update(UpdateEvent::LaterOver);
        }
    }

    /// The PC woke: a check that waited for the internet waits no longer.
    pub(super) fn update_work_woke(&mut self) {
        self.update_work.schedule.woke();
    }

    /// Take what the worker reported, and how far a download is.
    pub(super) fn drain_update_work(&mut self) {
        if let Some(link) = &self.update_work.download {
            let received = link.received.load(Ordering::Relaxed);
            self.hear_update(UpdateEvent::Received(received));
        }
        for outcome in take_outcomes(&self.update_work.outcomes) {
            self.take_update_outcome(outcome);
        }
    }

    fn take_update_outcome(&mut self, outcome: UpdateOutcome) {
        let (events, next) = events_of(&mut self.update_work, outcome, Instant::now(), SystemTime::now());
        events.into_iter().for_each(|event| self.hear_update(event));
        if let Some(request) = next {
            self.request_update(request);
        }
    }

    /// Whether what needs `needs` waits for the update: it could record, or
    /// hold an edit, as Setup asks Hexway to quit. Then a line says so.
    pub(super) fn refuses_for_update(&mut self, needs: Needs) -> bool {
        needs == Needs::One(Module::Hexsnap) && self.refuses_while_updating()
    }

    /// Whether Setup runs, so nothing long may start; then a line says so.
    pub(super) fn refuses_while_updating(&mut self) -> bool {
        if self.update_work.setup_runs {
            self.runs.runner.note_seen_line(Phrase::new(WHILE_UPDATING), None, LINE_SHOWN_FOR, Instant::now());
            self.after_runner_input(Vec::new());
        }
        self.update_work.setup_runs
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    /// Each thing that could hold work as Setup runs asks first.
    #[test]
    fn a_recording_an_editor_and_a_routine_wait_for_the_update() {
        let gate = include_str!("../module_gate.rs");
        assert!(gate.contains("self.refuses_for_update(needs) || self.refuses_among(self.modules, needs)"));
        assert!(gate.contains("self.refuses_for_update(Needs::One(Module::Hexsnap)) || !runs_here && "));
        let routines = include_str!("../routines/run.rs");
        for name in ["start_routine", "start_routine_now"] {
            let body = routines.split_once(&format!("fn {name}(")).expect("defined").1;
            let (asks, runs) = (body.find("self.refuses_while_updating()"), body.find("self.settings"));
            assert!(asks.expect("asks") < runs.expect("runs"), "{name}");
        }
    }

    #[test]
    fn the_worker_is_started_ticked_woken_drained_and_stopped_with_hexway() {
        for (source, call) in [
            (include_str!("../metrics.rs"), "self.begin_update_work();"),
            (include_str!("../tick_work.rs"), "self.tick_update_work();"),
            (include_str!("../status/power.rs"), "self.update_work_woke();"),
            (include_str!("../work_drain.rs"), "self.drain_update_work();"),
            (include_str!("../../worker_stops.rs"), "update.signal_stop();"),
            (include_str!("../../worker_stops.rs"), "update.finish_by(deadline);"),
        ] {
            assert!(source.contains(call), "{call}");
        }
    }
}
