//! The clipboard history in the application: the watch is brought in line
//! with Hexboard's file and its pause as Hexway starts, at each change made in
//! the app, after a sleep and when a timed pause runs out. Nothing watches
//! those files: an edit by hand is taken in when the side files are next read
//! again. What the watch captures is kept by the store's worker. While the
//! file says not to record, no worker starts before the panel opens, and the
//! pause is not read. Without Hexboard nothing of it starts at all (`consent`).

// Submodules.
mod answer_save;
#[cfg(test)]
mod answer_save_tests;
mod board_page;
mod consent;
#[cfg(test)]
mod consent_tests;
mod content_reader;
mod copy_reader;
mod copy_writer;
mod delete_hold;
#[cfg(test)]
mod delete_hold_tests;
mod history_clock;
mod history_keeper;
mod history_model;
mod item_acts;
mod keeper_index;
#[cfg(test)]
mod keeper_tests;
mod leave_out;
#[cfg(test)]
mod limits_tests;
mod locate;
#[cfg(test)]
mod look_tests;
mod look_worker;
mod owed_changes;
mod panel_feed;
mod panel_open;
mod panel_place;
mod paste;
mod paste_glue;
#[cfg(test)]
mod paste_harness;
#[cfg(test)]
mod paste_tests;
mod paste_words;
mod pause_run;
mod person_acts;
#[cfg(test)]
mod person_acts_tests;
mod pick_first;
mod privacy_acts;
#[cfg(test)]
mod reader_tests;
#[cfg(test)]
mod put_back_tests;
mod record_retry;
mod standing_rules;
mod store_host;
mod store_requests;
#[cfg(test)]
mod store_tests;
mod store_worker;
#[cfg(test)]
mod test_captures;
mod watch_host;
#[cfg(test)]
mod welcome_win_v_tests;
mod win_v;

pub(super) use watch_host::HexboardSide;

// -- Std Imports --
use std::time::{Instant, SystemTime, UNIX_EPOCH};

// -- Crate Imports --
use super::AppState;
use super::timers::tool_timers::CLIPBOARD_SAVE_TIMER;
use crate::app::session_end::SessionEndWork;
use crate::app::settings_writer::FLUSH_TIMEOUT;
use crate::config::{HistoryStore, hexboard_state_path, hexboard_store_path, load_hexboard_state};
use crate::platform::{
    AccountKeys, ClipboardWatch, SystemEvent, free_space, rename_never_replacing, set_session_end_action,
};
use history_clock::Moment;
use history_keeper::HistoryKeeper;
use store_host::limits_of;
use store_worker::StoreWorker;
use watch_host::{Watching, wanted_rules};

/// UTC milliseconds since 1970.
fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |since| u64::try_from(since.as_millis()).unwrap_or(u64::MAX))
}

fn moment() -> Moment {
    Moment { utc: now(), run: Instant::now() }
}

impl AppState {
    /// Start the watch and its store when the file asks for them.
    pub(super) fn begin_hexboard(&mut self) {
        self.sync_hexboard();
    }

    /// The side files were read again: so is the pause, once it has been read.
    pub(super) fn reread_hexboard_pause(&mut self) {
        if self.hexboard.pause.is_some() {
            self.read_hexboard_pause();
            self.sync_hexboard();
        }
    }

    fn read_hexboard_pause(&mut self) {
        self.hexboard.take_read_pause(load_hexboard_state(hexboard_state_path().as_deref()).paused, moment());
    }

    /// Start, stop or re-rule the watch as things are now. It starts once the
    /// store holds the right to record.
    pub(super) fn sync_hexboard(&mut self) {
        self.follow_board_hotkey();
        self.follow_win_v();
        let captures = self.hexboard.records(&self.settings_app.hexboard.board_settings()) && !self.role.is_module();
        if !captures {
            // Read again once the file says to record.
            self.hexboard.pause = None;
        } else {
            if self.hexboard.pause.is_none() {
                self.read_hexboard_pause();
            }
            self.open_hexboard_store();
        }
        let side = &self.settings_app.hexboard;
        let paused = self.hexboard.is_paused(moment());
        let rules = wanted_rules(self.role, &self.hexboard, &side.board_settings(), side.exclusions(), paused);
        let may_record = self.hexboard.may_record(rules.as_ref(), moment());
        self.hexboard.follow_limits(limits_of(&self.settings_app.hexboard.board_settings()), moment());
        let poster = self.host.handle().worker_poster();
        self.hexboard.follow(rules.filter(|_| may_record), |rules| {
            Ok(Box::new(ClipboardWatch::start(rules, poster)?) as Box<dyn Watching>)
        });
        self.refresh_board_page();
    }

