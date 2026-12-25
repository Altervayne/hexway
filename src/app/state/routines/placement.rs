//! A routine step's window put in its place on the arranger: checked first
//! here (still the window the step found, of the same generation; not one
//! that refuses Hexway or is not responding), sent with the screen resolved
//! now, and reported to the run however it went, since a window left where
//! its app put it never fails the routine. 500 ms after it lands the window
//! is looked at once more; an app that moved itself back is placed once
//! again and then left alone, and a person dragging it is never fought.

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::super::AppState;
use super::super::run_words::{
    ADMINISTRATOR, BEING_MOVED, CLOSED, NO_ARRANGER, NO_SCREEN_READ, NOT_MOVED, NOT_RESPONDING,
    SCREEN_GONE, UNMOVED, not_placed,
};
use super::super::timers::SETTLE_TIMER;
use crate::app::arranger_jobs::ArrangeJob;
use crate::app::routine::{Effect, FoundWindow, PlaceReport, Ticket};
use crate::app::windows::tracking_rules::still_moving;
use crate::config::{Frame, WindowPlace, WindowState};
use crate::platform::{
    ForeignWindow, PlaceFrame, PlaceOutcome, PlaceState, PlaceTarget, ScreenRectangle,
    accepts_messages,
};
use crate::ui::copy::Phrase;

/// How long after a placement the window is looked at again.
const SETTLE_WAIT: Duration = Duration::from_millis(500);

/// A placement out on the arranger: its step's name, and the screen it fell
/// back from.
pub(in crate::app::state) struct PendingPlacement {
    ticket: Ticket,
    label: Phrase,
    missing: Option<Phrase>,
}

/// A placed window to look at once more.
pub(in crate::app::state) struct Settling {
    window: ForeignWindow,
    generation: u32,
    target: PlaceTarget,
    frame: ScreenRectangle,
    due: Instant,
    /// It was placed again already: the next move is its own.
    again: bool,
}

impl AppState {
    /// Send the step's window to its place; a window that cannot be placed
    /// is reported at once.
    pub(in crate::app::state) fn place_step_window(
        &mut self,
        ticket: Ticket,
        label: &Phrase,
        found: FoundWindow,
        place: &WindowPlace,
    ) -> Vec<Effect> {
        let moving = still_moving(
            &mut self.windows.moving,
            found.window.bits(),
            Instant::now(),
        );
        let entry = self
            .windows
            .model
            .entry_of(found.window)
            .filter(|entry| entry.generation == found.generation);
        let refused = match entry {
            None => Some(not_placed(CLOSED, label)),
            Some(_) if !accepts_messages(found.window) => Some(not_placed(ADMINISTRATOR, label)),
            Some(entry) if entry.reading.flags.hung => Some(not_placed(NOT_RESPONDING, label)),
            // Someone is dragging it: their place wins.
            Some(_) if moving => Some(not_placed(BEING_MOVED, label)),
            Some(_) => None,
        };
        let pick = self.pick_screen(&place.screen);
        let report = match (refused, pick) {
            (Some(why), _) => Some(why),
            (None, None) => Some(not_placed(NO_SCREEN_READ, label)),
            (None, Some(pick)) => {
                let target = PlaceTarget {
                    screen: pick.device_name,
                    frame: match place.frame {
                        Some(Frame::Rect(rect)) => {
                            PlaceFrame::Fractions([rect.left, rect.top, rect.width, rect.height])
                        }
                        Some(Frame::Centered) => PlaceFrame::Centered,
                        None => PlaceFrame::Kept,
                    },
                    state: match place.state {
                        WindowState::Normal => PlaceState::Normal,
                        WindowState::Maximized => PlaceState::Maximized,
                        WindowState::Minimized => PlaceState::Minimized,
                    },
                };
                let job = ArrangeJob::Place {
                    ticket: Some(ticket),
                    generation: found.generation,
                    target,
                };
                if self.send_arrangement(found.window, job) {
                    self.runs.windows.placing.push(PendingPlacement {
                        ticket,
                        label: label.clone(),
                        missing: pick.missing,
                    });
                    None
                } else {
                    Some(not_placed(NO_ARRANGER, label))
                }
            }
        };
        match report {
            Some(why) => {
                self.runs
                    .runner
                    .on_placed(ticket, PlaceReport::NotPlaced(why), Instant::now())
            }
            None => Vec::new(),
        }
    }

