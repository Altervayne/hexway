//! A window list surface's state: its rows, shown as a list or, for a few
//! windows, as cards with live previews; the one mark that the pointer and
//! the keys share, the press in flight, the scroll, and the inline confirm a
//! "Close all" row opens in place; a preview is the same surface, not yet
//! held (`preview_mode`). Input folds into it and comes back as what the
//! application should do: switch to a window, close one, launch again, run a
//! menu action, or close the surface. Esc closes; a confirm arms only after
//! 300 ms and after the Enter that opened it is up.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::card_toolbar::ToolbarPointer;
use super::cards::{CardLayout, CardRows, PreviewSource, cards_panel, close_of};
use super::flyout_fit::FittedText;
use super::preview_mode::FlyoutMode;
use super::rows::{FlyoutRow, ROW, panel_height, row_boxes, scrolling_rows};
use crate::config::BarStyle;
use crate::locale::Catalog;
use crate::render::{DpiScale, LogicalPoint, LogicalRect, LogicalSize};
use crate::ui::start::Arming;

/// Room around the panel for its shadow.
pub(super) const MARGIN: f32 = 8.0;
/// The close button at a marked window row's end.
pub(super) const CLOSE_SIDE: f32 = 24.0;

/// Which surface this is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FlyoutKind {
    /// An app's windows.
    Picker,
    Menu,
    /// The slots that did not fit the bar.
    Overflow,
    /// A pinned app's name, for a button that does not draw it.
    Tip,
    /// The windows to make a hive of, and its name.
    Capture,
    /// A hive's name, colour and mode.
    Naming,
    /// A hive's members and what it does, from a hover.
    HiveCard,
    /// The bar's own menu, from a right-click away from its window buttons.
    BarMenu,
}

impl FlyoutKind {
    pub(super) fn width(self) -> f32 {
        match self {
            FlyoutKind::Menu | FlyoutKind::BarMenu => 240.0,
            FlyoutKind::Picker | FlyoutKind::Overflow => 280.0,
            FlyoutKind::Tip => super::preview_mode::TIP_WIDEST,
            FlyoutKind::Capture => 440.0,
            FlyoutKind::Naming => 280.0,
            FlyoutKind::HiveCard => 420.0,
        }
    }
}

/// An open confirm on a row.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct RowConfirm {
    pub(super) row: usize,
    pub(super) question: String,
    pub(super) arming: Arming,
}

/// A press in flight: its row, whether it went down on the close button, and
/// when.
pub(super) type Press = (usize, bool, Instant);

/// The row of a press that went down on an open confirm's buttons.
pub(super) const CONFIRM_PRESS: usize = usize::MAX;

/// The surface's state.
pub struct WindowFlyout {
    pub(super) kind: FlyoutKind,
    pub(super) rows: Vec<FlyoutRow>,
    pub(super) selected: Option<usize>,
    /// Whether the keys put the mark where it is and nothing was typed
    /// since: only then does Space choose a marked tick, colour or mode.
    pub(super) mark_by_keys: bool,
    pub(super) scroll: usize,
    pub(super) close_hovered: bool,
    pub(super) confirm: Option<RowConfirm>,
    pub(super) style: BarStyle,
    pub(super) press: Option<Press>,
    /// Its windows show as cards, so laid out; the rows they add once a card
    /// needed them, until the surface closes; the pointer on their toolbars.
    pub(super) cards: Option<CardLayout>,
    pub(super) grown: CardRows,
    pub(super) toolbar: ToolbarPointer,
    /// A preview, or held with the focus.
    pub(super) mode: FlyoutMode,
    /// The slot whose windows a picker shows, when it is not the button it
    /// was opened from (a picker opened from the overflow list).
    pub(super) slot: Option<u64>,
    /// Each previewed window as its thumbnail shows it, by its id, and the
    /// scale its sizes were read at.
    pub(super) sources: Vec<(u64, PreviewSource)>,
    pub(super) sources_scale: DpiScale,
    /// Each card's width by its window's id once the surface showed: held.
    pub(super) held_widths: Option<Vec<(u64, f32)>>,
    /// The hive a naming popover or a hive card is for, by id, and the
    /// member a pick of its windows is for.
    pub(super) hive: Option<String>,
    pub(super) member: Option<String>,
    /// The language its own words are in, and its rows' text fitted to it.
    pub(super) catalog: &'static Catalog,
    pub(super) fitted: FittedText,
    /// The rows of the levels above the one shown, nearest last.
    pub(super) earlier: Vec<Vec<FlyoutRow>>,
    /// What the name field copied or cut, for the clipboard.
    pub(super) copied: Option<String>,
}

