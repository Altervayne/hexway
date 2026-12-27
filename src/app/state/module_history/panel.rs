//! The History panel on the UI thread. A click on the History element opens
//! it (`open_history_panel`): the dot clears and the time is kept, and the
//! status window shows the latest seven entries of the list the reader last
//! gave, as rows (`panel_rows`). The panel then asks the reader to check the
//! files of the rows it lists and the thumbnail worker for their pictures,
//! and takes each answer as the work-results signal brings it: the rows are
//! made again from the list, the states and the pictures held, and the panel
//! repaints. A file entry shows as loading until its file was checked, so the
//! first thing the panel asks is the read. Closing the panel releases the
//! thumbnails when no other view of the history is open.

// -- Std Imports --
use std::time::SystemTime;

// -- Crate Imports --
use super::super::AppState;
use super::super::module_gate::HISTORY;
use super::super::status::StatusKind;
use super::panel_rows::{RowFacts, history_row, panel_row, picture_entry, row_thumb};
use crate::app::module_history::FeedItem;
use crate::calendar::{WallTime, ZoneProvider, wall_of_instant};
use crate::config::module_history::EntryId;
use crate::platform::{ForeignWindow, WindowHandle, WindowsZones};
use crate::render::{DpiScale, LogicalRect};
use crate::ui::copy::chord_keys;
use crate::ui::{HistoryFeed, HistoryPanel, RowAct, RowThumb, StartAnchor, StatusPanel};

/// How many of the latest entries the panel lists.
pub(super) const PANEL_ROWS: usize = 7;

impl AppState {
    /// Whether the History panel is open.
    pub(in crate::app::state) fn history_panel_open(&self) -> bool {
        self.status_flyout.visible && matches!(self.status_flyout.opened_for, Some((_, StatusKind::History)))
    }

    /// Open the panel from the History element of `bar`: the history counts
    /// as seen, and the panel shows the list as it stands while the read and
    /// the pictures it asks for come in. From the keyboard, its first row
    /// has the ring.
    pub(in crate::app::state) fn open_history_panel(
        &mut self,
        bar: WindowHandle,
        anchor: StartAnchor,
        return_to: Option<ForeignWindow>,
        (in_place, keyboard): (bool, bool),
    ) {
        // The panel it would have taken the place of goes, as it would have.
        if self.refuses(HISTORY) {
            return self.close_status_flyout(true);
        }
        self.note_history_opened(SystemTime::now());
        self.renew_history_thumbs();
        self.modules_thumbs_stale();
        self.module_history.panel_asked = None;
        self.module_history.panel_pixels = None;
        let style = self.settings.effective.look.start_style;
        let mut panel = HistoryPanel::new(self.history_feed(false), self.catalog(), style);
        if keyboard {
            panel.focus_first_row();
        }
        self.show_status_panel((bar, StatusKind::History), StatusPanel::History(Box::new(panel)), anchor, return_to, in_place);
        self.refresh_history_panel(false);
    }

    /// The panel's list, files and pictures changed: it shows them, asking
    /// for the read of its rows' files and for their pictures. The window
    /// is drawn again when the rows changed, or when `pictured`: a picture
    /// landed on the device under a key a row already named.
    pub(in crate::app::state) fn refresh_history_panel(&mut self, pictured: bool) {
        if !self.history_panel_open() {
            return;
        }
        self.ask_history_read();
        // A well of other pixels (the window moved to a screen of another
        // scale) starts a new epoch, so answers for the old size are dropped.
        let pixels = self.panel_pixels();
        if self.module_history.panel_pixels.replace(pixels).is_some_and(|before| before != pixels) {
            self.renew_history_thumbs();
            self.modules_thumbs_stale();
        }
        let feed = self.history_feed(true);
        let Some(StatusPanel::History(panel)) = self.status_flyout.panel.as_mut() else {
            return;
        };
        if panel.set_feed(feed) || pictured {
            self.place_and_draw_status();
        }
    }

    /// The row action the pointer is on in the open panel, and its place in
    /// the window's DIPs.
    pub(in crate::app::state) fn history_action_hovered(&self) -> Option<(RowAct, LogicalRect)> {
        match self.status_flyout.panel.as_ref() {
            Some(StatusPanel::History(panel)) if self.history_panel_open() => panel.hovered_action(),
            _ => None,
        }
    }

