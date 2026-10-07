//! A folder opened as a panel over the dimmed page, never expanded in place.
//! The panel is 408 wide: a header with the folder's name, then its tiles,
//! all medium, four across on a 96 pitch, three rows in view before it
//! scrolls. It centres on the folder's tile and opens below it when it fits,
//! above it otherwise, kept inside Start. A click on the dimmed page only
//! closes it; Backspace never does.

// -- Crate Imports --
use super::geometry::StartGeometry;
use super::{Start, StartOutcome, Target};
use crate::config::StartItem;
use crate::render::LogicalRect;

const PANEL_WIDTH: f32 = 408.0;
const HEADER: f32 = 48.0;
/// The panel's first row of tiles, below its top.
pub(super) const FOLDER_BODY_TOP: f32 = HEADER;
const BOTTOM_PADDING: f32 = 16.0;
const TILE_PITCH: f32 = 96.0;
const TILE: f32 = 88.0;
const COLUMNS: usize = 4;
const VISIBLE_ROWS: usize = 3;
const SIDE: f32 = 16.0;
/// The panel stays between these: below the search row, above the footer.
const TOP_LIMIT: f32 = 64.0;
const BOTTOM_LIMIT: f32 = 576.0;
/// Rows a wheel notch scrolls.
const WHEEL_ROWS: f32 = 1.0;

/// The open folder: its index on the page, and how far its tiles scroll.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct OpenFolder {
    pub(super) index: usize,
    pub(super) scroll: f32,
}

impl Start {
    /// The open folder's item, while one is open.
    pub(super) fn open_folder_item(&self) -> Option<&StartItem> {
        let open = self.arrange.folder?;
        self.current_items().get(open.index)
    }

    /// Open the folder at `index` on the page.
    pub(super) fn open_folder(&mut self, index: usize) {
        if !matches!(
            self.current_items().get(index),
            Some(StartItem::Folder { .. })
        ) {
            return;
        }
        self.arrange.folder = Some(OpenFolder { index, scroll: 0.0 });
        self.arrange.menu = None;
        self.hover = None;
        self.motion.overlay_changed(true);
    }

    /// Close the open folder.
    pub(super) fn close_folder(&mut self) -> StartOutcome {
        if self.arrange.folder.take().is_none() {
            return StartOutcome::unchanged();
        }
        if matches!(self.focus, Some(Target::FolderItem(_))) {
            self.focus = None;
        }
        self.motion.overlay_changed(false);
        StartOutcome::redraw(true)
    }

    /// How many tiles the open folder holds.
    fn open_folder_count(&self) -> usize {
        match self.open_folder_item() {
            Some(StartItem::Folder { tiles, .. }) => tiles.len(),
            _ => 0,
        }
    }

    /// The open folder's panel, in Start's DIPs.
    pub(super) fn folder_panel_rect(&self) -> Option<LogicalRect> {
        let open = self.arrange.folder?;
        let tile = self
            .item_places()
            .into_iter()
            .find(|(index, _)| *index == open.index)
            .map(|(_, rect)| rect)?;
        let rows = self
            .open_folder_count()
            .div_ceil(COLUMNS)
            .clamp(1, VISIBLE_ROWS);
        let height = HEADER + rows as f32 * TILE_PITCH - (TILE_PITCH - TILE) + BOTTOM_PADDING;
        let centre = (tile.left + tile.right) / 2.0;
        let left = (centre - PANEL_WIDTH / 2.0).clamp(SIDE, self.size.width - SIDE - PANEL_WIDTH);
        let below = tile.bottom + 8.0;
        let top = if below + height <= BOTTOM_LIMIT {
            below
        } else {
            tile.top - 8.0 - height
        };
        let bottom_limit = StartGeometry::of(self.size).footer.top.min(BOTTOM_LIMIT);
        let top = top.clamp(TOP_LIMIT, (bottom_limit - height).max(TOP_LIMIT));
        Some(LogicalRect {
            left: left.round(),
            top: top.round(),
            right: left.round() + PANEL_WIDTH,
            bottom: top.round() + height,
        })
    }

    /// The open folder's tile at `index`, in Start's DIPs, scrolled.
    pub(super) fn folder_item_rect(&self, index: usize) -> Option<LogicalRect> {
        let panel = self.folder_panel_rect()?;
        let scroll = self.arrange.folder?.scroll;
        let column = (index % COLUMNS) as f32;
        let row = (index / COLUMNS) as f32;
        let left = panel.left + SIDE + column * TILE_PITCH;
        let top = panel.top + HEADER + row * TILE_PITCH - scroll;
        Some(LogicalRect {
            left,
            top,
            right: left + TILE,
            bottom: top + TILE,
        })
    }

    /// The panel's area for its tiles, which clips them as they scroll.
    pub(super) fn folder_body_rect(&self) -> Option<LogicalRect> {
        let panel = self.folder_panel_rect()?;
        Some(LogicalRect {
            top: panel.top + HEADER,
            bottom: panel.bottom - BOTTOM_PADDING + 8.0,
            ..panel
        })
    }

    /// Scroll the open folder's tiles by `delta` wheel units.
    pub(super) fn scroll_folder(&mut self, delta: i32) -> StartOutcome {
        let count = self.open_folder_count();
        let rows = count.div_ceil(COLUMNS);
        let maximum = (rows.saturating_sub(VISIBLE_ROWS)) as f32 * TILE_PITCH;
        let Some(open) = self.arrange.folder.as_mut() else {
            return StartOutcome::unchanged();
        };
        let notches = delta as f32 / 120.0;
        let scroll = (open.scroll - notches * WHEEL_ROWS * TILE_PITCH).clamp(0.0, maximum);
        let changed = scroll != open.scroll;
        open.scroll = scroll;
        if changed {
            self.motion.overlay_changed(false);
        }
        StartOutcome::redraw(changed)
    }

    /// Move the focus between the open folder's tiles: across, or a row up
    /// or down.
    pub(super) fn folder_arrow(&mut self, step: isize) -> StartOutcome {
        let count = self.open_folder_count();
        if count == 0 {
            return StartOutcome::unchanged();
        }
        let next = match self.focus {
            Some(Target::FolderItem(current)) => {
                (current as isize + step).clamp(0, count as isize - 1) as usize
            }
            _ => 0,
        };
        let changed = self.focus != Some(Target::FolderItem(next));
        self.focus = Some(Target::FolderItem(next));
        self.keep_folder_item_in_view(next);
        self.motion.overlay_changed(false);
        StartOutcome::redraw(changed)
    }

    /// Scroll the panel so the tile at `index` is in view.
    fn keep_folder_item_in_view(&mut self, index: usize) {
        let row = (index / COLUMNS) as f32;
        let Some(open) = self.arrange.folder.as_mut() else {
            return;
        };
        let top = row * TILE_PITCH;
        let view = VISIBLE_ROWS as f32 * TILE_PITCH;
        if top < open.scroll {
            open.scroll = top;
        } else if top + TILE_PITCH > open.scroll + view {
            open.scroll = top + TILE_PITCH - view;
        }
    }

    /// The rows a step of Up or Down moves in the panel.
    pub(super) fn folder_row_step() -> isize {
        COLUMNS as isize
    }
}
