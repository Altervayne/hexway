//! A step's window: a launch that started waits for its window when the step
//! has one; a window that appears before word of the start is kept for that
//! attempt; a found window is placed, then the step goes on, whatever the
//! placement says, since placing decides where, never whether, the routine
//! runs. With `if_open`, the application is asked first whether the app is
//! already open: `use` places that window and launches nothing, `skip` ends
//! the step. The run's last line names the windows that went elsewhere.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::chip_text::{DONE, DONE_NOTES, MAIN_SCREEN, NOTES, PLACE_TIMEOUT};
use super::{
    Effect, FoundWindow, PLACE_LIMIT, Phase, PlaceReport, PlannedStep, RoutineRunner, Run,
    StepWork, Ticket,
};
use crate::config::IfOpen;
use crate::ui::copy::Phrase;

impl RoutineRunner {
    /// A launch started: its window is waited for, or the step is done.
    pub(super) fn started(&mut self, ticket: Ticket, now: Instant) -> Vec<Effect> {
        let Some(run) = self.run.as_mut() else {
            return Vec::new();
        };
        let waits = run
            .plan
            .steps
            .get(run.index)
            .is_some_and(|step| step.window.is_some());
        if !waits {
            return self.advance(true, now);
        }
        run.opened += 1;
        run.phase = Phase::WaitingWindow;
        match run
            .early_window
            .take()
            .filter(|(early, _)| *early == ticket)
        {
            Some((_, window)) => self.take_window(window, now),
            None => Vec::new(),
        }
    }

    /// The application found the waiting step's window.
    pub(in crate::app) fn on_window_found(
        &mut self,
        ticket: Ticket,
        window: FoundWindow,
        now: Instant,
    ) -> Vec<Effect> {
        if self.is_current(ticket, |phase| matches!(phase, Phase::Launching)) {
            if let Some(run) = self.run.as_mut() {
                run.early_window = Some((ticket, window));
            }
            return Vec::new();
        }
        if !self.is_current(ticket, |phase| matches!(phase, Phase::WaitingWindow)) {
            return Vec::new();
        }
        self.take_window(window, now)
    }

    /// The application's answer to whether the step's app is open: the open
    /// window, or `None`.
    pub(in crate::app) fn on_open_window(
        &mut self,
        ticket: Ticket,
        open: Option<FoundWindow>,
        now: Instant,
    ) -> Vec<Effect> {
        if !self.is_current(ticket, |phase| matches!(phase, Phase::FindingOpen)) {
            return Vec::new();
        }
        let Some(run) = self.run.as_mut() else {
            return Vec::new();
        };
        let Some(step) = run.plan.steps.get(run.index).cloned() else {
            return Vec::new();
        };
        let if_open = step.window.as_ref().map(|window| window.if_open);
        match (open, if_open) {
            (Some(window), Some(IfOpen::Use)) => self.take_window(window, now),
            (Some(_), Some(IfOpen::Skip)) => self.advance(false, now),
            _ => {
                run.phase = Phase::Launching;
                launch_effects(&step, ticket)
            }
        }
    }

    /// A window of the waiting step's app was open before the step began,
    /// so a timeout can say it may have been used.
    pub(in crate::app) fn note_open_existed(&mut self, ticket: Ticket) {
        if let Some(run) = self.run.as_mut().filter(|run| run.ticket == ticket) {
            run.open_existed = true;
        }
    }

    /// A placement finished.
    pub(in crate::app) fn on_placed(
        &mut self,
        ticket: Ticket,
        report: PlaceReport,
        now: Instant,
    ) -> Vec<Effect> {
        if !self.is_current(ticket, |phase| matches!(phase, Phase::Placing { .. })) {
            return Vec::new();
        }
        if let Some(run) = self.run.as_mut() {
            match report {
                PlaceReport::Placed => {}
                PlaceReport::OnMainScreen(screen) => run.on_main_screen.push(screen),
                PlaceReport::NotPlaced(why) => run.not_placed.push(why),
            }
        }
        self.advance(false, now)
    }

    /// The step's window is known: place it, or go on.
    fn take_window(&mut self, window: FoundWindow, now: Instant) -> Vec<Effect> {
        let Some(run) = self.run.as_mut() else {
            return Vec::new();
        };
        let index = run.index;
        run.found[index] = Some(window);
        let Some(step) = run.plan.steps.get(index) else {
            return Vec::new();
        };
        match step.window.as_ref().and_then(|work| work.place.clone()) {
            Some(place) => {
                run.phase = Phase::Placing {
                    until: now + PLACE_LIMIT,
                };
                vec![Effect::Place {
                    ticket: run.ticket,
                    label: step.label.clone(),
                    window,
                    place,
                }]
            }
            None => self.advance(false, now),
        }
    }

    /// A placement that never answered: the step goes on without it.
    pub(super) fn placement_timed_out(&mut self, now: Instant) -> Vec<Effect> {
        let label = self.current_label();
        if let Some(run) = self.run.as_mut() {
            run.not_placed
                .push(Phrase::new(PLACE_TIMEOUT).with_phrase("step", label));
        }
        self.advance(false, now)
    }
}

/// What a step with a window starts with: the search for its window, then
/// its launch; a window step that launches nothing only searches.
pub(super) fn launch_effects(step: &PlannedStep, ticket: Ticket) -> Vec<Effect> {
    let mut effects = Vec::new();
    if let Some(window) = &step.window {
        effects.push(Effect::WatchWindows {
            ticket,
            matcher: window.matcher.clone(),
        });
    }
    if let StepWork::Launch {
        request,
        watch_exit,
    } = &step.work
    {
        effects.push(Effect::Launch {
            ticket,
            label: step.label.clone(),
            request: request.clone(),
            watch_exit: *watch_exit,
            timeout: step.timeout,
        });
    }
    effects
}

/// How a run that went through ends: its line, and the window to bring
/// forward.
pub(super) fn done(run: &Run) -> (Phrase, Option<FoundWindow>) {
    let mut notes = run.not_added.clone();
    notes.extend(run.not_placed.iter().cloned());
    if let Some(screen) = run.on_main_screen.first() {
        let count = run.on_main_screen.len();
        notes.push(Phrase::counted(MAIN_SCREEN, count).with_phrase("screen", screen.clone()));
    }
    let joined = notes.into_iter().reduce(|first, next| {
        Phrase::new(NOTES)
            .with_phrase("first", first)
            .with_phrase("next", next)
    });
    let line = match joined {
        Some(notes) => Phrase::new(DONE_NOTES).with_phrase("notes", notes),
        None => Phrase::new(DONE),
    };
    let finish = match run.plan.finish_on {
        Some(index) => run.found.get(index).copied().flatten(),
        None => run.found.iter().rev().find_map(|found| *found),
    };
    (line, finish)
}
