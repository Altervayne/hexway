//! The module role's path read from its source: what a module's own program
//! runs never reaches the taskbar's start, its hotkeys, its takeover, its
//! tray, a topology rebuild or Hexway's settings writer, and a setup's quit
//! request ends it, once a recording's file is finished.

/// The source of `name`'s body in `source`: from its signature to the
/// first line that closes it at the method's indent.
fn method_body<'a>(source: &'a str, name: &str) -> &'a str {
    let start = source.find(&format!("fn {name}(")).unwrap_or_else(|| panic!("{name} is defined"));
    let end = source[start..].find("\n    }\n").map_or(source.len(), |end| start + end);
    &source[start..end]
}

/// Every call the module path must never make.
const NEVER: [&str; 10] = [
    "guard_taskbar",
    "follow_tray_role",
    "open_setup_and_takeover",
    "sync_hotkeys",
    "begin_topology_settle",
    "spawn_settings_workers",
    "spawn_workers",
    "after_started",
    "begin_hexboard",
    "self.start()",
];

#[test]
fn the_module_path_never_starts_the_taskbar_s_parts() {
    let startup = include_str!("../state/startup.rs");
    let routing = include_str!("../state/tick_work.rs");
    let module_branch = {
        let start = routing.find("if self.role.is_module() {").expect("the module branch");
        let end = routing[start..].find("\n        }\n").expect("its end") + start;
        &routing[start..end]
    };
    let paths = [
        ("run_module", include_str!("mod.rs")),
        ("module_role", include_str!("module_role.rs")),
        ("start_module", method_body(startup, "start_module")),
        ("module verbs", include_str!("../state/screen_tool/module_verbs.rs")),
        ("module events", module_branch),
    ];
    for (part, source) in paths {
        for call in NEVER {
            assert!(!source.contains(call), "{part} calls {call}");
        }
    }
    let run = include_str!("mod.rs");
    assert!(run.contains("app_state.start_module()?;") && run.contains("finish_starting(host_handle, "));
    let finished = run.find("finish_starting(host_handle, ").expect("finished first");
    assert!(finished < run.find("open_module_verb(").expect("then the verb"), "a losing launch freezes nothing");
}

#[test]
fn a_module_never_registers_a_hotkey_or_opens_the_settings() {
    let guarded = [
        ("start_hotkey.rs", include_str!("../state/start_hotkey.rs"), "sync_start_hotkey"),
        ("hive_hotkeys.rs", include_str!("../state/hive_hotkeys.rs"), "sync_hive_hotkeys"),
        ("side_button.rs", include_str!("../state/ring/side_button.rs"), "sync_side_button"),
        ("print_screen_key.rs", include_str!("../state/print_screen_key.rs"), "sync_print_screen_key"),
        ("win_key.rs", include_str!("../state/win_key.rs"), "sync_win_key_hook"),
        ("settings_lifecycle.rs", include_str!("../state/settings_lifecycle.rs"), "open_settings"),
    ];
    for (file, source, method) in guarded {
        let body = method_body(source, method);
        let first = body.lines().skip(1).map(str::trim).find(|line| !line.starts_with("//") && !line.is_empty());
        assert_eq!(first, Some("if self.role.is_module() {"), "{file}: {method} refuses first");
    }
    let startup = include_str!("../state/startup.rs");
    assert!(startup.contains("if role.is_module() { Default::default() } else { plan_bars("), "no bar is planned");
}

#[test]
fn the_module_s_clock_close_settings_and_bars_each_take_its_own_path() {
    let routing = include_str!("../state/tick_work.rs");
    assert!(routing.contains("TimerTick::Clock if self.role.is_module() => {"));
    let module_clock = &routing[routing.find("TimerTick::Clock if self.role.is_module()").expect("its clock")..];
    assert!(module_clock.contains("self.mark_busy_for_setup();\n                self.end_module_when_idle();"));
    let clock = routing.find("TimerTick::Clock if self.role.is_module()").expect("the module's clock");
    assert!(clock < routing.find("TimerTick::Clock => {").expect("Hexway's clock"), "it comes first");
    let quit = include_str!("../state/quit.rs");
    let outside = method_body(quit, "exit_from_outside");
    let first = outside.lines().skip(1).map(str::trim).find(|line| !line.starts_with("//") && !line.is_empty());
    assert_eq!(first, Some("if self.role.is_module() {"));
    assert!(outside.contains("return self.exit_after_recordings();"), "no taskbar to give back, a recording finished");
    // The settings a module reads come as a type with no path.
    let run = include_str!("mod.rs");
    let read_only = run.find("struct ReadOnlySettings {").expect("the read-only type");
    let fields = &run[read_only..read_only + run[read_only..].find('}').expect("its end")];
    assert!(!fields.contains("paths"), "it cannot carry a path");
    assert!(run.contains("StartupSettings { config_file, config_file_bytes, session, paths: None }"));
    assert!(run.contains("config::read_settings_only(") && !run.contains("load_settings("), "read, never swept");
    let opening = include_str!("../state/screen_tool/open_session.rs");
    let hidden = "if self.role.is_module() {\n            overlays.iter_mut().for_each(|overlay| overlay.bar = BarState::without_link());";
    assert!(opening.contains(hidden), "a module's bars show no link to every shortcut");
}

