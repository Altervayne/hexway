//! The modules history window as data and as drawn: what the list holds and
//! how it filters, searches, sorts and groups (`model`), what the window
//! keeps between frames (`state`, with `state_rows` for the rows in view,
//! `state_grid` for the cursor in a grid and `state_picks` for the
//! selection, the sheet and the menu), what it remembers past its close
//! (`memory`), where its parts sit (`layout`, and `grid`, `sheet` and `menu`
//! for the cells, the detail sheet and the context menu) and its drawing:
//! the rail of filters (`draw_rail`), the strip with the search, the sort and
//! the view toggle (`draw_strip`, or `draw_selection_strip` over a selection),
//! the list of day groups and rows (`draw`) or cells (`draw_grid`), the words
//! of an empty one (`draw_empty`), the detail sheet (`draw_sheet`) and the
//! context menu (`draw_menu`). A row is the bar panel's row, drawn by the
//! same code. The window's frame, input and title bar are the settings
//! view's (`ui/settings/module_history_mode`).

// Submodules.
#[cfg(test)]
mod copy_budget_tests;
mod draw;
mod draw_empty;
mod draw_grid;
mod draw_menu;
mod draw_rail;
mod draw_selection_strip;
mod draw_sheet;
mod draw_strip;
mod grid;
mod layout;
mod memory;
mod menu;
mod model;
#[cfg(test)]
mod model_tests;
mod selection;
mod sheet;
mod state;
mod state_grid;
mod state_menu;
mod state_picks;
mod state_rows;
#[cfg(test)]
pub(in crate::ui) mod sample_tests;

// -- Crate Imports --
use crate::ui::status::RowAct;

pub use grid::{HistoryView, ThumbBox, thumb_pixels};
pub use layout::{MODULES_HISTORY_MINIMUM_SIZE, MODULES_HISTORY_SIZE};
pub use memory::HistoryMemory;
pub use model::{Fact, FactLabel, HistoryFilter, HistoryKind, Strip, WindowItem};
#[cfg(test)]
pub(in crate::ui) use model::HistorySort;
pub use state::HistoryWindowFeed;
pub(in crate::ui) use draw::{Drawn, Scene, draw_history_body};
pub(in crate::ui) use layout::Frame;
pub(in crate::ui) use state::{Empty, HistoryWindowState};

/// What the history window asks of the application, by the row's key.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HistoryAction {
    Open(u64),
    ShowInFolder(u64),
    /// Copy a colour's code, a measure's text, or a still as an image.
    Copy(u64),
    CopyFile(u64),
    Star(u64),
}

/// A control of the history window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::ui) enum WindowTarget {
    /// A filter's row in the rail.
    Filter(HistoryFilter),
    /// The rail as one stop of the keyboard, on the filter shown.
    Rail,
    Search,
    /// The button that empties the search.
    SearchClear,
    Sort,
    /// The scroll thumb, and the track it runs in.
    Thumb,
    Track,
    /// The list as one stop of the keyboard, on the row the cursor is on.
    List,
    /// A row or a cell, by its key, and one of a row's hover actions.
    Row(u64),
    Action(u64, RowAct),
    /// An action that cannot be done now: it hovers its row and does nothing.
    Dead(u64),
    /// The buttons of an empty list.
    ClearSearch,
    ShowAll,
    /// The view toggle as one stop of the keyboard, and one of its segments.
    Toggle,
    ViewChoice(HistoryView),
    /// The link that ends a selection of two or more.
    SelectNone,
    /// The detail sheet's plate, which answers nothing but keeps what lies
    /// under it from answering; and one of its buttons, which acts on the
    /// entry the sheet is on.
    Sheet,
    SheetAct(RowAct),
    /// What a narrow window dims under the sheet: a click puts it away.
    Scrim,
    /// The context menu's plate, its items by place, and the rest of the
    /// window while it is open, a click on which closes it.
    Menu,
    MenuItem(usize),
    MenuAway,
}
