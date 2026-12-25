//! The hidden icons' face: a face of the status window, opened by the
//! chevron, centred on it, showing the icons folded off the bar first, then
//! the hidden ones, five to a row, as many rows as there are up to the room
//! its screen has, with a foot that opens the tray's settings. Opened from the
//! keyboard it shows the icons on the bar too, in sections, a filter that
//! finds an icon by its tooltip, and the focus on the first icon: arrows
//! move, Enter or Space selects, Shift+F10 or the menu key opens the app's
//! menu at the icon. The face never shrinks while it is open, so a filter
//! that finds fewer icons leaves it where it is under the pointer. A click,
//! Enter or Space on an icon closes the face and hands the icon up, so its
//! app's window takes the foreground; a right-click or the menu key hands up
//! the app's menu and the face stays under it.

// Submodules.
#[cfg(test)]
mod budget_tests;
mod draw;
mod input;
#[cfg(test)]
mod input_tests;
mod layout;

// -- Crate Imports --
use super::chrome::PanelFrame;

use crate::config::BarStyle;
use crate::locale::{Catalog, folded_needle, folded_text};
use crate::render::{DpiScale, LogicalPoint, LogicalRect, LogicalSize, TextStyle};
use crate::ui::bar::{TrayCellShown, tray_picture_key};
use layout::{Line, cell, foot_link, lines, panel_size, placed, rows_that_fit, view_height};

/// What the pointer or the keys can land on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Target {
    Icon(u64),
    Foot,
}

/// The face's state.
pub struct TrayPanel {
    on_bar: Vec<TrayCellShown>,
    hidden: Vec<TrayCellShown>,
    /// Opened from the keyboard: the icons on the bar too, in sections, and
    /// a filter.
    sections: bool,
    /// A key moved the focus: its ring shows.
    focus_shown: bool,
    query: String,
    focus: usize,
    first_line: usize,
    /// The most rows of cells the screen has room for; the rest scroll.
    most_rows: usize,
    /// The tallest the content has been since the face opened.
    held: f32,
    hovered: Option<Target>,
    pressed: Option<(Target, bool)>,
    ink: u32,
    /// Where a dragged icon would land among the hidden icons shown.
    drop_at: Option<usize>,
    wheel_rest: i32,
    catalog: &'static Catalog,
    style: BarStyle,
    frame: PanelFrame,
}

impl TrayPanel {
    /// A face showing `hidden` (folded icons first), and from the keyboard
    /// `on_bar` too, its pictures re-inked to `ink`.
    pub fn new(
        (on_bar, hidden): (Vec<TrayCellShown>, Vec<TrayCellShown>),
        keyboard: bool,
        ink: u32,
        catalog: &'static Catalog,
        style: BarStyle,
    ) -> TrayPanel {
        TrayPanel {
            on_bar,
            hidden,
            sections: keyboard,
            focus_shown: keyboard,
            query: String::new(),
            focus: 0,
            first_line: 0,
            most_rows: usize::MAX,
            held: 0.0,
            hovered: None,
            pressed: None,
            ink,
            drop_at: None,
            wheel_rest: 0,
            catalog,
            style,
            frame: PanelFrame::default(),
        }
    }

    /// Take the tray as it now is; the focus stays on its icon when it can.
    /// Returns whether anything the face shows changed.
    pub fn set_cells(&mut self, (on_bar, hidden): (Vec<TrayCellShown>, Vec<TrayCellShown>), ink: u32) -> bool {
        if (&on_bar, &hidden, ink) == (&self.on_bar, &self.hidden, self.ink) {
            return false;
        }
        let focused = self.entries().get(self.focus).map(|(_, cell)| cell.id);
        self.on_bar = on_bar;
        self.hidden = hidden;
        self.ink = ink;
        let entries = self.entries();
        self.focus = focused.and_then(|id| entries.iter().position(|(_, cell)| cell.id == id)).unwrap_or(0);
        self.first_line = self.first_line.min(self.lines().len().saturating_sub(1));
        true
    }

    /// Show where a dragged icon would land among the hidden icons, before
    /// the one at that place or after the last. Returns whether it moved.
    pub fn set_drop_at(&mut self, drop_at: Option<usize>) -> bool {
        std::mem::replace(&mut self.drop_at, drop_at) != drop_at
    }

    /// Each icon in view with its cell, in window DIPs.
    pub fn icon_cells(&self) -> Vec<(u64, LogicalRect)> {
        self.cells_in_view()
    }

    /// The icon at `position`, in window DIPs.
    pub fn icon_at(&self, position: LogicalPoint) -> Option<u64> {
        match self.target_at(position) {
            Some(Target::Icon(id)) => Some(id),
            _ => None,
        }
    }

    /// A press that lifted its icon for a drag is no click.
    pub fn forget_press(&mut self) {
        self.pressed = None;
    }

    /// The icon the pointer is over, and its cell in window DIPs.
    pub fn hovered_icon(&self) -> Option<(u64, LogicalRect)> {
        let Some(Target::Icon(id)) = self.hovered else {
            return None;
        };
        self.cells_in_view().into_iter().find(|(cell, _)| *cell == id)
    }

