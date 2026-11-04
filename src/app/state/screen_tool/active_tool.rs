//! Which screen tool a session runs, and that tool's state. The session
//! itself, its frames, its overlays, its holds and its exits, are the same
//! for both.

// -- Crate Imports --
use crate::screen_tools::{PickTool, SpanTool};

/// A screen tool.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ToolKind {
    Span,
    Pick,
}

/// The tool of an open session, with its state.
pub(super) enum ActiveTool {
    Span(SpanTool),
    Pick(PickTool),
}

impl ActiveTool {
    pub(super) fn kind(&self) -> ToolKind {
        match self {
            ActiveTool::Span(_) => ToolKind::Span,
            ActiveTool::Pick(_) => ToolKind::Pick,
        }
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{ActiveTool, ToolKind};
    use crate::screen_tools::{Mode, PickTool, SpanTool, Unit};

    #[test]
    fn each_tool_reports_its_own_kind_whatever_its_settings() {
        let kinds: Vec<ToolKind> = [Mode::Spacing, Mode::Line, Mode::Box]
            .into_iter()
            .map(|mode| ActiveTool::Span(SpanTool::new(mode, Unit::ScaledPixels, false)).kind())
            .chain([1, 3, 5].map(|side| ActiveTool::Pick(PickTool::new(side)).kind()))
            .collect();
        let wanted = [ToolKind::Span, ToolKind::Span, ToolKind::Span, ToolKind::Pick, ToolKind::Pick, ToolKind::Pick];
        assert_eq!(kinds, wanted);
        assert_ne!(ToolKind::Span, ToolKind::Pick, "a trigger of the other tool is told apart from its own");
    }
}