#[test]
fn a_module_notes_its_history_through_the_same_seam_and_starts_its_writer_itself() {
    let seam = include_str!("../state/module_history/mod.rs");
    let notes = include_str!("../state/module_history/note.rs");
    for (part, source) in [("the history's state", seam), ("its notes", notes)] {
        assert!(!source.contains("is_module"), "{part} runs the same in either role");
        for call in NEVER {
            assert!(!source.contains(call), "{part} calls {call}");
        }
    }
    assert!(method_body(seam, "start_writer").contains("ModuleHistoryWriter::spawn("), "started on its own, with no worker spawn");
    assert!(method_body(notes, "note_history").contains("self.module_history.send("));
    let startup = include_str!("../state/startup.rs");
    let built = &startup[startup.find("Ok(AppState {").expect("the one construction")..];
    assert!(built.contains("module_history: ModuleHistoryApp::new(StoreFolders::local(), WriterHands::SYSTEM).listing("), "every role holds it");
    assert!(method_body(startup, "start_module").contains("self.start_module_history();"), "a module starts its writer");
    assert!(method_body(startup, "after_started").contains("self.start_module_history();"), "so does Hexway, once started");
    let fields = include_str!("../state/app_state.rs");
    let field = |name: &str| fields.find(&format!("pub(super) {name}: ")).unwrap_or_else(|| panic!("{name} is a field"));
    assert!(field("module_history") < field("workers"), "it drops first");
}

#[test]
fn every_birth_point_notes_in_a_module_as_in_hexway() {
    let births = [
        ("text read", include_str!("../state/screen_tool/snap_text.rs"), "on_recognized", "self.note_text_read("),
        ("a measure", include_str!("../state/screen_tool/span_copy.rs"), "copy_measurement", "self.note_measure("),
        ("a recording's end", include_str!("../state/screen_tool/recording/lifecycle.rs"), "say_recording_end", "self.note_recording_end("),
        ("recovered files", include_str!("../state/screen_tool/recording/recovery_worker.rs"), "drain_recovery", "self.note_recovered("),
        ("a still", include_str!("../state/screen_tool/snap_history.rs"), "note_finished_capture", "self.note_capture("),
    ];
    for (part, source, method, note) in births {
        let body = method_body(source, method);
        assert!(body.contains(note) && !body.contains("is_module"), "{part}: noted in either role");
    }
    // The process waits for what is still to be noted: text being read, a
    // capture's answers, a recording's file.
    let open = method_body(include_str!("../state/screen_tool/module_verbs.rs"), "module_open");
    for fact in ["snap_text: tool.snap_text.awaits()", "snap_pending: tool.snap_pending.is_some()", "recording: tool.records()"] {
        assert!(open.contains(fact), "{fact}");
    }
}