    /// Put the focus on the icon `id`. Returns whether the face shows it.
    pub fn focus_on(&mut self, id: u64) -> bool {
        let Some(index) = self.entries().iter().position(|(_, cell)| cell.id == id) else {
            return false;
        };
        self.focus = index;
        self.focus_shown = true;
        true
    }

    pub fn frame(&self) -> PanelFrame {
        self.frame.clone()
    }

    pub fn set_frame(&mut self, frame: PanelFrame) {
        self.frame = frame;
    }

    /// Show every row a panel no taller than `most` holds, and hold the
    /// tallest content shown since the face opened, within that room.
    pub fn fit_height(&mut self, most: f32) {
        let most = most - self.frame.margins_across();
        let lines = self.lines();
        self.most_rows = rows_that_fit(&lines, most);
        let rows = lines.iter().filter(|line| matches!(line, Line::Cells { .. })).count();
        if rows <= self.most_rows {
            self.first_line = 0;
        }
        let view = view_height(&lines, self.first_line, self.most_rows);
        let room = most - layout::PADDING - layout::FOOT;
        self.held = self.held.max(view).min(room.max(view));
    }

    pub fn fit_text(&mut self, _measure: &dyn Fn(&str, TextStyle) -> f32) {}

    /// The window's size.
    pub fn size(&self) -> LogicalSize {
        self.frame.window_size(panel_size(self.content_height()))
    }

    /// The content's height: the lines in view, or the tallest shown since
    /// the face opened.
    fn content_height(&self) -> f32 {
        view_height(&self.lines(), self.first_line, self.most_rows).max(self.held)
    }

    /// The pictures the face draws at `scale`, as `(serial, pixels, key)`.
    pub fn wanted_pictures(&self, scale: DpiScale) -> Vec<(u64, u32, u64)> {
        let pixels = scale.logical_to_physical(crate::ui::bar::TRAY_ICON).max(1) as u32;
        self.on_bar
            .iter()
            .chain(&self.hidden)
            .filter_map(|cell| cell.picture)
            .map(|serial| (serial, pixels, tray_picture_key(serial, pixels, self.ink)))
            .collect()
    }

    /// The serials of every picture the face draws, fallbacks included.
    pub fn serials(&self) -> Vec<u64> {
        self.on_bar.iter().chain(&self.hidden).flat_map(|cell| cell.picture.into_iter().chain(cell.previous)).collect()
    }

    /// The icons shown, in order, each with whether it is hidden; filtered
    /// by what was typed, against an icon's name and its tooltip.
    fn entries(&self) -> Vec<(bool, &TrayCellShown)> {
        let needle = folded_needle(&self.query);
        let matches = |cell: &&TrayCellShown| {
            needle.is_empty()
                || std::iter::once(cell.name.as_str()).chain(cell.tip.iter().map(|line| line.as_str())).any(|line| {
                    let folded: Vec<char> = folded_text(line).chars().collect();
                    folded.windows(needle.len()).any(|window| window == needle.as_slice())
                })
        };
        let on_bar = self.on_bar.iter().filter(matches).filter(|_| self.sections).map(|cell| (false, cell));
        let hidden = self.hidden.iter().filter(matches).map(|cell| (true, cell));
        on_bar.chain(hidden).collect()
    }

    fn lines(&self) -> Vec<Line> {
        let entries = self.entries();
        let on_bar = entries.iter().filter(|(hidden, _)| !hidden).count();
        lines(on_bar, entries.len() - on_bar, self.sections)
    }

    /// Where the panel starts in its window.
    fn origin(&self) -> LogicalPoint {
        let panel = self.frame.panel_rect(panel_size(self.content_height()));
        LogicalPoint { x: panel.left, y: panel.top }
    }

    /// Each icon in view with its cell, in window DIPs.
    fn cells_in_view(&self) -> Vec<(u64, LogicalRect)> {
        let origin = self.origin();
        let entries = self.entries();
        let mut cells = Vec::new();
        for (line, top) in placed(&self.lines(), self.first_line, self.most_rows) {
            let Line::Cells { hidden, first, count } = line else {
                continue;
            };
            let list: Vec<&TrayCellShown> = entries.iter().filter(|(in_hidden, _)| *in_hidden == hidden).map(|(_, cell)| *cell).collect();
            for slot in 0..count {
                if let Some(entry) = list.get(first + slot) {
                    let rect = cell(slot, top);
                    cells.push((entry.id, shifted(rect, origin)));
                }
            }
        }
        cells
    }

    fn foot(&self) -> LogicalRect {
        shifted(foot_link(self.content_height()), self.origin())
    }

    fn target_at(&self, position: LogicalPoint) -> Option<Target> {
        if let Some((id, _)) = self.cells_in_view().into_iter().find(|(_, rect)| rect.contains(position)) {
            return Some(Target::Icon(id));
        }
        self.foot().contains(position).then_some(Target::Foot)
    }
}

/// A rect moved by `origin`.
fn shifted(rect: LogicalRect, origin: LogicalPoint) -> LogicalRect {
    LogicalRect { left: rect.left + origin.x, top: rect.top + origin.y, right: rect.right + origin.x, bottom: rect.bottom + origin.y }
}
