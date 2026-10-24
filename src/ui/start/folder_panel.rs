//! A folder opened as a panel over the dimmed page, never expanded in place.
//! The panel is 408 wide: a header with the folder's name, then its tiles,
//! all medium, four across on a 96 pitch, three rows in view before it
//! scrolls. It centres on the folder's tile and opens below it when it fits,
//! above it otherwise, kept inside Start. A click on the dimmed page only
//! closes it; Backspace never does.

// -- Crate Imports --
use super::geometry::PAGE_BLEED;
use super::{Start, StartOutcome, Target};
use crate::config::{ItemAddress, StartItem};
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
/// The panel stays below the search row, and this far above the page bar.
const TOP_LIMIT: f32 = 64.0;
const BAR_CLEARANCE: f32 = 8.0;
/// Rows a wheel notch scrolls.
const WHEEL_ROWS: f32 = 1.0;

/// The open folder: its index on the page (its panel's, when it sits in the
/// tab a panel shows), its place in that tab, and how far its tiles scroll.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct OpenFolder {
    pub(super) index: usize,
    pub(super) inner: Option<usize>,
    pub(super) scroll: f32,
}

impl Start {
    /// The open folder's item, while one is open.
    pub(super) fn open_folder_item(&self) -> Option<&StartItem> {
        let open = self.arrange.folder?;
        match open.inner {
            None => self.current_items().get(open.index),
            Some(inner) => self.inner_items(open.index).0.get(inner),
        }
    }

    /// The address of the open folder, or of its tile `folder_index`.
    pub(super) fn open_folder_address(&self, folder_index: Option<usize>) -> Option<ItemAddress> {
        let open = self.arrange.folder?;
        match open.inner {
            None => self.address_of(open.index, folder_index),
            Some(inner) => self.inner_address(open.index, inner, folder_index),
        }
    }

    /// Whether `address` names the open folder or a tile in it.
    pub(super) fn holds_open_folder(&self, address: &ItemAddress) -> bool {
        self.arrange.folder.is_some_and(|open| {
            address.page == self.page
                && address.index == open.index
                && address.tab.map(|spot| spot.index) == open.inner
        })
    }

    /// Where the open folder's own tile sits, on the page or in its tab.
    pub(super) fn open_folder_tile(&self) -> Option<LogicalRect> {
        let open = self.arrange.folder?;
        match open.inner {
            None => self
                .item_places()
                .into_iter()
                .find(|(index, _)| *index == open.index)
                .map(|(_, rect)| rect),
            Some(inner) => self.inner_place(open.index, inner),
        }
    }

    /// Open the folder at `index` on the page.
    pub(super) fn open_folder(&mut self, index: usize) {
        self.open_folder_at(index, None);
    }

    /// Open the folder at `index` on the page, or the one at `inner` in the
    /// tab the panel at `index` shows.
    pub(super) fn open_folder_at(&mut self, index: usize, inner: Option<usize>) {
        let item = match inner {
            None => self.current_items().get(index),
            Some(inner) => self.inner_items(index).0.get(inner),
        };
        if !matches!(item, Some(StartItem::Folder { .. })) {
            return;
        }
        self.arrange.folder = Some(OpenFolder { index, inner, scroll: 0.0 });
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
        let tile = self.open_folder_tile()?;
        let rows = self
            .open_folder_count()
            .div_ceil(COLUMNS)
            .clamp(1, VISIBLE_ROWS);
        let height = HEADER + rows as f32 * TILE_PITCH - (TILE_PITCH - TILE) + BOTTOM_PADDING;
        let geometry = self.geometry();
        let column = geometry.column;
        let centre = (tile.left + tile.right) / 2.0;
        let left = (centre - PANEL_WIDTH / 2.0).clamp(column.left + SIDE, column.right - SIDE - PANEL_WIDTH);
        let below = tile.bottom + 8.0;
        let bottom_limit = geometry.bar.top - BAR_CLEARANCE;
        let top = if below + height <= bottom_limit {
            below
        } else {
            tile.top - 8.0 - height
        };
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

    /// The panel's area for its tiles, which clips them as they scroll: their
    /// rows with the page's bleed above and below, so a ring round the first
    /// or last row in view draws whole. The bleed is the gap between rows, so
    /// scrolled by whole rows nothing of a row out of view shows.
    pub(super) fn folder_body_rect(&self) -> Option<LogicalRect> {
        let panel = self.folder_panel_rect()?;
        Some(LogicalRect {
            top: panel.top + HEADER - PAGE_BLEED,
            bottom: panel.bottom - BOTTOM_PADDING + PAGE_BLEED,
            ..panel
        })
    }

    /// Whether the open folder's tile at `bounds` reaches the rows in view.
    /// One wholly in the bleed draws nothing, its focus ring included, and
    /// answers no pointer.
    pub(super) fn folder_slot_shown(&self, bounds: LogicalRect) -> bool {
        self.folder_body_rect()
            .is_some_and(|body| bounds.bottom > body.top + PAGE_BLEED && bounds.top < body.bottom - PAGE_BLEED)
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
            self.hover_after_scroll();
        }
        StartOutcome::redraw(changed)
    }

    /// The pointer resting on the open group's tiles as they scroll rests on
    /// the tile now under it, its veil snapping there with no fade, so a fine
    /// scroll leaves no trail.
    fn hover_after_scroll(&mut self) {
        let (Some(at), Some(body)) = (self.pointer, self.folder_body_rect()) else {
            return;
        };
        if !body.contains(at) {
            return;
        }
        let shown = |index: &usize| self.folder_item_rect(*index).filter(|place| self.folder_slot_shown(*place));
        let under = (0..self.open_folder_count()).find(|index| shown(index).is_some_and(|place| place.contains(at)));
        self.hover = Some(under.map_or(Target::Plate, Target::FolderItem));
        self.motion.snap_veil();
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