impl WindowFlyout {
    /// A surface of `rows`, the mark on `start_on` (else the first row that
    /// takes it).
    pub fn new(
        kind: FlyoutKind,
        rows: Vec<FlyoutRow>,
        style: BarStyle,
        start_on: Option<usize>,
        catalog: &'static Catalog,
    ) -> WindowFlyout {
        let mut flyout = WindowFlyout {
            kind,
            rows,
            selected: None,
            mark_by_keys: false,
            scroll: 0,
            close_hovered: false,
            confirm: None,
            style,
            press: None,
            cards: None,
            grown: CardRows::default(),
            toolbar: ToolbarPointer::default(),
            mode: FlyoutMode::Held,
            slot: None,
            sources: Vec::new(),
            sources_scale: DpiScale::from_dots_per_inch(96),
            held_widths: None,
            hive: None,
            member: None,
            catalog,
            fitted: FittedText::default(),
            earlier: Vec::new(),
            copied: None,
        };
        flyout.selected = start_on
            .filter(|index| flyout.rows.get(*index).is_some_and(FlyoutRow::is_selectable))
            .or_else(|| flyout.next_selectable(0, 1));
        flyout.reveal_selected();
        flyout.grown = flyout.card_rows();
        flyout
    }

    pub fn kind(&self) -> FlyoutKind {
        self.kind
    }

    pub fn rows(&self) -> &[FlyoutRow] {
        &self.rows
    }

    /// A picker of the windows of the slot `key`, opened from elsewhere.
    pub fn for_slot(mut self, key: u64) -> WindowFlyout {
        self.slot = Some(key);
        self
    }

    /// The slot a picker opened from elsewhere shows.
    pub fn slot(&self) -> Option<u64> {
        self.slot
    }

    /// New rows, as windows came and went or retitled: the mark, a press in
    /// flight and an open confirm stay with their row's window or action
    /// wherever it now sits; the mark of a row that went moves to the next.
    pub fn set_rows(&mut self, rows: Vec<FlyoutRow>) {
        let old = std::mem::replace(&mut self.rows, rows);
        let moved = |index: usize| {
            let row = old.get(index)?;
            self.rows.iter().position(|fresh| fresh.is_same_row(row))
        };
        let selected = self.selected.and_then(moved);
        let confirm = self.confirm.take().and_then(|confirm| {
            Some(RowConfirm {
                row: moved(confirm.row)?,
                ..confirm
            })
        });
        let press = self.press.and_then(|(row, close, at)| match row {
            CONFIRM_PRESS => confirm.is_some().then_some((row, close, at)),
            row => moved(row).map(|row| (row, close, at)),
        });
        let at = self.selected.unwrap_or(0);
        self.confirm = confirm;
        self.press = press;
        self.selected = selected
            .or_else(|| self.next_selectable(at.min(self.rows.len().saturating_sub(1)), 1))
            .or_else(|| self.next_selectable(self.rows.len().saturating_sub(1), -1));
        self.scroll = self
            .scroll
            .min(scrolling_rows(&self.rows).saturating_sub(1));
        self.keep_card_limit();
        self.reveal_selected();
        self.grown = self.grown.with(self.card_rows());
        self.keep_toolbar_pointer();
    }

    /// The window's size: the panel and its shadow margin.
    pub fn size(&self) -> LogicalSize {
        let panel = self.panel_size();
        LogicalSize {
            width: panel.width + MARGIN * 2.0,
            height: panel.height + MARGIN * 2.0,
        }
    }

    pub(super) fn panel_size(&self) -> LogicalSize {
        match self.cards {
            Some(layout) => cards_panel(&self.card_widths(), layout, self.grown),
            None => LogicalSize {
                width: self.list_width(),
                height: panel_height(&self.panel_boxes()),
            },
        }
    }

    /// A list's width: a menu as wide as its words, within its bounds.
    fn list_width(&self) -> f32 {
        match self.kind {
            FlyoutKind::Menu | FlyoutKind::BarMenu if self.fitted.width > 0.0 => self.fitted.width,
            _ => self.panel_width(),
        }
    }

    /// Each shown row's index and box, in window DIPs.
    pub(super) fn boxes(&self) -> Vec<(usize, LogicalRect)> {
        match self.cards {
            Some(layout) => self.card_boxes(layout),
            None => self.list_boxes(),
        }
    }

    /// Each shown row's box in the panel, before the window's shadow margin.
    fn panel_boxes(&self) -> Vec<(usize, LogicalRect)> {
        let confirming = self.confirm.as_ref().map(|confirm| confirm.row);
        let extra = |index: usize| self.fitted.extra_height(index, confirming == Some(index));
        row_boxes(
            &self.rows,
            self.list_width(),
            self.scroll,
            confirming,
            &extra,
        )
    }

    fn list_boxes(&self) -> Vec<(usize, LogicalRect)> {
        self.panel_boxes()
        .into_iter()
        .map(|(index, rect)| {
            (
                index,
                LogicalRect {
                    left: rect.left + MARGIN,
                    top: rect.top + MARGIN,
                    right: rect.right + MARGIN,
                    bottom: rect.bottom + MARGIN,
                },
            )
        })
        .collect()
    }

    pub(super) fn hit(&self, position: LogicalPoint) -> Option<(usize, bool)> {
        self.boxes().into_iter().find_map(|(index, rect)| {
            let head = LogicalRect {
                bottom: rect.top + ROW,
                ..rect
            };
            rect.contains(position).then(|| {
                let close = match self.cards {
                    Some(_) => close_of(rect),
                    None => Self::close_box(head),
                };
                let on_close = matches!(self.rows[index], FlyoutRow::Window { closable: true, .. })
                    && close.contains(position);
                (index, on_close)
            })
        })
    }
}
