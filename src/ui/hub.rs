//! The command hub: a search box over a scrollable list of hub items — the
//! configured launchers plus the built-in quick actions — filtered as the user
//! types and activated by keyboard or click. It owns its own small vertical-list
//! layout (a search row above a scrolling viewport of uniform rows), NOT the
//! bar's three-zone algorithm, which is the wrong shape for a list.
//!
//! `ui` stays windows-rs-free, so the hub consumes ui-level input the application
//! translates the platform events into — a `HubKeyEvent` mirroring the keyboard
//! and a `HubPointerEvent` mirroring the pointer — and draws only through the safe
//! `RenderContext`.

// -- Crate Imports --
use crate::render::{
    Color, Error as RenderError, LogicalPoint, LogicalRect, RenderContext, TextAlignment, TextStyle,
};
use crate::ui::widget::WidgetAction;

// ===================
//  Panel surface — a warm dark a shade above the bar's charcoal, so the popup
//  reads as a raised surface rather than a hole in the desktop.
// ===================
const PANEL_BACKGROUND_COLOR: Color = Color {
    red: 0.105_882_35,
    green: 0.090_196_08,
    blue: 0.070_588_24,
    alpha: 1.0,
};

// ===================
//  Search-row surface — a further shade up, marking the query field apart from
//  the list below it.
// ===================
const SEARCH_ROW_BACKGROUND_COLOR: Color = Color {
    red: 0.149_019_6,
    green: 0.125_490_2,
    blue: 0.098_039_22,
    alpha: 1.0,
};

// ===================
//  Selection wash — the Corridor brand orange (#F28C28) at low alpha, laid behind
//  the selected row's text so the accent reads as a highlight rather than a slab.
// ===================
const SELECTION_WASH_COLOR: Color = Color {
    red: 0.949_019_6,
    green: 0.549_019_6,
    blue: 0.156_862_75,
    alpha: 0.25,
};

// ===================
//  Row and query text — the warm off-white the bar labels use, so hub and bar
//  read as one family.
// ===================
const TEXT_COLOR: Color = Color {
    red: 0.909_803_9,
    green: 0.901_960_8,
    blue: 0.886_274_5,
    alpha: 1.0,
};

// ===================
//  Dim text — the placeholder prompt shown while the query is empty, muted so it
//  reads as a hint rather than typed input.
// ===================
const DIM_TEXT_COLOR: Color = Color {
    red: 0.545_098,
    green: 0.537_254_9,
    blue: 0.521_568_6,
    alpha: 1.0,
};

// ===================
//  Layout metrics, in DIPs: the fixed search row, each uniform list row, the
//  horizontal text inset, and how many rows one wheel notch scrolls.
// ===================
const SEARCH_ROW_HEIGHT: f32 = 40.0;
const ROW_HEIGHT: f32 = 32.0;
const TEXT_HORIZONTAL_PADDING: f32 = 10.0;
const WHEEL_ROWS_PER_NOTCH: f32 = 3.0;

