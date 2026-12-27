//! The last gate before a module: what is asked of one that is not added is
//! refused, and the run chip says so. Every function that opens a tool, its
//! history or its editor asks here first, so no way in can pass it.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::AppState;
use super::run_chip::LINE_SHOWN_FOR;
use super::settings_lifecycle::SettingsOpening;
use crate::config::{Module, ModuleSet};
use crate::platform::ProgramIdentity;
use crate::ui::{LineOffer, Needs};
use crate::ui::copy::{HISTORY_NEEDS_A_MODULE, Phrase, not_added};

/// What the history's ways in need.
pub(super) const HISTORY: Needs = Needs::Any(ModuleSet::WITH_HISTORY);

/// The line for what needs `needs` while only `added` are, `None` when it runs.
fn missing(added: ModuleSet, needs: Needs) -> Option<Phrase> {
    match needs {
        Needs::One(module) if !added.has(module) => Some(not_added(module)),
        Needs::Any(modules) if !added.shares(modules) => Some(Phrase::new(HISTORY_NEEDS_A_MODULE)),
        Needs::Nothing | Needs::One(_) | Needs::Any(_) => None,
    }
}

/// What the line for `needs` offers: the card of the one module it is about.
/// A module's own program opens no Settings.
fn way_to_add(needs: Needs, in_module: bool) -> Option<LineOffer> {
    match needs {
        Needs::One(module) if !in_module => Some(LineOffer::ModuleCard(module)),
        _ => None,
    }
}

/// What starts with Hexway for the modules added.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct StartedParts {
    /// The modules' history, its writer and its dot.
    pub(super) history: bool,
    /// The clipboard history.
    pub(super) clipboard: bool,
    /// The recordings a crash cut short, saved.
    pub(super) recovery: bool,
}

pub(super) fn started_parts(added: ModuleSet) -> StartedParts {
    StartedParts {
        history: added.shares(ModuleSet::WITH_HISTORY),
        clipboard: added.has(Module::Hexboard),
        recovery: added.has(Module::Hexsnap),
    }
}

impl AppState {
    /// Whether what needs `needs` must not run here; then a line says so.
    pub(super) fn refuses(&mut self, needs: Needs) -> bool {
        self.refuses_for_update(needs) || self.refuses_among(self.modules, needs)
    }

    /// Whether Hexsnap's editor must not open; then a line says so. Another
    /// module's own program opens it on a capture of the history when the
    /// install has Hexsnap.
    pub(super) fn refuses_editor(&mut self) -> bool {
        let runs_here = self.modules.has(Module::Hexsnap);
        self.refuses_for_update(Needs::One(Module::Hexsnap)) || !runs_here && self.refuses_among(self.snap_editors.installed(), Needs::One(Module::Hexsnap))
    }

    fn refuses_among(&mut self, added: ModuleSet, needs: Needs) -> bool {
        let Some(line) = missing(added, needs) else {
            return false;
        };
        self.runs.runner.note_seen_line(line, way_to_add(needs, self.role.is_module()), LINE_SHOWN_FOR, Instant::now());
        self.after_runner_input(Vec::new());
        true
    }

    /// Open Settings at `module`'s card, as the line that it is not added
    /// offers.
    pub(super) fn open_module_card(&mut self, module: Module) {
        self.open_settings(SettingsOpening::Requested);
        if let Some(instance) = self.settings_app.instance.as_mut() {
            let _ = instance.view.show_module_card(module);
            instance.handle.invalidate_all();
        }
    }