    /// Start the store's worker, which reads the list and hears the limits.
    pub(super) fn open_hexboard_store(&mut self) {
        let Some(folder) = hexboard_store_path() else {
            return;
        };
        let poster = self.host.handle().worker_poster();
        let notify = move || {
            let _ = poster.post_signal(SystemEvent::WorkResultsReady);
        };
        let open = move || {
            let store = HistoryStore::new(folder.clone(), Box::new(AccountKeys), rename_never_replacing);
            HistoryKeeper::open(folder, store, free_space, moment())
        };
        if self.hexboard.open_store(Instant::now(), || StoreWorker::spawn(open, notify)) {
            self.hexboard.follow_limits(limits_of(&self.settings_app.hexboard.board_settings()), moment());
            self.hexboard.send_unsent(moment());
            if let Some(store) = &self.hexboard.store {
                set_session_end_action(SessionEndWork::SaveClipboard.rank(), store.session_end_save(FLUSH_TIMEOUT, moment));
            }
        }
    }

    /// The watch left captures waiting: the store keeps them.
    pub(super) fn on_clipboard_captured(&mut self) {
        self.hexboard.hand_over(limits_of(&self.settings_app.hexboard.board_settings()), moment());
        self.refresh_board(false);
    }

    /// Take what the store answered.
    pub(super) fn drain_hexboard_store(&mut self) {
        let asks = self.hexboard.take_news(Instant::now());
        if asks.disarm {
            self.host.handle().stop_timer(CLIPBOARD_SAVE_TIMER);
        }
        if let Some(delay) = asks.arm {
            if let Err(error) = self.host.handle().start_interval_timer(CLIPBOARD_SAVE_TIMER, delay) {
                eprintln!("hexway: the clipboard history is written at once, its timer refused: {error}");
                self.hexboard.save_history(moment());
            }
        }
        if asks.granted {
            self.sync_hexboard();
        }
        if asks.free {
            self.on_clipboard_captured();
        }
        self.write_unsealed();
        self.say_first_copy();
        self.take_act_outcomes();
        self.take_board_news();
    }

    /// The changes to the list rested long enough to be written in one go.
    pub(super) fn on_clipboard_save_timer(&mut self) {
        self.host.handle().stop_timer(CLIPBOARD_SAVE_TIMER);
        self.hexboard.save_history(moment());
    }

    /// On each clock tick: a timed pause that ran out ends, and a store or a
    /// right to record that failed is tried again, as is an install's record.
    /// Hexboard's page follows Windows' own option too.
    pub(super) fn tick_hexboard(&mut self) {
        self.retry_install_record();
        let resumed = self.hexboard.end_pause(moment());
        if self.hexboard.store_retry_due(Instant::now()) || resumed {
            self.sync_hexboard();
        }
        self.refresh_board_page();
    }

    /// The machine woke: a change made while it slept is read once.
    pub(super) fn on_hexboard_resumed(&mut self) {
        self.tick_hexboard();
        if !self.hexboard.look() {
            self.sync_hexboard();
        }
    }