/// The prompt shown in the search row while the query is empty.
const SEARCH_PLACEHOLDER: &str = "Search";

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
    Moved { position: LogicalPoint },
    Exited,
    Pressed { position: LogicalPoint },
    Released { position: LogicalPoint },
    /// A wheel notch. `delta` is the raw signed wheel movement (a multiple of
    /// `120`, positive away from the user); the hub scales it into a scroll step.
    Wheel { delta: i32 },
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
/// completed click produced. Dismissal is not a pointer outcome — a click outside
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
    /// The full item list in display order — launchers then quick actions.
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
    /// Where each drawn row landed last frame — its `filtered` index and bar-local
    /// rectangle — so a pointer event hit-tests against exactly what is on screen.
    /// Empty before the first draw, where hit-tests simply miss.
    row_placement: Vec<(usize, LogicalRect)>,
    /// The row a left-press went down on (a `filtered` index), held until its
    /// release so a click is only a press and release landing on the same row.
    pressed_row: Option<usize>,
    /// The list viewport's height from the last draw, cached so a keyboard move or
    /// a wheel notch can keep the selection visible and clamp the scroll without
    /// waiting for the next frame. Zero before the first draw.
    viewport_height: f32,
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

    /// Fold one key event into the hub, reporting whether it changed anything and
    /// any action or dismissal it produced.
    pub fn on_key(&mut self, event: HubKeyEvent) -> HubKeyOutcome {
        match event {
            HubKeyEvent::Character(character) => {
                self.query.push(character);
                self.refilter_after_query_change();
                HubKeyOutcome {
                    needs_redraw: true,
                    action: WidgetAction::None,
                    dismiss: false,
                }
            }
            HubKeyEvent::Pressed(HubKey::Backspace) => {
                // A backspace on an already-empty query changes nothing, so it must
                // not repaint — the same diff-against-previous discipline the bar
                // keeps for idle pointer moves.
                if self.query.pop().is_none() {
                    return Self::unchanged();
                }
                self.refilter_after_query_change();
                HubKeyOutcome {
                    needs_redraw: true,
                    action: WidgetAction::None,
                    dismiss: false,
                }
            }
            HubKeyEvent::Pressed(HubKey::ArrowDown) => self.move_selection(1),
            HubKeyEvent::Pressed(HubKey::ArrowUp) => self.move_selection(-1),
            HubKeyEvent::Pressed(HubKey::Enter) => HubKeyOutcome {
                needs_redraw: false,
                action: self.selected_activation(),
                dismiss: false,
            },
            HubKeyEvent::Pressed(HubKey::Escape) => HubKeyOutcome {
                needs_redraw: false,
                action: WidgetAction::None,
                dismiss: true,
            },
        }
    }

    /// Fold one pointer event into the hub, reporting whether it changed anything
    /// and any action a completed click produced.
    pub fn on_pointer(&mut self, event: HubPointerEvent) -> HubPointerOutcome {
        let previous_selected = self.selected;
        let previous_scroll = self.scroll_offset;
        let mut action = WidgetAction::None;

        match event {
            HubPointerEvent::Moved { position } => {
                // Hovering a row selects it, so the pointer and keyboard share one
                // selection. A move off every row leaves the selection where it is.
                if let Some(filtered_index) = self.row_at(position) {
                    self.selected = filtered_index;
                }
            }
            HubPointerEvent::Exited => {
                // The pointer left the list; keep the selection so a returning
                // pointer or a key press resumes from the same row.
            }
            HubPointerEvent::Pressed { position } => {
                let hit = self.row_at(position);
                self.pressed_row = hit;
                if let Some(filtered_index) = hit {
                    self.selected = filtered_index;
                }
            }
            HubPointerEvent::Released { position } => {
                // A click is a press and a release on the same row.
                if let Some(filtered_index) = self.row_at(position) {
                    if self.pressed_row == Some(filtered_index) {
                        action = self.activation_at(filtered_index);
                    }
                }
                self.pressed_row = None;
            }
            HubPointerEvent::Wheel { delta } => {
                self.apply_wheel(delta);
            }
        }

        let needs_redraw =
            self.selected != previous_selected || self.scroll_offset != previous_scroll;
        HubPointerOutcome {
            needs_redraw,
            action,
        }
    }

    /// Draw the hub: the panel and search-row backgrounds and the query, then the
    /// filtered rows in a scrolling viewport, each with its selection wash and
    /// label. The row layout is packed top-down and clipped to the viewport;
    /// rows fully outside it are culled.
    pub fn draw(&mut self, context: &mut RenderContext<'_>) -> Result<(), RenderError> {
        let size = context.bar_size();

        // The panel fills the whole popup; the search row caps it.
        let panel = LogicalRect {
            left: 0.0,
            top: 0.0,
            right: size.width,
            bottom: size.height,
        };
        context.fill_rect(panel, PANEL_BACKGROUND_COLOR)?;

        let search_row = LogicalRect {
            left: 0.0,
            top: 0.0,
            right: size.width,
            bottom: SEARCH_ROW_HEIGHT,
        };
        context.fill_rect(search_row, SEARCH_ROW_BACKGROUND_COLOR)?;
        let (query_text, query_color) = if self.query.is_empty() {
            (SEARCH_PLACEHOLDER, DIM_TEXT_COLOR)
        } else {
            (self.query.as_str(), TEXT_COLOR)
        };
        context.draw_text(
            query_text,
            TextStyle::BarPrimary,
            inset_horizontally(search_row),
            query_color,
            TextAlignment::Leading,
        )?;

        // The list viewport sits below the search row and runs to the panel foot.
        let viewport = LogicalRect {
            left: 0.0,
            top: SEARCH_ROW_HEIGHT,
            right: size.width,
            bottom: size.height,
        };
        let viewport_height = (viewport.bottom - viewport.top).max(0.0);
        self.viewport_height = viewport_height;
        // Clamp the scroll against the live viewport, so a resize or a shortened
        // list can never leave the view scrolled past the end.
        let maximum_scroll = self.maximum_scroll(viewport_height);
        self.scroll_offset = self.scroll_offset.clamp(0.0, maximum_scroll);

        // Copy the scalars the row loop reads, so the closure borrows only the item
        // and filter lists (immutably) alongside the row-placement it fills.
        let scroll_offset = self.scroll_offset;
        let selected = self.selected;
        let items = &self.items;
        let filtered = &self.filtered;
        let viewport_width = size.width;
        let mut row_placement: Vec<(usize, LogicalRect)> = Vec::new();

        context.with_clip(viewport, |context| {
            for (filtered_index, &item_index) in filtered.iter().enumerate() {
                let row_top =
                    viewport.top - scroll_offset + filtered_index as f32 * ROW_HEIGHT;
                let row_bottom = row_top + ROW_HEIGHT;
                // Cull a row entirely above or below the viewport — the clip would
                // hide it anyway, so drawing it is wasted work.
                if row_bottom <= viewport.top || row_top >= viewport.bottom {
                    continue;
                }
                let row_rect = LogicalRect {
                    left: 0.0,
                    top: row_top,
                    right: viewport_width,
                    bottom: row_bottom,
                };
                row_placement.push((filtered_index, row_rect));

                if filtered_index == selected {
                    context.fill_rect(row_rect, SELECTION_WASH_COLOR)?;
                }
                context.draw_text(
                    &items[item_index].label,
                    TextStyle::BarPrimary,
                    inset_horizontally(row_rect),
                    TEXT_COLOR,
                    TextAlignment::Leading,
                )?;
            }
            Ok(())
        })?;

        self.row_placement = row_placement;
        Ok(())
    }

    // ===================
    //  Internal helpers.
    // ===================

    /// A no-op key outcome: nothing changed, so nothing repaints.
    fn unchanged() -> HubKeyOutcome {
        HubKeyOutcome {
            needs_redraw: false,
            action: WidgetAction::None,
            dismiss: false,
        }
    }

    /// Recompute the filtered indices after the query changed, then reset the
    /// selection to the top of the new results and scroll back to it. A query edit
    /// is a fresh search, so starting from the first match is the natural place.
    fn refilter_after_query_change(&mut self) {
        let needle = self.query.to_lowercase();
        self.filtered = self
            .items
            .iter()
            .enumerate()
            .filter(|(_, item)| needle.is_empty() || item.label.to_lowercase().contains(&needle))
            .map(|(index, _)| index)
            .collect();
        self.selected = 0;
        self.scroll_offset = 0.0;
    }

    /// Move the selection by `step` rows within the filtered list, clamped to its
    /// ends, and scroll to keep the new selection visible. Reports a redraw only
    /// when the selection actually moved — a move at an end is a no-op.
    fn move_selection(&mut self, step: isize) -> HubKeyOutcome {
        if self.filtered.is_empty() {
            return Self::unchanged();
        }
        let last_index = self.filtered.len() - 1;
        let target = (self.selected as isize + step).clamp(0, last_index as isize) as usize;
        if target == self.selected {
            return Self::unchanged();
        }
        self.selected = target;
        self.scroll_selection_into_view();
        HubKeyOutcome {
            needs_redraw: true,
            action: WidgetAction::None,
            dismiss: false,
        }
    }

    /// Adjust `scroll_offset` so the selected row is fully within the viewport,
    /// using the height cached from the last draw. Scrolls up when the selection is
    /// above the view and down when it is below, then clamps to the scroll range.
    fn scroll_selection_into_view(&mut self) {
        let selection_top = self.selected as f32 * ROW_HEIGHT;
        let selection_bottom = selection_top + ROW_HEIGHT;
        if selection_top < self.scroll_offset {
            self.scroll_offset = selection_top;
        } else if selection_bottom > self.scroll_offset + self.viewport_height {
            self.scroll_offset = selection_bottom - self.viewport_height;
        }
        self.scroll_offset = self
            .scroll_offset
            .clamp(0.0, self.maximum_scroll(self.viewport_height));
    }

    /// Scroll the list by a wheel notch, clamped to the scroll range. A positive
    /// delta is away from the user, which scrolls the list up (toward the top).
    fn apply_wheel(&mut self, delta: i32) {
        let notches = delta as f32 / 120.0;
        self.scroll_offset -= notches * WHEEL_ROWS_PER_NOTCH * ROW_HEIGHT;
        self.scroll_offset = self
            .scroll_offset
            .clamp(0.0, self.maximum_scroll(self.viewport_height));
    }

    /// The furthest the list can scroll: the total row height beyond the viewport,
    /// or zero when every row already fits.
    fn maximum_scroll(&self, viewport_height: f32) -> f32 {
        (self.filtered.len() as f32 * ROW_HEIGHT - viewport_height).max(0.0)
    }

    /// The filtered-row index under `position`, resolved against the last drawn
    /// placement. The half-open `contains` keeps a point on a shared edge from
    /// matching two rows.
    fn row_at(&self, position: LogicalPoint) -> Option<usize> {
        self.row_placement
            .iter()
            .find(|(_, bounds)| bounds.contains(position))
            .map(|(filtered_index, _)| *filtered_index)
    }

    /// The activation of the currently selected filtered row, or `None` when the
    /// filtered list is empty (an empty search matches nothing to activate).
    fn selected_activation(&self) -> WidgetAction {
        self.activation_at(self.selected)
    }

    /// The activation of the filtered row at `filtered_index`, cloned so it outlives
    /// the borrow, or `None` when the index is out of range.
    fn activation_at(&self, filtered_index: usize) -> WidgetAction {
        self.filtered
            .get(filtered_index)
            .map(|&item_index| self.items[item_index].activation.clone())
            .unwrap_or(WidgetAction::None)
    }
}

/// Inset a rectangle horizontally by the standard text padding, so a label or the
/// query does not sit flush against the panel edge.
fn inset_horizontally(rectangle: LogicalRect) -> LogicalRect {
    LogicalRect {
        left: rectangle.left + TEXT_HORIZONTAL_PADDING,
        top: rectangle.top,
        right: rectangle.right - TEXT_HORIZONTAL_PADDING,
        bottom: rectangle.bottom,
    }
}
