//! The modules history window as data and as drawn: what the list holds and
//! how it filters, searches, sorts and groups (`model`), what the window
//! keeps between frames (`state`, with `state_rows` for the rows in view,
//! `state_grid` for the cursor in a grid, `state_picks` for the selection,
//! the sheet and the menu and `state_dock` for the frame, with the sheet
//! docked from 838), what it remembers past its close
//! (`memory`), where its parts sit (`layout`, and `grid`, `sheet` and `menu`
//! for the cells, the detail sheet and the context menu) and its drawing:
//! the rail of filters (`draw_rail`), the strip with the search, the sort and
//! the view toggle (`draw_strip`, or `draw_selection_strip` over a selection),
//! the list of day groups and rows (`draw`) or cells (`draw_grid`), the words
//! of an empty one (`draw_empty`), the detail sheet (`draw_sheet`, its buttons
//! in `draw_sheet_act`, its column for several entries in `draw_sheet_many`) and the
//! context menu (`draw_menu`). The Colours filter swaps the day groups for
//! the favourites and the colours picked, rows of 32 (`colours`,
//! `state_colours`, `draw_colours`), with the column docked at the main
//! area's right (`dock`, `draw_dock`) and the copy format in the strip
//! (`draw_format`). What removes and deletes asks first through an
//! inline confirm (`confirm`), and the window's foot says what was removed,
//! with its Undo, and what was kept (`toast`, `draw_toast`). A row is the bar
//! panel's row, drawn by the same code. The window's frame, input and title
//! bar are the settings view's (`ui/settings/module_history_mode`).

// Submodules.
mod colours;
mod confirm;
#[cfg(test)]
mod copy_budget_tests;
mod dock;
mod draw;
mod draw_colours;
mod draw_confirm;
mod draw_dock;
mod draw_empty;
mod draw_format;
mod draw_grid;
mod draw_menu;
mod draw_rail;
mod draw_selection_strip;
mod draw_sheet;
mod draw_sheet_act;
mod draw_sheet_many;
mod draw_strip;
mod draw_toast;
mod grid;
mod kind;
mod layout;
mod memory;
mod menu;
mod model;
#[cfg(test)]
mod model_tests;
pub(in crate::ui) mod rail;
mod selection;
mod sheet;
mod state;
mod state_colours;
mod state_dock;
mod state_grid;
mod state_menu;
mod state_picks;
mod state_rows;
#[cfg(test)]
pub(in crate::ui) mod sample_tests;
mod toast;

// -- Crate Imports --
use crate::ui::status::RowAct;

pub use grid::{HistoryView, ThumbBox, thumb_pixels};
pub(in crate::ui) use draw_dock::{format_at, format_key};
pub use layout::{MODULES_HISTORY_MINIMUM_SIZE, MODULES_HISTORY_SIZE};
pub use memory::HistoryMemory;
pub use model::{Fact, FactLabel, HistoryFilter, HistoryKind, Strip, WindowItem};
#[cfg(test)]
pub(in crate::ui) use model::HistorySort;
pub use state::HistoryWindowFeed;
pub use toast::{HistoryNotice, HistoryToast};
pub(in crate::ui) use confirm::Asked;
pub(in crate::ui) use draw::{Drawn, Scene, draw_history_body};
pub(in crate::ui) use draw_selection_strip::BARE_REMOVE_WIDTH;
pub(in crate::ui) use menu::MenuEntry;
pub(in crate::ui) use state::{Empty, HistoryWindowState};

/// What the history window asks of the application, by the rows' keys.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HistoryAction {
    /// Open a still in the Hexsnap editor.
    Edit(u64),
    Open(u64),
    ShowInFolder(u64),
    /// Copy a colour's code, a measure's text, or a still as an image.
    Copy(u64),
    CopyFile(u64),
    Star(u64),
    /// Take these entries out of the history, held for Undo.
    Remove(Vec<u64>),
    /// The same for the entries whose file is missing; one found again by
    /// the time it is written stays.
    RemoveMissing(Vec<u64>),
    /// Take these entries, every one a filter lists, out of the history,
    /// held for Undo.
    Clear(Vec<u64>),
    /// Send the files of these entries to the Recycle Bin, then take the
    /// entries whose file went out of the history at once.
    Delete(Vec<u64>),
    /// Put back what the last removal took.
    Undo,
    /// Copy `text`, a colour in one of its formats; the control under `key`
    /// says how it went.
    CopyAs { key: u64, text: String },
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
    /// The chevron half of a still's split Edit button, which opens the
    /// menu holding Open.
    SheetMore,
    /// What a narrow window dims under the sheet: a click puts it away.
    Scrim,
    /// The sheet's Close cell.
    SheetClose,
    /// The context menu's plate, its items by place, and the rest of the
    /// window while it is open, a click on which closes it.
    Menu,
    MenuItem(usize),
    MenuAway,
    /// The sheet's Remove from history, and its Delete file link.
    SheetRemove,
    SheetDelete,
    /// The selection strip's Remove, and its Delete files.
    StripRemove,
    StripDelete,
    /// The same two in the docked column of a selection of several, which
    /// act as the strip's do.
    ColumnRemove,
    ColumnDelete,
    /// The rail's links under the filters.
    RemoveMissing,
    ClearHistory,
    /// The open confirm's button that acts, and the one that backs out.
    ConfirmGo,
    ConfirmCancel,
    /// The toast at the window's foot, and its Undo.
    Toast,
    Undo,
    /// The strip's copy formats: the control as one stop of the keyboard,
    /// and one of its segments.
    FormatSeg,
    FormatChoice(usize),
    /// The Colours view's column: Pick, a format's row (a click copies it),
    /// and Swap.
    ColourPick,
    ColourFormat(usize),
    ColourSwap,
}