    /// A quit began: nothing more is recorded, and the store writes what it
    /// holds while the rest of the quit runs.
    pub(super) fn end_hexboard_for_quit(&mut self) {
        self.save_owed_answer();
        self.hexboard.end_for_quit(limits_of(&self.settings_app.hexboard.board_settings()), moment());
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    /// The source of `name`'s body in `source`.
    fn body<'a>(source: &'a str, name: &str) -> &'a str {
        let start = source.find(&format!("fn {name}(")).unwrap_or_else(|| panic!("{name} is defined"));
        &source[start..start + source[start..].find("\n    }\n").expect("closed")]
    }

    /// The app's calls into this module are made where nothing else tests
    /// them, so each is read from its source.
    #[test]
    fn every_call_that_keeps_the_watch_right_is_made() {
        let startup = include_str!("../startup.rs");
        let commits = include_str!("../hexpick_files/commits.rs");
        let routing = include_str!("../tick_work.rs");
        let quit = include_str!("../screen_tool/recording/deferred_exit.rs");
        let stops = include_str!("../quit_stops.rs");
        for (source, name, call) in [
            (startup, "after_started", "self.begin_hexboard();"),
            (commits, "follow_hexpick_change", "self.sync_hexboard();"),
            (commits, "refresh_hexpick_from_disk", "self.reread_hexboard_pause();"),
            (include_str!("../hexpick_files/outcomes.rs"), "take_disk_change", "self.sync_hexboard();"),
            (routing, "run_timer_tick", "self.tick_hexboard();"),
            (include_str!("mod.rs"), "tick_hexboard", "self.retry_install_record();"),
            (include_str!("record_retry.rs"), "retry_install_record", "self.hexboard.close_removed(moment());"),
            (routing, "run_system_event", "self.on_hexboard_resumed();"),
            (routing, "run_system_event", "SystemEvent::ClipboardCaptured => self.on_clipboard_captured(),"),
            (routing, "run_system_event", "SystemEvent::ClipboardWritten => self.on_clipboard_written(),"),
            (routing, "run_tool_tick", "ToolTick::ClipboardPaste => self.on_clipboard_paste_timer(),"),
            (include_str!("mod.rs"), "drain_hexboard_store", "self.write_unsealed();"),
            (quit, "stop_recordings_for_exit", "self.end_hexboard_for_quit();"),
            (stops, "drop", "self.hexboard.signal_stop();"),
            (stops, "drop", "self.hexboard.finish_by(deadline);"),
            (stops, "drop", "self.hexboard.finish_store(&mut budget);"),
            (routing, "run_tool_tick", "ToolTick::ClipboardSave => self.on_clipboard_save_timer(),"),
            (include_str!("../work_drain.rs"), "drain_work_results", "self.drain_hexboard_store();"),
            (include_str!("mod.rs"), "drain_hexboard_store", "self.take_board_news();"),
            (include_str!("mod.rs"), "drain_hexboard_store", "self.take_act_outcomes();"),
            (routing, "run_tool_tick", "ToolTick::ClipboardBoard => self.on_board_step(),"),
            (include_str!("panel_feed.rs"), "board_closed", "self.end_board_acts();"),
            (include_str!("../actions.rs"), "dispatch_action", "QuickAction::ClipboardHistory => self.open_clipboard_history(),"),
            (include_str!("../topology.rs"), "begin_topology_settle", "self.close_board(true);"),
            (include_str!("../status/quiet_side.rs"), "follow_quiet", "self.follow_board_hiding();"),
        ] {
            assert!(body(source, name).contains(call), "{name} calls {call}");
        }
        let stopped = body(stops, "drop");
        let at = |call: &str| stopped.find(call).unwrap_or_else(|| panic!("{call} is made"));
        assert!(at("self.hexboard.finish_store(") < at("end_process_now("), "written before the process ends");
        let sync = body(include_str!("mod.rs"), "sync_hexboard");
        assert!(
            sync.contains("self.hexboard.records(") && sync.contains("if !captures {"),
            "nothing is read with capture off"
        );
        let resumed = &routing[routing.find("SystemEvent::Resumed => {").expect("the wake's arm")..];
        assert!(resumed[..resumed.find("\n            }").expect("closed")].contains("self.on_hexboard_resumed();"));
    }

    /// The panel remembers the window in front before it takes the focus,
    /// pastes while it still has the focus to give, says yes in one key, and
    /// a lock closes it.
    #[test]
    fn the_panel_s_steps_come_in_their_order() {
        let open = include_str!("panel_open.rs");
        for (name, steps) in [
            ("open_board", &["self.hexboard.board.start.take()", "self.remember_paste_target(", "self.show_status_panel("][..]),
            ("paste_from_board", &["self.paste_history_item(id, plain);", "self.close_status_flyout(!given);"]),
            ("on_board_key", &["typed_key_is_held()", "return;", "start_key_event(event)", "if outcome.dismiss {", "escape_down = true;", "self.leave_keeping_focus();"]),
            ("start_keeping", &["self.answer_keeping(true, win_v);", "self.refresh_board(true);"]),
            ("stop_keeping", &["self.answer_keeping(false, None);", "self.refresh_board(true);"]),
            ("answer_keeping", &["self.hexboard.answer(yes);", "self.with_win_v(win_v)", "self.commit_hexpick_change(", "self.sync_hexboard();"]),
        ] {
            let mut rest = body(open, name);
            for step in steps {
                rest = rest.split_once(step).unwrap_or_else(|| panic!("{name}: {step} in its place")).1;
            }
        }
        let mut run = body(include_str!("../run_asks.rs"), "close_start_and_run");
        for step in ["self.note_start_stand();", "self.close_start(", "self.run_from_start(run);", "self.forget_start_stand();"] {
            run = run.split_once(step).unwrap_or_else(|| panic!("{step} in its place")).1;
        }
        assert_eq!(include_str!("../run_asks.rs").matches("self.run_from_start(").count(), 1, "every run Start closes for");
        let shown = body(include_str!("../status/panel_window.rs"), "show_status_panel");
        assert!(shown.find("self.end_board_leave();") < shown.find("self.settle_exit("));
        let locked = include_str!("../tick_work.rs").split_once("SystemEvent::SessionLocked | ").expect("the lock's arm").1;
        assert!(locked.split_once("\n            }").expect("closed").0.contains("self.close_board(true);"));
    }
}
