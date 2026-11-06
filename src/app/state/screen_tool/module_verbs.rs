//! The verbs a module's own program hands Hexway (`hexpick.exe`, and
//! `hexpick.exe --measure` for Hexspan): each opens its tool as its action
//! does. A verb is idempotent: while a session is open or its grab under
//! way, it stays as it is, never closed by a second launch.

// -- Crate Imports --
use super::super::AppState;
use super::active_tool::ToolKind;
use crate::platform::{ModuleVerb, take_module_verbs};

/// The tool `verb` opens.
fn tool_of(verb: ModuleVerb) -> ToolKind {
    match verb {
        ModuleVerb::Pick => ToolKind::Pick,
        ModuleVerb::Measure => ToolKind::Span,
    }
}

impl AppState {
    /// Open the tool of each verb handed over, unless one is open already.
    pub(in crate::app::state) fn on_module_verbs(&mut self) {
        for verb in take_module_verbs() {
            if self.screen_tool.session.is_some() || self.screen_tool.waiting.is_some() {
                continue;
            }
            self.toggle_tool(tool_of(verb));
        }
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{ToolKind, tool_of};
    use crate::platform::ModuleVerb;

    #[test]
    fn hexpick_s_launch_opens_the_loupe_and_its_measure_launch_opens_hexspan() {
        assert_eq!(tool_of(ModuleVerb::Pick), ToolKind::Pick);
        assert_eq!(tool_of(ModuleVerb::Measure), ToolKind::Span);
    }
}
