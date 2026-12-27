//! Hexboard's panel, the clipboard history over a preview: a search field,
//! the filters, a list of the items with the pinned ones first, and beside it
//! the item chosen, larger, with what can be done with it. Before anything is
//! kept it shows what keeping means and asks. The panel holds the list as the
//! store shares it and works out what shows; opening, pasting, reading a
//! preview and every picture are the application's.

// Submodules.
#[cfg(test)]
pub(in crate::ui) mod act_states_harness;
mod acts;
#[cfg(test)]
mod acts_tests;
#[cfg(test)]
mod ask_tests;
#[cfg(test)]
pub(in crate::ui) mod board_harness;
mod confirms;
#[cfg(test)]
mod copy_budget_tests;
mod draw;
mod draw_over;
mod feed;
mod fitted;
mod head_lines;
#[cfg(test)]
mod hidden_tests;
mod item_menu;
mod keys;
mod layout;
mod lines;
#[cfg(test)]
mod panel_tests;
mod pane;
#[cfg(test)]
mod picture_tests;
mod pointer;
#[cfg(test)]
mod press_tests;
mod rows;
mod sheets;
mod toast;
#[cfg(test)]
mod welcome_win_v_tests;
mod win_v_line;
mod words;

pub use acts::{BoardAct, BoardPause};
pub use feed::{BoardClock, BoardFile, BoardPhase, BoardPreview, board_preview_key, board_thumb_key};
pub use head_lines::{BoardNotes, BoardPaused};
pub use layout::{BOARD_SIZE, PREVIEW_WELL, THUMB_SIDES};
pub use win_v_line::WinVOffer;

// -- Std Imports --
use std::cell::RefCell;
use std::collections::BTreeSet;
use std::sync::Arc;
use std::time::Instant;

// -- Crate Imports --
use crate::config::{BarStyle, PanelFilter};
use crate::hexboard::{Item, Listed};
use crate::locale::Catalog;
use crate::render::{LogicalPoint, LogicalSize};
use crate::ui::controls::{FieldLayout, TextEdit, TextPointer};
use crate::ui::status::PanelFrame;
use acts::Acts;
use fitted::Fitted;
use head_lines::HeadLine;
use layout::Layout;
use lines::{Line, lines_of};
use pointer::Target;

/// How many ticks of the clock, seconds, the list says something was not done.
const SAID_TICKS: u8 = 4;

/// An Enter that is down: whether the text alone is wanted, the item that was
/// chosen as it went down, and when it did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Armed {
    plain: bool,
    item: Option<u64>,
    at: Instant,
}

/// The panel's state.
pub struct BoardPanel {
    phase: BoardPhase,
    listed: Arc<Listed>,
    query: TextEdit,
    filter: PanelFilter,
    lines: Vec<Line>,
    selected: Option<u64>,
    /// The person moved the selection since the list was last made from a
    /// query or a filter.
    moved: bool,
    scroll: f32,
    hidden: bool,
    presenting: bool,
    /// Something shown is hidden now, and its pictures are still kept.
    covered: bool,
    /// How many ticks the list has been on its way.
    waited: u8,
    /// The one item shown while the others are hidden.
    revealed: Option<u64>,
    /// The items whose files are all gone.
    missing: BTreeSet<u64>,
    preview: Option<(u64, BoardPreview)>,
    clock: BoardClock,
    armed: Option<Armed>,
    /// An Enter pressed and released before the list came: whether the text
    /// alone was wanted.
    waiting: Option<bool>,
    /// Ctrl+Space was pressed: the space it also types is not text.
    space_spent: bool,
    hovered: Option<Target>,
    pressed: Option<Target>,
    pointer_at: Option<LogicalPoint>,
    field: TextPointer,
    /// Where the field's text fell at the last frame.
    field_drawn: RefCell<Option<FieldLayout>>,
    /// What the list says at its foot, and the ticks it has left.
    said: Option<(String, u8)>,
    notes: BoardNotes,
    acts: Acts,
    fitted: Fitted,
    size: LogicalSize,
    catalog: &'static Catalog,
    style: BarStyle,
    frame: PanelFrame,
}

