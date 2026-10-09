//! What the arranger says on the run chip, never silently: a window that
//! refuses Hexway's requests (one run as administrator) is said at once, and a
//! minimize or close no sign of the window answers in time is said as
//! `unanswered_notice` decides.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::AppState;
use super::timers::REQUEST_ANSWER_TIMER;
use crate::app::windows::bar_place::program_name;
use crate::app::windows::identity::program_path;
use crate::app::windows::request_follow::{ArrangeAct, Unanswered, unanswered_notice};
use crate::platform::ForeignWindow;

impl AppState {
    /// A window refused a request: remember it, so the menus say why, and say
    /// so now on the run chip.
    pub(super) fn report_refused(&mut self, window: ForeignWindow, act: ArrangeAct) {
        if !self.windows.refused.contains(&window) {
            self.windows.refused.push(window);
        }
        let name = self.arranged_name(window);
        let verb = act.verb();
        self.say_on_chip(
            name.clone(),
            format!("{name} runs as administrator: {verb} it from its own window."),
        );
    }

    /// Wait for the next request to run out of time, if any is out.
    pub(super) fn arm_request_answer(&mut self) {
        if let Some(due) = self.windows.follow.next_due() {
            let wait = due.saturating_duration_since(Instant::now());
            let _ = self
                .host
                .handle()
                .start_interval_timer(REQUEST_ANSWER_TIMER, wait);
        }
    }

    /// Say each request no sign of its window answered in time, as
    /// `unanswered_notice` decides: a window not responding acts once it
    /// recovers, since the request waits in its queue; a minimize may have
    /// been dropped unseen; a close may be waiting on the app's own question.
    pub(super) fn on_request_answer_timer(&mut self) {
        self.host.handle().stop_timer(REQUEST_ANSWER_TIMER);
        for (window, act) in self.windows.follow.overdue(Instant::now()) {
            if !window.is_alive() {
                continue;
            }
            let hung = self
                .windows
                .model
                .entry_of(window)
                .is_some_and(|entry| entry.reading.flags.hung);
            let Some(notice) = unanswered_notice(act, hung) else {
                continue;
            };
            let name = self.arranged_name(window);
            let verb = act.verb();
            let line = match notice {
                Unanswered::NotResponding => {
                    format!("{name} is not responding: it will {verb} if it recovers.")
                }
                Unanswered::MaybeAdministrator => {
                    format!("{name} did not respond; it may run as administrator.")
                }
            };
            self.say_on_chip(name, line);
        }
        self.arm_request_answer();
    }

    /// The name a window's notice gives it: its app's, else its program's.
    pub(super) fn arranged_name(&self, window: ForeignWindow) -> String {
        self.windows
            .model
            .entry_of(window)
            .map(|entry| {
                self.windows.lookup.app_of(entry).map_or_else(
                    || program_name(program_path(entry)),
                    |app| app.display_name.clone(),
                )
            })
            .filter(|name| !name.is_empty())
            .unwrap_or_else(|| "The window".to_owned())
    }

    /// Say `line` about `name` on the run chip, and on the error stream.
    pub(super) fn say_on_chip(&mut self, name: String, line: String) {
        eprintln!("hexway: {line}");
        self.runs.runner.notify(&name, line, Instant::now());
        self.after_runner_input(Vec::new());
    }
}
