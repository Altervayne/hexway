//! The verbs a module's own program asks for (`hexpick.exe` the loupe,
//! `hexspan.exe` the ruler): handed to Hexway, each opens its
//! tool as its action does; in the module's own process, the launch's verb
//! opens it there. A verb is idempotent: while a session is open or its grab
//! under way, it stays as it is, never closed by a second launch. A module's
//! own process ends on its clock once nothing of it is open or on its way.

// -- Crate Imports --
use super::super::AppState;
use super::super::surface_exit::SurfaceId;
use super::active_tool::ToolKind;
use crate::app::standalone::{ModuleFacts, ModuleOpen, ends_now};
use crate::platform::{ForeignWindow, ModuleVerb, request_exit, take_module_verbs};

/// The tool `verb` opens.
fn tool_of(verb: ModuleVerb) -> ToolKind {
    match verb {
        ModuleVerb::Pick => ToolKind::Pick,
        ModuleVerb::Measure => ToolKind::Span,
    }
}

/// Whether a verb opens its tool: not while a session is open or its grab
/// is under way.
fn opens(session_open: bool, grab_waiting: bool) -> bool {
    !session_open && !grab_waiting
}

impl AppState {
    /// Open the tool of each verb handed over, unless one is open already;
    /// a module's own program refuses another module's verb, opening nothing.
    pub(in crate::app::state) fn on_module_verbs(&mut self) {
        for verb in take_module_verbs() {
            if !self.role.hosts(verb.module()) {
                continue;
            }
            if opens(self.screen_tool.session.is_some(), self.screen_tool.waiting.is_some()) {
                self.toggle_tool(tool_of(verb));
            }
        }
    }

    /// In a module's own process: open the launch's tool, the focus going
    /// back to `return_to` when it closes.
    pub fn open_module_verb(&mut self, verb: ModuleVerb, return_to: Option<ForeignWindow>) {
        self.screen_tool.launch_return = return_to;
        self.toggle_tool(tool_of(verb));
    }

    /// What a module's process has open or on its way.
    fn module_open(&self) -> ModuleOpen {
        let (tool, panes) = (&self.screen_tool, &self.settings_app);
        ModuleOpen::from(ModuleFacts {
            session: tool.session.is_some(),
            grab_waiting: tool.waiting.is_some(),
            refreezing: tool.refreezing.is_some(),
            chip_shown: self.runs.chip.shown,
            chip_leaving: self.exits.is_leaving(SurfaceId::RunChip),
            windows: [panes.history_window.is_some(), panes.instance.is_some(), panes.record.is_some()],
            snap_pending: tool.snap_pending.is_some(),
            snap_delay: tool.snap_delay.is_some(),
            snap_chip: tool.snap_chip.showing(),
        })
    }

    /// End a module's own process once nothing of it is open: its loop ends,
    /// and the writers save what they hold as they drop.
    pub(in crate::app::state) fn end_module_when_idle(&mut self) {
        if ends_now(self.module_open()) {
            request_exit();
        }
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{ToolKind, opens, tool_of};
    use crate::platform::ModuleVerb;

    #[test]
    fn hexpick_s_launch_opens_the_loupe_and_its_measure_launch_opens_hexspan() {
        assert_eq!(tool_of(ModuleVerb::Pick), ToolKind::Pick);
        assert_eq!(tool_of(ModuleVerb::Measure), ToolKind::Span);
    }

    #[test]
    fn a_verb_opens_its_tool_only_when_nothing_is_open_or_on_its_way() {
        assert!(opens(false, false));
        assert!(!opens(true, false), "an open session stays as it is");
        assert!(!opens(false, true), "a grab under way stays as it is");
        assert!(!opens(true, true));
    }
}