    /// The programs whose verbs this process takes.
    pub(crate) fn hosted_programs(&self) -> Vec<ProgramIdentity> {
        self.role.hosted_programs(self.modules)
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{HISTORY, StartedParts, missing, started_parts, way_to_add};
    use crate::config::{Module, ModuleSet};
    use crate::locale::Catalog;
    use crate::ui::{LineOffer, Needs, QuickAction};

    const MODULES: [Module; 4] = [Module::Hexpick, Module::Hexsnap, Module::Hexspan, Module::Hexboard];

    fn line(added: ModuleSet, needs: Needs) -> Option<String> {
        missing(added, needs).map(|line| line.render(Catalog::english()))
    }

    #[test]
    fn a_module_s_action_is_refused_by_name_without_it_and_only_then() {
        for (action, module) in [
            (QuickAction::PickColour, Module::Hexpick),
            (QuickAction::ColourHistory, Module::Hexpick),
            (QuickAction::Measure, Module::Hexspan),
            (QuickAction::SnipRegion, Module::Hexsnap),
            (QuickAction::SnipWindow, Module::Hexsnap),
            (QuickAction::SnipScreen, Module::Hexsnap),
            (QuickAction::SnipAllScreens, Module::Hexsnap),
            (QuickAction::SnipText, Module::Hexsnap),
            (QuickAction::SnipVideo, Module::Hexsnap),
            (QuickAction::PauseClipboard, Module::Hexboard),
            (QuickAction::ResumeClipboard, Module::Hexboard),
        ] {
            assert_eq!(action.needs(), Needs::One(module), "{action:?}");
            assert_eq!(line(ModuleSet::NONE.with(module), action.needs()), None, "{action:?}");
            let others = MODULES.iter().filter(|other| **other != module).fold(ModuleSet::NONE, |set, other| set.with(*other));
            assert_eq!(line(others, action.needs()), Some(format!("{} is not added.", module.name())), "{action:?}");
        }
    }

    #[test]
    fn the_line_about_one_module_leads_to_its_card_from_hexway_alone() {
        for module in MODULES {
            assert_eq!(way_to_add(Needs::One(module), false), Some(LineOffer::ModuleCard(module)));
            assert_eq!(way_to_add(Needs::One(module), true), None, "its own program has no Settings");
        }
        assert_eq!(way_to_add(HISTORY, false), None, "no one card to show");
    }

    #[test]
    fn the_history_needs_any_module_it_keeps_captures_of() {
        assert_eq!(QuickAction::ModuleHistory.needs(), HISTORY);
        for module in [Module::Hexpick, Module::Hexsnap, Module::Hexspan] {
            assert_eq!(line(ModuleSet::NONE.with(module), HISTORY), None, "{module:?}");
        }
        for without in [ModuleSet::NONE, ModuleSet::NONE.with(Module::Hexboard)] {
            assert_eq!(line(without, HISTORY).as_deref(), Some("The history needs Hexpick, Hexsnap or Hexspan."));
        }
    }

    #[test]
    fn what_windows_has_too_and_hexway_s_own_actions_run_with_no_module() {
        for action in [
            QuickAction::Snip,
            QuickAction::ClipboardHistory,
            QuickAction::Converter,
            QuickAction::Lock,
            QuickAction::TrayIcon(7),
            QuickAction::OpenHexwaySettings,
        ] {
            assert_eq!(line(ModuleSet::NONE, action.needs()), None, "{action:?}");
        }
    }

    #[test]
    fn only_the_parts_of_the_modules_added_start_with_hexway() {
        let parts = |history, clipboard, recovery| StartedParts { history, clipboard, recovery };
        for (added, expected) in [
            (ModuleSet::NONE, parts(false, false, false)),
            (ModuleSet::NONE.with(Module::Hexpick), parts(true, false, false)),
            (ModuleSet::NONE.with(Module::Hexsnap), parts(true, false, true)),
            (ModuleSet::NONE.with(Module::Hexspan), parts(true, false, false)),
            (ModuleSet::NONE.with(Module::Hexboard), parts(false, true, false)),
            (ModuleSet::ALL, parts(true, true, true)),
        ] {
            assert_eq!(started_parts(added), expected, "{added:?}");
        }
    }

    /// The source of `name`'s body in `source`.
    fn body<'a>(source: &'a str, name: &str) -> &'a str {
        let start = source.find(&format!("fn {name}(")).unwrap_or_else(|| panic!("{name} is defined"));
        &source[start..start + source[start..].find("\n    }\n").expect("closed")]
    }

    /// Each gate is in its function's source, before what it guards.
    #[test]
    fn every_way_to_a_module_asks_before_it_opens_anything() {
        let session = include_str!("screen_tool/session_host.rs");
        let verbs = include_str!("screen_tool/module_verbs.rs");
        let edits = include_str!("history_edit_run.rs");
        let window = include_str!("settings_windows/module_history.rs");
        let board = include_str!("hexboard/panel_open.rs");
        let host = include_str!("hexboard/mod.rs");
        let startup = include_str!("startup.rs");
        for (source, name, asks, guarded) in [
            (include_str!("actions.rs"), "dispatch_action", "if self.refuses(quick.needs()) {", "match quick {"),
            (session, "toggle_tool", "if self.refuses(kind.needs()) {", "self.open_or_close_tool(kind);"),
            (include_str!("screen_tool/snap_delay.rs"), "trigger_snap", "if self.refuses(ToolKind::Snap.needs()) {", "self.screen_tool.recording"),
            (verbs, "on_module_verbs", "!self.refuses(tool_of(verb).needs())", "self.run_module_verb(verb);"),
            (include_str!("snap_editor/pick.rs"), "pick_for_ink", "installed.has(Module::Hexpick)", "self.toggle_editor_pick();"),
            (edits, "edit_recording", "if self.refuses_editor() {", "self.open_video_editor("),
            (edits, "edit_still", "if self.refuses_editor() {", "self.entry_edits"),
            (window, "open_history_window", "if self.refuses(HISTORY) {", "SettingsInstance::modules_history("),
            (window, "show_colour_history", "if self.refuses(Needs::One(Module::Hexpick)) {", "self.open_colour_history()"),
            (include_str!("module_history/panel.rs"), "open_history_panel", "if self.refuses(HISTORY) {", "self.note_history_opened("),
            (board, "open_clipboard_history", "!self.hexboard.answers_history(", "self.open_board();"),
            (board, "toggle_board", "&& self.hexboard.is_added()", "self.open_board();"),
            (board, "answer_keeping", "= self.hexboard.answer(yes);\n        if !said.is_empty() {", "self.commit_hexpick_change("),
            (host, "sync_hexboard", "self.hexboard.records(", "self.open_hexboard_store();"),
            (include_str!("hexboard/store_host.rs"), "open_store", "|| !self.is_added()", "start()"),
            (startup, "after_started", "if parts.history {", "self.start_module_history();"),
            (startup, "after_started", "if parts.clipboard {", "self.begin_hexboard();"),
            (startup, "after_started", "if parts.recovery {", "self.recover_recordings();"),
        ] {
            let body = body(source, name);
            let asked = body.find(asks).unwrap_or_else(|| panic!("{name} asks: {asks}"));
            let opened = body.find(guarded).unwrap_or_else(|| panic!("{name} runs {guarded}"));
            assert!(asked < opened, "{name} asks before {guarded}");
        }
    }

    /// The openers that ask nothing are reached only through those that do.
    #[test]
    fn an_opener_that_asks_nothing_is_called_only_past_a_gate() {
        let calls = |source: &str, call: &str| source.matches(call).count();
        let session = include_str!("screen_tool/session_host.rs");
        let delay = include_str!("screen_tool/snap_delay.rs");
        assert!(body(session, "toggle_measure").contains("self.toggle_tool(ToolKind::Span);"));
        assert!(body(session, "toggle_pick").contains("self.toggle_tool(ToolKind::Pick);"));
        assert_eq!(calls(session, "self.open_or_close_tool("), 2, "the gate's, and the editor's pick");
        assert_eq!(calls(include_str!("snap_editor/pick.rs"), "self.toggle_editor_pick("), 1);
        assert_eq!(calls(delay, "self.open_snap("), 2, "the trigger, and the end of a delay it began");
        let board = include_str!("hexboard/panel_open.rs");
        for (opener, gated) in [("open_board", ["open_clipboard_history", "toggle_board"]), ("answer_keeping", ["start_keeping", "stop_keeping"])] {
            assert!(board.contains(&format!("\n    fn {opener}(")), "{opener} is private to the panel's file");
            assert_eq!(calls(board, &format!("self.{opener}(")), 2, "{opener}: {gated:?} alone");
            assert!(gated.iter().all(|name| calls(body(board, name), &format!("self.{opener}(")) == 1), "{opener}");
        }
        let shown = [body(board, "open_board"), board].map(|source| calls(source, "StatusPanel::Hexboard(Box::new("));
        assert_eq!(shown, [1, 1], "nothing else shows the panel");
        assert_eq!(calls(include_str!("history_edit_run.rs"), "self.open_video_editor("), 1);
    }
}
