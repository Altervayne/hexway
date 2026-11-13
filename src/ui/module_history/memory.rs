//! What the history window remembers past its close, for the session: the
//! size the person sized it to, the screen it was on and the view of the
//! pictures they chose, a grid or a list. Nothing of it is written to a file.

// -- Crate Imports --
use super::grid::HistoryView;
use super::layout::{MODULES_HISTORY_MINIMUM_SIZE, MODULES_HISTORY_SIZE};
use crate::render::LogicalSize;

/// The history window's session memory.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct HistoryMemory {
    /// The window's client size, in whole DIPs, as it was left.
    size: Option<LogicalSize>,
    /// The device name of the screen it was on.
    screen: Option<String>,
    /// The view the pictures were last shown in.
    view: HistoryView,
}

impl HistoryMemory {
    /// The size the window opens at: the one it was left at, else its
    /// default, never under the minimum.
    pub fn window_size(&self) -> LogicalSize {
        let size = self.size.unwrap_or(MODULES_HISTORY_SIZE);
        LogicalSize {
            width: size.width.max(MODULES_HISTORY_MINIMUM_SIZE.width),
            height: size.height.max(MODULES_HISTORY_MINIMUM_SIZE.height),
        }
    }

    /// A window closed at `left` that opened at `opened`: remember `left`
    /// when the person sized it, else keep the size asked for before. A
    /// short screen opens a window smaller than was asked; closing it
    /// unsized must not shrink what is remembered.
    pub fn keep_window_size(&mut self, opened: LogicalSize, left: LogicalSize) {
        let whole = |size: LogicalSize| LogicalSize { width: size.width.round(), height: size.height.round() };
        if whole(left) != whole(opened) {
            self.size = Some(whole(left));
        }
    }

    /// The screen the window was last on, by device name.
    pub fn screen(&self) -> Option<&str> {
        self.screen.as_deref()
    }

    /// Remember the screen the window closed on; a window with none keeps
    /// the one before.
    pub fn keep_screen(&mut self, device: Option<String>) {
        if device.is_some() {
            self.screen = device;
        }
    }

    /// The view the window opens in: a grid until the person chose a list.
    pub fn view(&self) -> HistoryView {
        self.view
    }

    /// Remember the view the window closed in.
    pub fn keep_view(&mut self, view: HistoryView) {
        self.view = view;
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{HistoryMemory, HistoryView};
    use crate::render::LogicalSize;

    fn size(width: f32, height: f32) -> LogicalSize {
        LogicalSize { width, height }
    }

    #[test]
    fn the_window_opens_at_880_by_600_then_where_it_was_left_never_under_640_by_440() {
        let mut memory = HistoryMemory::default();
        assert_eq!(memory.window_size(), size(880.0, 600.0));
        memory.keep_window_size(size(880.0, 600.0), size(999.6, 700.2));
        assert_eq!(memory.window_size(), size(1000.0, 700.0), "whole DIPs");
        memory.keep_window_size(size(1000.0, 700.0), size(400.0, 300.0));
        assert_eq!(memory.window_size(), size(640.0, 440.0), "the minimum is the floor");
    }

    #[test]
    fn a_window_a_short_screen_shrank_does_not_shrink_the_size_asked_for_and_the_screen_is_kept() {
        let mut memory = HistoryMemory::default();
        memory.keep_window_size(size(880.0, 600.0), size(1000.0, 700.0));
        memory.keep_window_size(size(800.0, 500.0), size(800.0, 500.0));
        assert_eq!(memory.window_size(), size(1000.0, 700.0), "still what was asked for");
        memory.keep_window_size(size(800.0, 500.0), size(760.0, 480.0));
        assert_eq!(memory.window_size(), size(760.0, 480.0), "sized there by the person");
        assert_eq!(memory.screen(), None);
        memory.keep_screen(Some(r"\\.\DISPLAY2".to_owned()));
        memory.keep_screen(None);
        assert_eq!(memory.screen(), Some(r"\\.\DISPLAY2"), "a window with no screen keeps the one before");
    }

    #[test]
    fn the_view_opens_as_a_grid_and_is_the_one_the_window_was_left_in() {
        let mut memory = HistoryMemory::default();
        assert_eq!(memory.view(), HistoryView::Grid);
        memory.keep_view(HistoryView::List);
        assert_eq!(memory.view(), HistoryView::List);
        memory.keep_screen(Some("D".to_owned()));
        assert_eq!(memory.view(), HistoryView::List, "the screen's memory leaves it alone");
    }
}
