//! The command hub: a search box over a scrollable list of hub items (the
//! configured launchers plus the built-in quick actions), filtered as the user
//! types and activated by keyboard or click. It owns its own small vertical-list
//! layout (a search row above a scrolling viewport of uniform rows), NOT the
//! bar's layout, which is the wrong shape for a list. Input folding lives in
//! `state`, drawing in `draw`.
//!
//! `ui` stays windows-rs-free, so the hub consumes ui-level input the application
//! translates the platform events into (a `HubKeyEvent` mirroring the keyboard
//! and a `HubPointerEvent` mirroring the pointer), and draws only through the safe
//! `RenderContext`.

// Submodules.
mod draw;
mod state;

// -- Crate Imports --
use crate::config::DockEdge;
use crate::render::{LogicalPoint, LogicalRect};
use crate::ui::widget::WidgetAction;

// ===================
//  Layout metrics, in DIPs: the fixed search row and each uniform list row.
// ===================
const SEARCH_ROW_HEIGHT: f32 = 56.0;
const ROW_HEIGHT: f32 = 40.0;

// ############
// # Hub item #
// ############

/// One entry in the hub's list: the label it shows and the action activating it
/// runs. The application builds these from the configured launchers (each a
/// `LaunchApplication`) followed by the quick actions (each a `RunQuickAction`),
/// so filtering and activation stay uniform over one flat list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HubItem {
    pub label: String,
    pub activation: WidgetAction,
}

// #############
// # Hub input #
// #############

/// A non-text key the hub acts on, mirroring the platform's command keys but
/// named in `ui`'s own vocabulary so `ui` never imports `platform`. The
/// application translates the platform key into this before calling `on_key`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HubKey {
    Escape,
    Enter,
    ArrowUp,
    ArrowDown,
    Backspace,
}

/// A keyboard interaction delivered to `on_key`: a resolved character that edits
/// the query, or a command key that moves the selection, activates, or dismisses.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HubKeyEvent {
    Character(char),
    Pressed(HubKey),
}

/// A pointer interaction delivered to `on_pointer`, in hub-local logical pixels.
/// Mirrors the bar's `PointerEvent` and adds the wheel notch the list scrolls by;
/// the application converts the physical platform event to DIPs before building
/// it, so the hub reasons purely in the logical space it draws in.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum HubPointerEvent {
    Moved {
        position: LogicalPoint,
    },
    Exited,
    Pressed {
        position: LogicalPoint,
    },
    Released {
        position: LogicalPoint,
    },
    /// A wheel notch. `delta` is the raw signed wheel movement (a multiple of
    /// `120`, positive away from the user); the hub scales it into a scroll step.
    Wheel {
        delta: i32,
    },
}

// ############
// # Hub seam #
// ############

/// The short accent line on the hub's edge that meets a docked bar, under the
/// mark: `edge` is the bar's edge (the hub side facing it) and `center` the
/// line's centre along that side, in hub-local DIPs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HubSeam {
    pub edge: DockEdge,
    pub center: f32,
}

// ###############
// # Key outcome #
// ###############

/// What one key event asks of the application. `needs_redraw` is set only on an
/// actual change, so an arrow at a list end or a backspace on an empty query
/// repaints nothing. `action` is `None` unless Enter activated an item, and
/// `dismiss` is set only by Escape.
pub struct HubKeyOutcome {
    pub needs_redraw: bool,
    pub action: WidgetAction,
    pub dismiss: bool,
}

// ###################
// # Pointer outcome #
// ###################

/// What one pointer event asks of the application: whether the hub's appearance
/// changed (a hover, a click's press feedback, or a scroll) and any action a
/// completed click produced. Dismissal is not a pointer outcome: a click outside
/// the popup arrives as an activation loss, handled by the application.
pub struct HubPointerOutcome {
    pub needs_redraw: bool,
    pub action: WidgetAction,
}

// #######
// # Hub #
// #######

/// The command hub's state: the full item list, the current query and the
/// filtered indices into the list, the selected row, and the scroll position.
/// One UI-thread-confined value; the application owns it and drives it through the
/// input handlers, then draws it.
pub struct Hub {
    /// The full item list in display order: launchers then quick actions.
    items: Vec<HubItem>,
    /// The search query. Only printable characters and backspace reach it.
    query: String,
    /// Indices into `items` whose label matches the query, in list order. An
    /// empty query matches everything; this is recomputed on every query edit.
    filtered: Vec<usize>,
    /// The selected row as an index into `filtered` (not `items`), so it always
    /// names a currently visible row.
    selected: usize,
    /// How far the list is scrolled down, in DIPs. Clamped to the scrollable range
    /// at draw time against the live viewport height.
    scroll_offset: f32,
    /// Where each drawn row landed last frame (its `filtered` index and bar-local
    /// rectangle), so a pointer event hit-tests against exactly what is on screen.
    /// Empty before the first draw, where hit-tests simply miss.
    row_placement: Vec<(usize, LogicalRect)>,
    /// The row a left-press went down on (a `filtered` index), held until its
    /// release so a click is only a press and release landing on the same row.
    pressed_row: Option<usize>,
    /// The list viewport's height from the last draw, cached so a keyboard move or
    /// a wheel notch can keep the selection visible and clamp the scroll without
    /// waiting for the next frame. Zero before the first draw.
    viewport_height: f32,
    /// The accent seam on the edge facing a docked bar, while open from one.
    seam: Option<HubSeam>,
}

impl Hub {
    /// Build a hub over `items`, with an empty query (so every item shows), the
    /// first row selected, and the list scrolled to the top.
    pub fn new(items: Vec<HubItem>) -> Hub {
        let filtered = (0..items.len()).collect();
        Hub {
            items,
            query: String::new(),
            filtered,
            selected: 0,
            scroll_offset: 0.0,
            row_placement: Vec::new(),
            pressed_row: None,
            viewport_height: 0.0,
            seam: None,
        }
    }

    /// Replace the item list (the application refills it from config on each open),
    /// resetting the query, selection, and scroll to a fresh state.
    pub fn set_items(&mut self, items: Vec<HubItem>) {
        self.items = items;
        self.query.clear();
        self.filtered = (0..self.items.len()).collect();
        self.selected = 0;
        self.scroll_offset = 0.0;
        self.pressed_row = None;
    }

    /// Set the seam for the next open: where the hub meets a docked bar, or
    /// `None` when it opens from an island.
    pub fn set_seam(&mut self, seam: Option<HubSeam>) {
        self.seam = seam;
    }
}
