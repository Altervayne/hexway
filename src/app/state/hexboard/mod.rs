//! The clipboard history in the application: the watch is brought in line
//! with Hexboard's file and its pause as Hexway starts, at each change made in
//! the app, after a sleep and when a timed pause runs out. Nothing watches
//! those files: an edit by hand is taken in when the side files are next read
//! again.

// Submodules.
mod watch_host;

pub(super) use watch_host::HexboardSide;

// -- Std Imports --
use std::time::{SystemTime, UNIX_EPOCH};

// -- Crate Imports --
use super::AppState;
use crate::config::{hexboard_state_path, load_hexboard_state};
use crate::platform::{ClipboardWatch, SystemEvent};
use watch_host::{Watching, wanted_rules};

/// UTC milliseconds since 1970.
fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |since| u64::try_from(since.as_millis()).unwrap_or(u64::MAX))
}

impl AppState {
    /// Read the pause and start the watch when the file asks for it.
    pub(super) fn begin_hexboard(&mut self) {
        self.hexboard.pause = Some(load_hexboard_state(hexboard_state_path().as_deref()).paused);
        self.sync_hexboard();
    }

    /// The side files were read again: so is the pause, once it has been read.
    pub(super) fn reread_hexboard_pause(&mut self) {
        if self.hexboard.pause.is_some() {
            self.begin_hexboard();
        }
    }

    /// Start, stop or re-rule the watch as things are now.
    pub(super) fn sync_hexboard(&mut self) {
        let side = &self.settings_app.hexboard;
        let rules = wanted_rules(self.role, &side.board_settings(), side.exclusions(), self.hexboard.pause, now());
        let poster = self.host.handle().worker_poster();
        self.hexboard.follow(rules, |rules| {
            let watch = ClipboardWatch::start(rules, poster, SystemEvent::ClipboardCaptured)?;
            Ok(Box::new(watch) as Box<dyn Watching>)
        });
    }

    /// The watch left captures waiting: nothing stores them yet.
    pub(super) fn on_clipboard_captured(&mut self) {
        self.hexboard.drain();
    }

    /// On each clock tick: a timed pause that ran out ends.
    pub(super) fn tick_hexboard(&mut self) {
        if self.hexboard.end_pause(now()) {
            self.sync_hexboard();
        }
    }

    /// The machine woke: a change made while it slept is read once.
    pub(super) fn on_hexboard_resumed(&mut self) {
        self.tick_hexboard();
        if !self.hexboard.look() {
            self.sync_hexboard();
        }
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
            (routing, "run_system_event", "self.on_hexboard_resumed();"),
            (routing, "run_system_event", "SystemEvent::ClipboardCaptured => self.on_clipboard_captured(),"),
            (quit, "stop_recordings_for_exit", "self.hexboard.end_for_quit();"),
            (stops, "drop", "self.hexboard.signal_stop();"),
            (stops, "drop", "self.hexboard.finish_by(deadline);"),
        ] {
            assert!(body(source, name).contains(call), "{name} calls {call}");
        }
        let resumed = &routing[routing.find("SystemEvent::Resumed => {").expect("the wake's arm")..];
        assert!(resumed[..resumed.find("\n            }").expect("closed")].contains("self.on_hexboard_resumed();"));
    }
}
