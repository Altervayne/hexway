//! The quick ring in the application. Its shortcut opens it at the pointer,
//! on the pointer's screen (`open`, in the order `opening` holds), unless
//! something forbids it (`gate`); it shows the person's items (`content`),
//! follows the pointer and the keys (`steer`, pure, and `events`, which carries
//! out the answers), and goes on a pick or on anything that takes the person
//! elsewhere (`close`). The app in front keeps the focus throughout. Its
//! window, its surface and the hook that takes its keys live only while it is
//! open.

// Submodules.
mod close;
mod content;
mod events;
mod gate;
mod open;
mod opening;
mod steer;
#[cfg(test)]
mod steer_tests;

pub(super) use close::gone_at;
pub(super) use open::RingWindow;

// -- Crate Imports --
use crate::platform::{RingKeysHook, WindowHandle};

/// What `AppState` keeps for the ring.
#[derive(Default)]
pub(super) struct RingSide {
    /// The ring on screen. One fading out is the exit book's.
    open: Option<RingWindow>,
    /// Made at the first opening. It runs no thread and hooks nothing while
    /// no ring is open.
    keys: Option<RingKeysHook>,
}

impl RingSide {
    /// Whether `window` is the open ring's.
    pub(super) fn owns(&self, window: WindowHandle) -> bool {
        self.open.as_ref().is_some_and(|ring| ring.handle == window)
    }

    /// Take no more keys from the app in front.
    pub(super) fn let_keys_go(&mut self) {
        if let Some(keys) = &mut self.keys {
            keys.close();
        }
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::RingSide;

    #[test]
    fn nothing_is_made_before_a_ring_opens() {
        let mut side = RingSide::default();
        side.let_keys_go();
        assert!(side.open.is_none() && side.keys.is_none());
    }

    /// The source of `name`'s body in `source`.
    fn body<'a>(source: &'a str, name: &str) -> &'a str {
        let start = source.find(&format!("fn {name}(")).unwrap_or_else(|| panic!("{name} is defined"));
        &source[start..start + source[start..].find("\n    }\n").expect("closed")]
    }

    /// The gate's own logic is tested on a faked desk; what stands behind that
    /// desk in the application is read from its source.
    #[test]
    fn the_shortcut_asks_the_gate_and_each_fact_reads_its_own_source() {
        let open = include_str!("open.rs");
        let shortcut = body(open, "on_ring_shortcut");
        let asks = shortcut.find("if may_open(facts) {").expect("the gate is asked");
        assert!(shortcut.contains("let facts = OpenFacts::at(self);"));
        assert!(asks < shortcut.find("self.open_ring(").expect("a ring opens"));
        let masks = shortcut.find("for_each(mask_hotkey_modifiers)").expect("the modifiers are masked");
        assert!(masks < shortcut.find("OpenFacts::at(self)").expect("the facts"), "before anything slower");
        assert_eq!(open.matches("self.open_ring(").count(), 1, "nothing else opens one");
        for (fact, source) in [
            ("is_module", "self.role.is_module()"),
            ("exclusive_fullscreen", "exclusive_fullscreen_front()"),
            ("own_screen_tool", "self.screen_tool.holds_bars()"),
            ("other_screen_tool", "other_overlay_shows()"),
            ("recording_shortcut", "AppState::recording_shortcut(self)"),
            ("device_lost", "self.render_device_lost"),
            ("displays_settling", "self.topology_settling"),
            ("quitting", "self.screen_tool.quitting()"),
        ] {
            let read = body(open, fact).lines().nth(1).expect("one line").trim();
            assert_eq!(read, source, "{fact}");
        }
    }

    /// Each event that ends a ring reaches it from a place no test can run,
    /// so each call is read from its source.
    #[test]
    fn everything_that_ends_a_ring_is_wired_to_it() {
        let handler = include_str!("../event_handler.rs");
        let quit = include_str!("../screen_tool/recording/deferred_exit.rs");
        for (source, name, call) in [
            (include_str!("../window_tracking.rs"), "on_windows_changed", "self.ring_saw_foreground();"),
            (include_str!("../topology.rs"), "begin_topology_settle", "self.close_ring();"),
            (include_str!("../render_recovery.rs"), "note_render_failure", "self.close_ring();"),
            (include_str!("../screen_tool/before_grab.rs"), "hide_transients_now", "self.close_ring();"),
            (include_str!("../tick_work.rs"), "run_system_event", "SystemEvent::RingInput => self.on_ring_input(),"),
            (include_str!("../hive_hotkeys.rs"), "on_numbered_hotkeys", "self.on_ring_shortcut(press)"),
            (include_str!("../quit_stops.rs"), "drop", "self.ring.let_keys_go();"),
            (quit, "stop_recordings_for_exit", "self.close_ring();"),
            (handler, "on_redraw", "self.redraw_ring(window)"),
            (handler, "on_mouse_input", "self.on_ring_mouse(event);"),
            (handler, "on_mouse_input", "self.on_leaving_ring_mouse(window, event)"),
            (handler, "on_resize", "self.ring_resized(window, physical_size, dpi)"),
        ] {
            assert!(body(source, name).contains(call), "{name} calls {call}");
        }
        let routing = include_str!("../tick_work.rs");
        let away = &routing[routing.find("SystemEvent::SessionLocked |").expect("the lock's arm")..];
        assert!(away[..away.find("\n            }").expect("closed")].contains("self.close_ring();"));
    }
}