impl BoardPanel {
    /// A panel in `phase`, listing what `filter` lets through.
    pub fn new(phase: BoardPhase, filter: PanelFilter, clock: BoardClock, catalog: &'static Catalog, style: BarStyle) -> BoardPanel {
        BoardPanel {
            phase,
            listed: Arc::default(),
            query: TextEdit::default(),
            filter,
            lines: Vec::new(),
            selected: None,
            moved: false,
            scroll: 0.0,
            hidden: false,
            presenting: false,
            covered: false,
            waited: 0,
            revealed: None,
            missing: BTreeSet::new(),
            preview: None,
            clock,
            armed: None,
            waiting: None,
            space_spent: false,
            hovered: None,
            pressed: None,
            pointer_at: None,
            field: TextPointer::default(),
            field_drawn: RefCell::new(None),
            said: None,
            notes: BoardNotes::default(),
            acts: Acts::default(),
            fitted: Fitted::default(),
            size: BOARD_SIZE,
            catalog,
            style,
            frame: PanelFrame::default(),
        }
    }

    pub fn frame(&self) -> PanelFrame {
        self.frame.clone()
    }

    pub fn set_frame(&mut self, frame: PanelFrame) {
        self.frame = frame;
    }

    /// Whether its outline is one glass can be cut to.
    pub fn takes_glass(&self) -> bool {
        self.style == BarStyle::Premium
    }

    /// No larger than `most`, the shadow's room included.
    pub fn fit_within(&mut self, most: LogicalSize) {
        let margins = self.frame.window_size(LogicalSize { width: 0.0, height: 0.0 });
        self.size = LogicalSize {
            width: BOARD_SIZE.width.min(most.width - margins.width),
            height: BOARD_SIZE.height.min(most.height - margins.height),
        };
        self.fitted.preview = None;
        self.keep_scroll_in_bounds();
    }

    pub fn fit_height(&mut self, most: f32) {
        self.fit_within(LogicalSize { width: f32::MAX, height: most });
    }

    /// The window's size.
    pub fn size(&self) -> LogicalSize {
        self.frame.window_size(self.size)
    }

    /// Follow Windows' double-click time in the search field.
    pub fn set_double_click(&mut self, double_click: std::time::Duration) {
        self.field.set_double_click(double_click);
        self.acts.double_click = double_click;
    }

    /// The filter the person chose, for the next opening.
    pub fn filter(&self) -> PanelFilter {
        self.filter
    }

    fn layout(&self) -> Layout {
        Layout { size: self.size, notice: self.head_lines().into_iter().map(HeadLine::height).sum() }
    }

    /// Where the panel starts in its window.
    fn origin(&self) -> LogicalPoint {
        let panel = self.frame.panel_rect(self.size);
        LogicalPoint { x: panel.left, y: panel.top }
    }

    /// Whether a presentation is why the previews are hidden.
    pub fn is_presenting(&self) -> bool {
        self.presenting
    }

    /// The item chosen, while it is listed.
    fn chosen(&self) -> Option<&Item> {
        self.selected.and_then(|id| self.listed.get(id))
    }

    /// Whether `item` was deleted here, and not copied again since.
    fn is_out(&self, item: &Item) -> bool {
        self.acts.out.get(&item.id) == Some(&item.copies)
    }

    /// Whether `id` shows what it is in place of what it holds.
    fn is_blind(&self, id: u64) -> bool {
        self.hidden && self.revealed != Some(id)
    }

    /// Make the list again after its query, its filter or its items changed.
    /// The selection stays on its item, or starts over with `afresh` or once
    /// that item is gone.
    fn relist(&mut self, afresh: bool) {
        self.lines = lines_of(&self.listed, self.query.text(), self.filter, self.catalog, |item| self.is_out(item));
        self.moved &= !afresh;
        let still_there = self.selected.is_some_and(|id| self.lines.contains(&Line::Item(id)));
        if !self.moved || !still_there {
            self.moved = false;
            self.select(lines::first_choice(&self.lines, self.query.text().trim().is_empty()));
            self.scroll = 0.0;
        }
        self.keep_scroll_in_bounds();
    }

    fn select(&mut self, item: Option<u64>) -> bool {
        let changed = self.selected != item;
        if changed {
            self.selected = item;
            self.fitted.preview = None;
            if self.revealed.is_some_and(|shown| Some(shown) != item) {
                self.cover();
            }
        }
        changed
    }

    /// Choose the item of `line` and bring it into view.
    fn select_line(&mut self, line: usize) -> bool {
        let Some(Line::Item(id)) = self.lines.get(line).copied() else {
            return false;
        };
        self.moved = true;
        let changed = self.select(Some(id));
        let shown = self.layout().scroll_to(&self.lines, line, self.scroll);
        let scrolled = shown != self.scroll;
        self.scroll = shown;
        changed || scrolled
    }

    fn keep_scroll_in_bounds(&mut self) {
        self.scroll = self.scroll.clamp(0.0, self.layout().most_scroll(&self.lines));
    }
}
