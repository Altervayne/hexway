//! The quick ring in the application. Its shortcut opens it at the pointer,
//! on the pointer's screen (`open`, in the order `opening` holds), unless
//! something forbids it (`gate`); it shows the person's items (`content`),
//! each as what it opens stands (`resolve`), follows the pointer and the keys
//! (`steer`, pure, and `events`, which carries out the answers, `heard` bringing
//! the two hooks together), and goes on a
//! pick, which runs (`run`), or on anything that takes the person elsewhere
//! (`close`). The app in front keeps the focus throughout. Settings shows and
//! changes the items (`ring_settings`). The ring's window, its surface and the
//! hook that takes its keys live only while it is open. A mouse side button
//! opens it too, once the settings name one (`side_button`).

// Submodules.
mod close;
mod content;
mod events;
mod gate;
mod heard;
mod open;
mod opening;
mod pointer;
mod resolve;
#[cfg(test)]
mod not_added_tests;
#[cfg(test)]
mod resolve_tests;
#[cfg(test)]
mod ring_logo_tests;
mod ring_settings;
#[cfg(test)]
mod ring_settings_tests;
#[cfg(test)]
mod ring_transfer_tests;
mod run;
#[cfg(test)]
mod run_tests;
#[cfg(test)]
mod elevated_tests;
mod screen_use;
#[cfg(test)]
mod second_ring_tests;
mod side_button;
#[cfg(test)]
mod side_button_tests;
mod steer;
#[cfg(test)]
mod steer_tests;

pub(super) use close::gone_at;
pub(super) use open::RingWindow;
#[cfg(test)]
pub(super) use ring_settings_tests::offered_app_names;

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
    side_button: side_button::ButtonWatch,
}

impl RingSide {
    /// Whether `window` is the open ring's.
    pub(super) fn owns(&self, window: WindowHandle) -> bool {
        self.open.as_ref().is_some_and(|ring| ring.handle == window)
    }

    /// The keys of the pictures the open ring draws.
    pub(super) fn pictures(&self) -> &[u64] {
        self.open.as_ref().map_or(&[], |ring| ring.subject.pictures.as_slice())
    }

    /// Take no more keys from the app in front.
    pub(super) fn let_keys_go(&mut self) {
        if let Some(keys) = &mut self.keys {
            keys.close();
        }
    }

