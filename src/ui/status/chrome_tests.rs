//! The window around a status panel: the shadow's margin on every side but
//! the one flush against a bar.

// -- Crate Imports --
use super::chrome::PanelFrame;
use crate::config::DockEdge;
use crate::render::LogicalSize;

#[test]
fn a_flush_side_has_no_margin_and_the_others_keep_the_shadows() {
    let panel = LogicalSize {
        width: 336.0,
        height: 404.0,
    };
    let docked = PanelFrame {
        flush: Some(DockEdge::Bottom),
        ..PanelFrame::default()
    };
    assert_eq!(docked.window_size(panel), LogicalSize { width: 352.0, height: 412.0 });
    assert_eq!(docked.panel_rect(panel).top, 8.0);
    let left = PanelFrame {
        flush: Some(DockEdge::Left),
        ..PanelFrame::default()
    };
    assert_eq!(left.panel_rect(panel).left, 0.0);
    assert_eq!(PanelFrame::default().window_size(panel).height, 420.0);
}
