//! What the arranger says on the run chip, never silently: a window that
//! refused every call of a request (one run as administrator) is said and
//! remembered as refusing; a look that found a window slow or unmoved is said
//! but proves no refusal, so the window keeps its normal rows. A minimize or
//! close no sign of the window answers in time is said as `unanswered_notice`
//! decides. A restore of a minimized window run as administrator, and a
//! minimize of one, are looked at again shortly and said when they did not
//! happen.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::AppState;
use super::hive_words::{NO_RESPONSE, THE_WINDOW, hung_line, refused_line, refused_restore_line};
use super::timers::{REQUEST_ANSWER_TIMER, RESTORE_CHECK_TIMER};
use crate::app::windows::bar_place::program_name;
use crate::app::windows::identity::program_path;
use crate::app::windows::request_follow::{ArrangeAct, Unanswered, mark_refused, unanswered_notice};
use crate::app::windows::restore_check::{CheckAct, CheckAction, LookFacts, check_action};
use crate::locale::Catalog;
use crate::platform::{
    ForeignWindow, is_ghost, minimize_async, switch_back, trace_look, window_cloaked, window_hidden,
};
use crate::ui::copy::Phrase;

impl AppState {
    /// A window refused `act`: say so on the run chip. The window is not
    /// remembered as refusing here; that is for a request every call of which
    /// was refused (`remember_refused`).
    pub(super) fn say_refused(&mut self, window: ForeignWindow, act: ArrangeAct) {
        // Windows' own picture of a hung window refuses, not its app.
        if is_ghost(window) {
            return self.say_hung(window, act);
        }
        let name = self.arranged_name(window);
        let line = refused_line(name.clone(), act);
        self.say_on_chip(name, line);
    }

    /// A window not responding is still up after `act`: say it acts once it
    /// recovers.
    fn say_hung(&mut self, window: ForeignWindow, act: ArrangeAct) {
        let name = self.arranged_name(window);
        let line = hung_line(name.clone(), act);
        self.say_on_chip(name, line);
    }

    /// A window run as administrator stayed minimized after a click: Windows
    /// refused the restore. Say so on the run chip.
    fn say_restore_blocked(&mut self, window: ForeignWindow) {
        let name = self.arranged_name(window);
        let line = refused_restore_line(name.clone());
        self.say_on_chip(name, line);
    }

    /// A click or a routine asked a minimized window run as administrator to
    /// come back (`switched`: the fallback already ran): look at it again
    /// shortly, since Windows may drop the restore unseen. Each window has its
    /// own time; the one timer runs for the earliest.
    pub(super) fn watch_restore(&mut self, window: ForeignWindow, switched: bool) {
        self.windows.follow.restores.watch(window, CheckAct::Restore, switched, Instant::now());
        self.arm_restore_check();
    }

    /// A minimize of a window run as administrator was taken (`fallback`: by
    /// the show-minimized after the post was refused): look at it shortly,
    /// since Windows may drop it unseen.
    pub(super) fn watch_minimize(&mut self, window: ForeignWindow, fallback: bool) {
        self.windows.follow.restores.watch(window, CheckAct::Minimize, fallback, Instant::now());
        self.arm_restore_check();
    }

    fn arm_restore_check(&mut self) {
        let Some(due) = self.windows.follow.restores.arm_for() else {
            return;
        };
        let wait = due.saturating_duration_since(Instant::now());
        if self.host.handle().start_interval_timer(RESTORE_CHECK_TIMER, wait).is_err() {
            self.windows.follow.restores.timer_failed();
        }
    }

    /// Look at each window whose time has come: a restore still minimized is
    /// switched to, once per click, and said blocked when still minimized after
    /// that; a minimize still up gets the show-minimized, once per ask, and is
    /// said refused when still up after that.
    pub(super) fn on_restore_check_timer(&mut self) {
        self.host.handle().stop_timer(RESTORE_CHECK_TIMER);
        let steps = self.windows.follow.restores.look(Instant::now(), |window| {
            let flags = window.flags();
            LookFacts {
                alive: window.is_alive(),
                minimized: flags.minimized,
                hidden: window_hidden(window),
                cloaked: window_cloaked(window),
                hung: flags.hung,
            }
        });
        for (window, step) in steps {
            trace_look(window, step);
            let action = check_action(step);
            if action.marks_refused() {
                self.remember_refused(window);
            }
            match action {
                CheckAction::Nothing => {}
                CheckAction::SwitchBack => switch_back(window),
                CheckAction::MinimizeFallback => {
                    minimize_async(window);
                }
                CheckAction::SayRefused(act) => self.say_refused(window, act),
                CheckAction::SayHung(act) => self.say_hung(window, act),
                CheckAction::SayRestoreBlocked => self.say_restore_blocked(window),
            }
        }
        self.arm_restore_check();
    }

    /// Remember that `window` refuses Hexway, so the menus say why and its
    /// close row is withdrawn.
    pub(super) fn remember_refused(&mut self, window: ForeignWindow) {
        if !is_ghost(window) {
            mark_refused(&mut self.windows.refused, window);
        }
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
            let line = match notice {
                Unanswered::NotResponding => hung_line(name.clone(), act),
                Unanswered::MaybeAdministrator => {
                    Phrase::new(NO_RESPONSE).with_phrase("window", name.clone())
                }
            };
            self.say_on_chip(name, line);
        }
        self.arm_request_answer();
    }

    /// The name a window's notice gives it: its app's, else its program's.
    pub(super) fn arranged_name(&self, window: ForeignWindow) -> Phrase {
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
            .map_or_else(|| Phrase::new(THE_WINDOW), Phrase::verbatim)
    }

    /// Say `line` about `name` on the run chip, and on the error stream.
    pub(super) fn say_on_chip(&mut self, name: Phrase, line: Phrase) {
        eprintln!("hexway: {}", line.render(Catalog::english()));
        self.runs.runner.notify(name, line, Instant::now());
        self.after_runner_input(Vec::new());
    }
}
