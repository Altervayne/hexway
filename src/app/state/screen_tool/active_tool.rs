//! Which screen tool a session runs, and that tool's state. The session
//! itself, its frames, its overlays, its holds and its exits, are the same
//! for all three.

// -- Crate Imports --
use crate::config::Module;
use crate::screen_tools::{PickTool, SnapTool, SpanTool};
use crate::ui::Needs;

/// A screen tool.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ToolKind {
    Span,
    Pick,
    Snap,
}

impl ToolKind {
    /// The module this tool is.
    pub(super) fn needs(self) -> Needs {
        Needs::One(match self {
            ToolKind::Span => Module::Hexspan,
            ToolKind::Pick => Module::Hexpick,
            ToolKind::Snap => Module::Hexsnap,
        })
    }
}

/// The tool of an open session, with its state.
pub(super) enum ActiveTool {
    Span(SpanTool),
    Pick(PickTool),
    /// Boxed: Hexsnap's tool is far the largest.
    Snap(Box<SnapTool>),
}

impl ActiveTool {
    pub(super) fn kind(&self) -> ToolKind {
        match self {
            ActiveTool::Span(_) => ToolKind::Span,
            ActiveTool::Pick(_) => ToolKind::Pick,
            ActiveTool::Snap(_) => ToolKind::Snap,
        }
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{ActiveTool, ToolKind};
    use crate::screen_tools::{Mode, PickTool, SnapKind, SnapMode, SnapOffer, SnapTool, SpanTool, Unit};

    #[test]
    fn each_tool_reports_its_own_kind_whatever_its_settings() {
        let kinds: Vec<ToolKind> = [Mode::Spacing, Mode::Line, Mode::Box]
            .into_iter()
            .map(|mode| ActiveTool::Span(SpanTool::new(mode, Unit::ScaledPixels, false)).kind())
            .chain([1, 3, 5].map(|side| ActiveTool::Pick(PickTool::new(side)).kind()))
            .chain([SnapKind::Photo, SnapKind::Video].map(|kind| {
                let offer = SnapOffer { screens: 1, text: false, video: true };
                ActiveTool::Snap(Box::new(SnapTool::new(kind, SnapMode::Region, offer, 0))).kind()
            }))
            .collect();
        let wanted = [
            ToolKind::Span,
            ToolKind::Span,
            ToolKind::Span,
            ToolKind::Pick,
            ToolKind::Pick,
            ToolKind::Pick,
            ToolKind::Snap,
            ToolKind::Snap,
        ];
        assert_eq!(kinds, wanted);
        assert_ne!(ToolKind::Span, ToolKind::Pick, "a trigger of the other tool is told apart from its own");
    }
}