    /// A still's copy came to its end: its row says how it went, in the
    /// panel and in the window.
    pub(super) fn mark_history_copy(&mut self, key: u64, failed: bool) {
        let listed = match self.status_flyout.panel.as_mut() {
            Some(StatusPanel::History(panel)) if self.status_flyout.visible => panel.set_copied(key, failed),
            _ => false,
        };
        if listed {
            self.place_and_draw_status();
        }
        self.mark_modules_copy(key, failed);
    }

    /// A view of the history closed: with no other open, its thumbnails go.
    pub(in crate::app::state) fn history_view_closed(&mut self) {
        if !self.history_panel_open() {
            self.module_history.panel_asked = None;
            self.module_history.panel_pixels = None;
        }
        if !self.history_panel_open() && !self.modules_window_open() {
            self.close_history_thumbs();
        }
    }

    /// The clock ticked: the "Copied" on a row runs down.
    pub(in crate::app::state) fn tick_history_panel(&mut self) {
        let ticked = match self.status_flyout.panel.as_mut().filter(|_| self.status_flyout.visible) {
            Some(StatusPanel::History(panel)) => panel.tick(),
            _ => false,
        };
        if ticked {
            self.place_and_draw_status();
        }
    }

    /// The latest entries the list holds, newest first; a colour with no
    /// time has no place among them.
    pub(super) fn panel_items(&self) -> Vec<FeedItem> {
        let feed = self.module_history.known.feed();
        feed.map(|feed| feed.iter().filter(|item| !item.is_untimed()).take(PANEL_ROWS).cloned().collect()).unwrap_or_default()
    }

    /// Ask the reader for the files of the rows when they are not the ones
    /// it was last asked for.
    fn ask_history_read(&mut self) {
        let ids: Vec<EntryId> = self.panel_items().iter().filter_map(picture_entry).map(|entry| entry.id.clone()).collect();
        if self.module_history.panel_asked.as_ref() == Some(&ids) {
            return;
        }
        self.module_history.panel_asked = Some(ids.clone());
        self.read_module_history(ids);
    }

    /// The rows of the panel from the list, each file in the state last read
    /// for it. With `asking`, the pictures of the rows are asked of the
    /// thumbnail worker, at the pixels the status window's screen draws a
    /// well in; without, they show as loading.
    fn history_feed(&mut self, asking: bool) -> HistoryFeed {
        let items = self.panel_items();
        let pixels = self.panel_pixels();
        let wanted: Vec<(EntryId, (u32, u32))> =
            items.iter().filter_map(picture_entry).map(|entry| (entry.id.clone(), pixels)).collect();
        let shown = if asking { self.request_history_thumbs(&wanted) } else { Vec::new() };
        let mut shown = shown.into_iter();
        let zone = WindowsZones.local();
        let wall = |instant: i64| WallTime::from_wall_seconds(wall_of_instant(zone.as_ref(), instant));
        let favourites = self.settings_app.hexpick.favourites();
        let format = self.settings_app.hexpick.settings().picker.copy_format;
        let facts = RowFacts { catalog: self.catalog(), format, favourites: &favourites, wall: &wall };
        let known = &self.module_history.known;
        let rows = items
            .iter()
            .map(|item| {
                let entry = picture_entry(item);
                let thumb = entry.map_or(RowThumb::None, |_| shown.next().map_or(RowThumb::Loading, row_thumb));
                panel_row(history_row(item, entry.and_then(|entry| known.state_of(&entry.id)), thumb, &facts))
            })
            .collect();
        HistoryFeed { rows, capture_key: self.capture_key_text(), not_added: self.module_history.known.not_added() }
    }

    /// The device pixels a picture is decoded for at the status window's
    /// scale: the bar's, which the window is drawn at.
    fn panel_pixels(&self) -> (u32, u32) {
        let bar = self.status_flyout.opened_for.and_then(|(bar, _)| self.bars.iter().find(|instance| instance.handle == bar));
        let dpi = bar.map_or_else(|| self.status_flyout.handle.dpi(), |instance| instance.dpi);
        HistoryPanel::picture_pixels(DpiScale::from_dots_per_inch(dpi))
    }

    /// The capture hotkey as it is written, when Hexsnap has one.
    pub(super) fn capture_key_text(&self) -> Option<String> {
        match self.settings_app.hexpick.snap_settings().capture.hotkey {
            crate::config::HotkeySetting::Chord(chord) => Some(chord_keys(chord, self.catalog()).join("+")),
            crate::config::HotkeySetting::Off => None,
        }
    }
}
