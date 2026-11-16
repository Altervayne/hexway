//! A removal from the history, held for Undo, on the UI thread. What the
//! person removes (from the sheet, the menu, the strip, the Delete key,
//! Remove missing or a Clear) leaves every view at once and is held in
//! memory (`hold`): nothing is written yet. The toast at the window's foot
//! counts down 10 s, and holds its count while the pointer rests on it; Undo
//! puts every entry back where it was. The hold ends, and is written as one
//! purge per store, when its time is up, when the window closes, when the
//! next removal comes (the first is written, the second is held) and as the
//! app quits; a module's entries still held when the history drops are
//! handed to the writer within its stop. A crash before then writes nothing:
//! the entries are all still there at the next start. A colour goes from
//! Hexpick's pick history through its own writer; the favourites are never
//! touched. Notices say what went to the Recycle Bin and what was kept,
//! beside the removal's toast.

// -- Std Imports --
use std::sync::{Arc, PoisonError};
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::super::AppState;
use super::super::timers::tool_timers::HISTORY_UNDO_TIMER;
use super::hold::{Commit, HoldKind};
use crate::app::module_history::{PurgeDone, PurgeOrder, WriterCommand};
use crate::platform::SystemEvent;
use crate::ui::{HistoryNotice, HistoryToast};

/// How long a notice stays, and how many show at once.
const NOTICE_TIME: Duration = Duration::from_secs(6);
const NOTICES_SHOWN: usize = 2;
/// The step of the toast's drain line, and of an inline confirm's arming.
const HISTORY_TICK: Duration = Duration::from_millis(100);

impl AppState {
    /// Take the entries under `keys` out of every view and hold them for
    /// Undo, as `kind` asks. A removal already held is written first.
    pub(in crate::app::state) fn remove_history_items(&mut self, keys: &[u64], kind: HoldKind) {
        let items = self.module_history.items_of(keys);
        if items.is_empty() {
            return;
        }
        if let Some(before) = self.module_history.hold_removal(items, kind, Instant::now()) {
            self.write_commit(before);
        }
        self.history_changed();
    }

    /// Put back what the held removal took, where it was.
    pub(in crate::app::state) fn undo_history_removal(&mut self) {
        if self.module_history.undo_hold() {
            self.history_changed();
        }
    }

    /// Write the held removal, on the window's close, on the quit.
    pub(in crate::app::state) fn commit_history_hold(&mut self) {
        if let Some(commit) = self.module_history.end_hold() {
            self.write_commit(commit);
            self.history_changed();
        }
    }

    /// Send what `commit` asks: each colour out of the pick history, one
    /// purge per store, whose answers come back through the work results.
    pub(super) fn write_commit(&mut self, commit: Commit) {
        for (colour, picked) in commit.colours {
            self.remove_picked_colour(colour, picked);
        }
        let queue = Arc::clone(&self.module_history.purges);
        let poster = self.host.handle().worker_poster();
        let reply: Arc<dyn Fn(PurgeDone) + Send + Sync> = Arc::new(move |done| {
            queue.lock().unwrap_or_else(PoisonError::into_inner).push(done);
            let _ = poster.post_signal(SystemEvent::WorkResultsReady);
        });
        for (module, ids, scope) in commit.purges {
            self.module_history.send(WriterCommand::Purge(PurgeOrder { module, ids, scope, reply: Some(Arc::clone(&reply)) }));
        }
    }

    /// Say `notice` at the window's foot for a while, beside the newest
    /// other one; one of the same kind is replaced.
    pub(in crate::app::state) fn say_history_notice(&mut self, notice: HistoryNotice) {
        let notices = &mut self.module_history.notices;
        notices.retain(|(held, _)| std::mem::discriminant(held) != std::mem::discriminant(&notice));
        notices.push((notice, Instant::now() + NOTICE_TIME));
        let extra = notices.len().saturating_sub(NOTICES_SHOWN);
        notices.drain(..extra);
        self.show_history_toast();
    }

    /// The window closes: what its foot said goes with it, and its tick
    /// stops at its next step.
    pub(in crate::app::state) fn end_history_notice(&mut self) {
        self.module_history.notices.clear();
    }

    /// The list changed by a removal or an Undo: every view shows it.
    pub(super) fn history_changed(&mut self) {
        self.refresh_history_panel(false);
        self.refresh_modules_window(false);
        self.show_history_toast();
    }

    /// Hand the window what its foot says now, and keep the tick running
    /// while anything there, or an inline confirm, counts.
    pub(in crate::app::state) fn show_history_toast(&mut self) {
        let history = &self.module_history;
        let toast = HistoryToast {
            removed: history.hold.as_ref().map(|hold| (hold.items.len(), hold.share())),
            notices: history.notices.iter().map(|(notice, _)| *notice).collect(),
        };
        let mut arming = false;
        if let Some(instance) = self.settings_app.modules_window.as_mut() {
            if instance.view.modules_set_toast(toast) {
                instance.handle.invalidate_all();
            }
            arming = instance.view.modules_arming();
        }
        let wanted = self.module_history.hold.is_some() || !self.module_history.notices.is_empty() || arming;
        let host = self.host.handle();
        match (wanted, self.module_history.ticking) {
            (true, false) => self.module_history.ticking = host.start_interval_timer(HISTORY_UNDO_TIMER, HISTORY_TICK).is_ok(),
            (false, true) => {
                host.stop_timer(HISTORY_UNDO_TIMER);
                self.module_history.ticking = false;
            }
            _ => {}
        }
    }

    /// A step of the window's tick: the held removal counts down and is
    /// written when its time is up, a notice ends, an inline confirm arms.
    pub(in crate::app::state) fn on_history_undo_tick(&mut self) {
        let now = Instant::now();
        let resting = self.settings_app.modules_window.as_ref().is_some_and(|instance| instance.view.modules_toast_rested());
        if let Some(commit) = self.module_history.step_hold(now, resting) {
            self.write_commit(commit);
            self.history_changed();
        }
        self.module_history.notices.retain(|(_, until)| now < *until);
        // The step a confirm arms on draws it armed, as every step before drew it arming.
        let arming = self.settings_app.modules_window.as_ref().is_some_and(|instance| instance.view.modules_arming());
        if arming || std::mem::replace(&mut self.module_history.arming, arming) {
            if let Some(instance) = self.settings_app.modules_window.as_ref() {
                instance.handle.invalidate_all();
            }
        }
        self.show_history_toast();
    }
}