    /// Take no new press of the side button; one held is seen through.
    pub(super) fn let_side_button_go(&mut self) {
        self.side_button.let_go();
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
        let pressed = body(open, "ring_pressed");
        let asks = pressed.find("if self.ring_may_open(opener) {").expect("the gate is asked");
        assert!(asks < pressed.find("self.open_ring(").expect("a ring opens"));
        let may = body(open, "ring_may_open");
        assert!(may.contains("may_open(OpenFacts::at(self, fullscreen))"));
        assert!(may.contains("Opener::Shortcut(_) => exclusive_fullscreen_front(),"));
        assert!(may.contains("Opener::SideButton | Opener::Click => fullscreen_app_front(),"));
        let shortcut = body(open, "on_ring_shortcut");
        let masks = shortcut.find("for_each(mask_hotkey_modifiers)").expect("the modifiers are masked");
        assert!(body(open, "open_ring").contains("Opener::SideButton | Opener::Click => (self.ring_shortcut(), true),"), "it closes that ring too");
        assert!(body(open, "hook_keys").contains("hook_ring_keys(self.shortcut, !self.press.by_button, self.click)"));
        assert!(masks < shortcut.find("self.ring_pressed(").expect("the press"), "before anything slower");
        assert_eq!(open.matches("self.open_ring(").count(), 1, "nothing else opens one");
        for (fact, source) in [
            ("is_module", "self.role.is_module()"),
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

    /// What a pick does behind the desk its order is tested on.
    #[test]
    fn a_pick_leaves_the_screen_and_runs_by_the_paths_shared_with_the_rest() {
        let in_order = |source: &str, name: &str, calls: &[&str]| {
            let body = body(source, name);
            let place = |call: &&str| body.find(call).unwrap_or_else(|| panic!("{name} calls {call}"));
            let places: Vec<usize> = calls.iter().map(place).collect();
            assert!(places.is_sorted(), "{name} calls {calls:?} in this order");
        };
        let run = include_str!("run.rs");
        let desk = &run[run.find("impl RunDesk for Pick").expect("the desk")..];
        in_order(desk, "hide", &["close_ring()", "finish_exits_for_picture()", "flush_composition()"]);
        in_order(run, "pick_ring_item", &["self.terminal_command(run)", "tools.starts_one(run)", "run_in_order("]);
        in_order(
            run,
            "run_ring_item",
            &[
                "note_held_chord(chord)",
                "self.run_record(",
                "self.start.visible",
                "run_command(",
                "self.toggle_hive(",
                "self.run_or_ask_in_start(run)",
                "forget_hotkey_chord()",
            ],
        );
        let records = include_str!("../setup/record_runs.rs");
        in_order(records, "run_record", &["self.run_or_ask_in_start("]);
        in_order(
            records,
            "run_or_ask_in_start",
            &[
                "self.ask_before(&run).is_none()",
                "self.run_from_start(run)",
                "self.open_start(",
                "self.start.visible",
                "self.run_or_ask(run)",
            ],
        );
        let hives = include_str!("../hive_hotkeys.rs");
        in_order(
            hives,
            "toggle_hive",
            &["self.hives.active.as_deref() == Some(id)", "self.put_windows_back()", "self.bring_hive_forward_from("],
        );
        assert!(body(hives, "on_numbered_hotkeys").contains("self.toggle_hive(&id)"), "as its hotkey does");
    }

    /// The side button's hook follows the setting and the quit, and its gate is
    /// told by each thing it depends on.
    #[test]
    fn the_side_button_follows_the_settings_and_its_gate_what_it_depends_on() {
        let hives = include_str!("../hive_hotkeys.rs");
        let quit = include_str!("../screen_tool/recording/deferred_exit.rs");
        let capture = include_str!("../settings_hotkeys.rs");
        for (source, name, call) in [
            (hives, "sync_hive_hotkeys", "self.sync_side_button();"),
            (quit, "stop_recordings_for_exit", "self.sync_side_button();"),
            (include_str!("../quit_stops.rs"), "drop", "self.ring.let_side_button_go();"),
            (include_str!("../pop_out/follow.rs"), "follow_fullscreen_with", "self.follow_side_gate();"),
            (include_str!("../topology.rs"), "begin_topology_settle", "self.follow_side_gate();"),
            (include_str!("../render_recovery.rs"), "note_render_failure", "self.follow_side_gate();"),
            (capture, "begin_shortcut_capture", "self.follow_side_gate();"),
            (capture, "stop_shortcut_capture", "self.follow_side_gate();"),
            (capture, "on_shortcut_capture_timeout", "self.follow_side_gate();"),
            (include_str!("../tick_work.rs"), "run_timer_tick", "self.tick_side_button();"),
            (include_str!("open.rs"), "open_ring", "self.follow_side_gate();"),
            (include_str!("close.rs"), "close_ring", "self.follow_side_gate();"),
            (include_str!("../screen_tool/session_host.rs"), "open_or_close_tool", "self.follow_side_gate();"),
            (include_str!("../screen_tool/holds.rs"), "release_screen_tool_holds", "self.follow_fullscreen("),
        ] {
            assert!(body(source, name).contains(call), "{name} calls {call}");
        }
        let follow = body(include_str!("../pop_out/follow.rs"), "follow_fullscreen_with");
        assert!(follow.find("self.follow_side_gate();") < follow.find("holds_bars()"), "a screen tool open or not");
        let after = |source: &str, name: &str, set: &str, call: &str| {
            let body = body(source, name);
            assert!(body.find(set).expect("set") < body.find(call).expect("told"), "{name} tells it after {set}");
        };
        after(include_str!("../topology.rs"), "begin_topology_settle", "self.topology_settling = true;", "self.follow_side_gate();");
        after(include_str!("../render_recovery.rs"), "note_render_failure", "self.render_device_lost = true;", "self.follow_side_gate();");
        after(include_str!("../screen_tool/session_host.rs"), "open_or_close_tool", "self.screen_tool.waiting = Some(", "self.follow_side_gate();");
        after(include_str!("../screen_tool/session_host.rs"), "end_screen_tool", "session.take()", "self.release_screen_tool_holds(");
        after(include_str!("../screen_tool/cancel.rs"), "drop_waiting_grab", "waiting.take()", "self.release_screen_tool_holds(");
        after(quit, "stop_recordings_for_exit", "exit_asked = Some(asked);", "self.sync_side_button();");
    }

    /// The ring in a picture or a film of the screen, and a button still down
    /// on it: each read from the place that decides it.
    #[test]
    fn the_ring_is_in_no_picture_and_keeps_the_release_of_a_button_down_on_it() {
        let open = include_str!("open.rs");
        assert!(body(open, "make_ring").contains("let recorded = self.app.screen_tool.recording_runs();"));
        assert!(body(open, "new").contains("if recorded && !set_capture_exclusion(&window, true)"));
        let exits = body(include_str!("../surface_exit/exits.rs"), "finish_exits_for_picture");
        assert!(exits.contains("if self.keep_ring_unseen(serial) => self.book_ring_exit(serial)"));
        let grab = body(include_str!("../screen_tool/before_grab.rs"), "hide_transients_now");
        assert!(grab.contains("self.finish_exits_for_picture();") && !grab.contains("finish_all_exits"));
        let content = include_str!("content.rs");
        assert!(body(content, "look_up_ring_items").contains("records.picks()"), "both rings' items are looked up");
        let jump = include_str!("events.rs").split("impl AnswerDesk for AppState").nth(1).expect("the desk");
        let jump = body(jump, "jump");
        assert!(jump.contains("takes_along(cursor_position())"), "no pointer is pulled from another screen");
        assert!(body(content, "request_ring_pictures").contains("every_ring()"), "and their pictures fetched");
        let probe = body(content, "request_ring_probe");
        assert!(probe.contains("ImageryWork::ProbePaths") && !content.contains("request_probe("));
    }

    /// What the workers bring reaches the open ring.
    #[test]
    fn what_lands_while_a_ring_is_open_shows_on_it() {
        let landing = include_str!("../apps_list/landing.rs").split("impl ListDesk for AppState").nth(1).expect("the desk");
        for (source, name, call) in [
            (include_str!("open.rs"), "open_ring", "self.look_up_ring_items();"),
            (include_str!("../account.rs"), "on_imagery_answer", "self.ring_paths_probed(results)"),
            (include_str!("../apps_list.rs"), "drain_app_lists", "follow_lists(self, "),
            (landing, "hand_out", "self.refresh_ring();"),
            (include_str!("../apps_list/program_names.rs"), "on_programs_read", "self.refresh_ring();"),
            (include_str!("../imagery/imagery_drain.rs"), "drain_icons", "self.ring_pictures_settled(&settled_keys);"),
        ] {
            assert!(body(source, name).contains(call), "{name} calls {call}");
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