#[test]
fn a_module_s_history_window_keeps_it_running_and_its_path_calls_nothing_of_the_taskbar() {
    let opening = include_str!("../state/settings_windows/module_history.rs");
    let path = [
        ("the window's opening and close", opening),
        ("its rows", include_str!("../state/module_history/window.rs")),
        ("its pictures", include_str!("../state/module_history/thumbs.rs")),
        ("its acts", include_str!("../state/module_history/panel_actions.rs")),
        ("its removals", include_str!("../state/module_history/undo.rs")),
        ("its hold", include_str!("../state/module_history/hold.rs")),
        ("its deletes", include_str!("../state/module_history/actions.rs")),
        // The reads show the dot only in Hexway.
        ("its reads", include_str!("../state/module_history/read.rs")),
        ("the ways in", include_str!("../state/module_history/reach.rs")),
        ("the launcher it starts", method_body(include_str!("../state/launches.rs"), "send_to_launcher")),
    ];
    for (part, source) in path {
        for call in NEVER {
            assert!(!source.contains(call), "{part} calls {call}");
        }
    }
    for (part, source) in &path[1..7] {
        assert!(!source.contains("is_module"), "{part} runs the same in either role");
    }
    let open = method_body(include_str!("../state/screen_tool/module_verbs.rs"), "module_open");
    assert!(open.contains("panes.modules_window.is_some(),"), "the window keeps the program running");
    assert!(open.contains("history_work: self.history_work().map(|work| work.holds(now)),"), "and so does its work in flight");
    let work = method_body(include_str!("../state/screen_tool/module_verbs.rs"), "history_work");
    assert!(work.contains("[recycling, copying, self.launches_awaited()]"));
    // Every launch passes one function, which starts the worker a module's
    // program has not started yet.
    let launches = include_str!("../state/launches.rs");
    let send = method_body(launches, "send_to_launcher");
    assert!(send.contains("if self.workers.launcher.is_none() {") && send.contains("self.spawn_launcher()"));
    assert_eq!(launches.matches("launcher.request(").count(), 1, "only there");
    let reach = include_str!("../state/module_history/reach.rs");
    for way in ["link_way", "keyboard_way"] {
        assert!(method_body(reach, way).contains("if module {\n        return Way::Window;"), "{way}: the window, never a panel");
    }
    // Its removal held for Undo is written as it closes, as the program quits, and as the history drops.
    assert!(method_body(opening, "close_modules_history").contains("self.commit_history_hold();"));
    let quit = include_str!("../state/screen_tool/recording/deferred_exit.rs");
    assert!(method_body(quit, "exit_after_recordings").contains("self.commit_history_hold();"));
    let seam = include_str!("../state/module_history/mod.rs");
    let dropped = &seam[seam.find("impl Drop for ModuleHistoryApp").expect("its drop")..];
    assert!(method_body(dropped, "drop").contains("self.commit_held_entries();"));
    // Nothing of the dot runs: no light, no read for it, no `state.ini`.
    let pip = include_str!("../state/module_history/pip.rs");
    for method in ["start_history_pip", "light_history_pip"] {
        let first = method_body(pip, method).lines().skip(1).map(str::trim).find(|line| !line.starts_with("//") && !line.is_empty());
        assert_eq!(first, Some("if self.role.is_module() {"), "{method} refuses first");
    }
    let window = method_body(opening, "open_history_window");
    assert_eq!(window.matches("self.note_history_opened(").count(), 2);
    assert_eq!(window.matches("if seen && counts_as_seen(").count(), 2, "only through the seen rule, false in a module");
}

#[test]
fn a_pick_an_editor_asked_for_is_routed_before_any_copy_history_or_chip_line() {
    let commit = method_body(include_str!("../state/screen_tool/pick_input.rs"), "commit_pick");
    let at = |call: &str| commit.find(call).unwrap_or_else(|| panic!("commit_pick calls {call}"));
    let routed = at("give_pick_to_editor(");
    for later in ["copy_to_clipboard(", "add_to_history(", "KeptPick"] {
        assert!(routed < at(later), "routed before {later}");
    }
}

#[test]
fn a_setup_s_quit_request_ends_a_module_once_its_recording_is_finished() {
    use super::{ModuleEvent, module_event};
    use crate::platform::SystemEvent;
    assert_eq!(module_event(SystemEvent::QuitForSetup), ModuleEvent::End);
    let routing = include_str!("../state/tick_work.rs");
    assert!(routing.contains("ModuleEvent::End => return self.quit_module_for_setup(),"));
    let ending = method_body(include_str!("../state/quit.rs"), "quit_module_for_setup");
    assert!(ending.contains("self.note_setup_ask();\n        self.exit_after_recordings();"), "noted as Setup's, a recording's file first");
    // The request is let through to every program's host, and Setup walks
    // every program's hosts.
    let roles = include_str!("../../platform/window_roles.rs");
    assert!(roles.contains("allow_quit_for_setup(host.handle().hwnd());"));
    let quit = include_str!("../../platform/quit_for_setup.rs");
    assert!(quit.contains("PROGRAMS\n        .iter()"));
}