    /// The arranger placed a window, or could not.
    pub(in crate::app::state) fn on_placement(
        &mut self,
        window: ForeignWindow,
        generation: u32,
        ticket: Option<Ticket>,
        target: PlaceTarget,
        outcome: PlaceOutcome,
    ) {
        let landed = match outcome {
            PlaceOutcome::Placed(frame) | PlaceOutcome::Clamped(frame) => Some(frame),
            _ => None,
        };
        let settles = target.state == PlaceState::Normal;
        if let (Some(frame), true) = (landed, settles) {
            let again = ticket.is_none();
            self.runs
                .windows
                .settling
                .retain(|settling| settling.window != window);
            self.runs.windows.settling.push(Settling {
                window,
                generation,
                target,
                frame,
                due: Instant::now() + SETTLE_WAIT,
                again,
            });
            let _ = self
                .host
                .handle()
                .start_interval_timer(SETTLE_TIMER, SETTLE_WAIT);
        }
        let Some(ticket) = ticket else {
            return self.note_menu_placement(window, generation, outcome);
        };
        let placing = &mut self.runs.windows.placing;
        let Some(index) = placing.iter().position(|pending| pending.ticket == ticket) else {
            return;
        };
        let pending = placing.remove(index);
        let label = pending.label;
        let report = match (outcome, pending.missing) {
            (PlaceOutcome::Placed(_) | PlaceOutcome::Clamped(_), None) => PlaceReport::Placed,
            (PlaceOutcome::Placed(_) | PlaceOutcome::Clamped(_), Some(missing)) => {
                PlaceReport::OnMainScreen(missing)
            }
            (PlaceOutcome::Failed, _) => PlaceReport::NotPlaced(not_placed(NOT_MOVED, &label)),
            (PlaceOutcome::Unmoved, _) => PlaceReport::NotPlaced(not_placed(UNMOVED, &label)),
            (PlaceOutcome::Refused, _) => PlaceReport::NotPlaced(not_placed(ADMINISTRATOR, &label)),
            (PlaceOutcome::Hung, _) => PlaceReport::NotPlaced(not_placed(NOT_RESPONDING, &label)),
            (PlaceOutcome::Gone, _) => PlaceReport::NotPlaced(not_placed(CLOSED, &label)),
            (PlaceOutcome::NoScreen, _) => PlaceReport::NotPlaced(not_placed(SCREEN_GONE, &label)),
        };
        let effects = self.runs.runner.on_placed(ticket, report, Instant::now());
        self.after_runner_input(effects);
    }

    /// A person started dragging or sizing `bits`: it is theirs now.
    pub(in crate::app::state) fn note_moved_by_hand(&mut self, bits: isize) {
        self.forget_hive_settle(bits);
        self.runs
            .windows
            .settling
            .retain(|settling| settling.window.bits() != bits);
    }

    /// Look again at the placements due: one that moved is placed once more.
    pub(in crate::app::state) fn on_settle_timer(&mut self) {
        self.host.handle().stop_timer(SETTLE_TIMER);
        let now = Instant::now();
        let (due, waiting): (Vec<Settling>, Vec<Settling>) =
            std::mem::take(&mut self.runs.windows.settling)
                .into_iter()
                .partition(|settling| settling.due <= now);
        self.runs.windows.settling = waiting;
        for settling in due {
            let same = self
                .windows
                .model
                .entry_of(settling.window)
                .is_some_and(|entry| entry.generation == settling.generation);
            let moved = settling
                .window
                .visible_frame()
                .is_some_and(|frame| frame != settling.frame);
            if same && moved && !settling.again {
                let job = ArrangeJob::Place {
                    ticket: None,
                    generation: settling.generation,
                    target: settling.target,
                };
                self.send_arrangement(settling.window, job);
            }
        }
        if let Some(next) = self
            .runs
            .windows
            .settling
            .iter()
            .map(|settling| settling.due)
            .min()
        {
            let wait = next.saturating_duration_since(now);
            let _ = self.host.handle().start_interval_timer(SETTLE_TIMER, wait);
        }
    }
}
