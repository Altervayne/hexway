//! The modules history window on the UI thread. It shows the list the
//! reader last gave, every entry as a row (`panel_rows` words them, as the
//! panel's) with what the window filters, searches, sorts and groups by; it
//! asks the reader for the files of the rows on screen and the thumbnail
//! worker for their pictures, and again whenever scrolling or a filter, a
//! sort or a search changes which rows those are. A file entry shows as
//! loading until its file was checked, so the first thing the window asks is
//! the read. The stores are read as the window opens and each time it is
//! activated; nothing re-reads while it stays in front.

// -- Std Imports --
use std::time::{SystemTime, UNIX_EPOCH};

// -- Crate Imports --
use super::super::AppState;
use super::super::timers::{COPIED_FLASH_STEP, COPIED_FLASH_TIMER};
use super::panel_rows::{RowFacts, history_row, picture_entry, row_key, row_thumb};
use crate::app::module_history::FeedItem;
use crate::calendar::{CivilDate, WallTime, ZoneProvider, wall_of_instant};
use crate::config::module_history::{EntryBody, EntryId, FileReference, FileState, HistoryModule};
use crate::config::{CopyFormat, HexColour};
use crate::platform::WindowsZones;
use crate::render::DpiScale;
use crate::ui::{HistoryKind, HistoryPanel, HistoryWindowFeed, RowThumb, WindowItem};

/// What the window's rows were last made from.
#[derive(PartialEq)]
pub(super) struct BuiltFrom {
    revision: u64,
    catalog: usize,
    format: CopyFormat,
    favourites: Vec<HexColour>,
    today: i64,
}

/// What the window last asked of the reader and the thumbnail worker.
#[derive(Default)]
pub(super) struct WindowAsk {
    /// What the rows were last made from; none to make them again.
    built: Option<BuiltFrom>,
    /// The entries whose files the reader was last asked about; none to ask
    /// again.
    asked: Option<Vec<EntryId>>,
    /// The rows on screen, the view they belong to and the device pixels of
    /// their wells the pictures were last asked for; none to ask again.
    shown: Option<(Vec<u64>, u64, (u32, u32))>,
}

impl WindowAsk {
    /// Whether the files of `ids` are to be asked of the reader: they are
    /// not the ones it was last asked about. Notes them.
    fn needs_read(&mut self, ids: &[EntryId]) -> bool {
        if self.asked.as_deref() == Some(ids) {
            return false;
        }
        self.asked = Some(ids.to_vec());
        true
    }
}

impl AppState {
    /// Whether the history window is open.
    pub(in crate::app::state) fn modules_window_open(&self) -> bool {
        self.settings_app.modules_window.is_some()
    }

    /// The window opened: the stores are read, and the pictures asked for
    /// again from a new epoch.
    pub(in crate::app::state) fn history_window_opened(&mut self) {
        self.renew_history_thumbs();
        self.module_history.window = WindowAsk::default();
        self.refresh_modules_window(false);
    }

    /// The window came forward, or was asked to open while it was open: the
    /// stores are read again at its next frame.
    pub(in crate::app::state) fn modules_history_asked_again(&mut self) {
        self.module_history.window = WindowAsk::default();
        if let Some(instance) = self.settings_app.modules_window.as_ref() {
            instance.handle.invalidate_all();
        }
    }

    /// A window gained or lost the foreground: when the history window
    /// gained it, the stores are read again at its next frame.
    pub(in crate::app::state) fn modules_history_activated(&mut self) {
        let in_front = self.settings_app.modules_window.as_ref().is_some_and(|instance| instance.handle.is_foreground());
        if in_front {
            self.module_history.window = WindowAsk::default();
        }
    }

    /// The pictures the window asked for were dropped from under it (another
    /// view started a new epoch): it asks again at its next frame.
    pub(in crate::app::state) fn modules_thumbs_stale(&mut self) {
        self.module_history.window.shown = None;
        if let Some(instance) = self.settings_app.modules_window.as_ref() {
            instance.handle.invalidate_all();
        }
    }

    /// The list, the files or the pictures changed: the window shows them,
    /// asking for the read of its rows' files and for their pictures. The
    /// window is drawn again when the rows changed, or when `pictured`: a
    /// picture landed on the device under a key a row already named.
    pub(in crate::app::state) fn refresh_modules_window(&mut self, pictured: bool) {
        if !self.modules_window_open() {
            return;
        }
        // A reader answer that changed neither the list nor a file's state, with
        // the same favourites, words and day, leaves every row as it is.
        let signature = self.modules_signature();
        if !pictured && self.module_history.window.built.as_ref() != Some(&signature) {
            let feed = self.modules_feed();
            self.module_history.window.built = Some(signature);
            self.module_history.window.shown = None;
            if let Some(instance) = self.settings_app.modules_window.as_mut() {
                if instance.view.modules_set_feed(feed) {
                    instance.handle.invalidate_all();
                }
            }
        }
        self.follow_modules_history();
        if pictured {
            if let Some(instance) = self.settings_app.modules_window.as_ref() {
                instance.handle.invalidate_all();
            }
        }
    }

    /// Ask for what the rows on screen need, when they are not the rows,
    /// the view or the pixels it was last asked for.
    pub(in crate::app::state) fn follow_modules_history(&mut self) {
        let Some(instance) = self.settings_app.modules_window.as_ref() else {
            return;
        };
        let pixels = HistoryPanel::picture_pixels(DpiScale::from_dots_per_inch(instance.dpi));
        let now = (instance.view.modules_on_screen(), instance.view.modules_generation(), pixels);
        let before = &self.module_history.window.shown;
        if before.as_ref() == Some(&now) {
            return;
        }
        // Another view of the list, or another scale, starts a new epoch.
        if before.as_ref().is_some_and(|(_, view, was)| *view != now.1 || *was != pixels) {
            self.renew_history_thumbs();
        }
        let keys = now.0.clone();
        self.module_history.window.shown = Some(now);
        let wanted = self.module_history.picture_ids(&keys);
        let ids: Vec<EntryId> = wanted.iter().map(|(_, id)| id.clone()).collect();
        if self.module_history.window.needs_read(&ids) {
            self.read_module_history(ids);
        }
        let asks: Vec<(EntryId, (u32, u32))> = wanted.iter().map(|(_, id)| (id.clone(), pixels)).collect();
        let shown = self.request_history_thumbs(&asks);
        let thumbs: Vec<(u64, RowThumb)> = wanted.iter().map(|(key, _)| *key).zip(shown.into_iter().map(row_thumb)).collect();
        if let Some(instance) = self.settings_app.modules_window.as_mut() {
            if instance.view.modules_set_thumbs(thumbs) {
                instance.handle.invalidate_all();
            }
        }
    }

    /// What the rows are made from: the reader's revision, the words' catalog,
    /// the colours' format and favourites, and the local day.
    fn modules_signature(&self) -> BuiltFrom {
        let zone = WindowsZones.local();
        let now = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |since| i64::try_from(since.as_secs()).unwrap_or(0));
        let today = WallTime::from_wall_seconds(wall_of_instant(zone.as_ref(), now)).map_or(0, |wall| wall.date.day_number());
        BuiltFrom {
            revision: self.module_history.known.revision(),
            catalog: std::ptr::from_ref(self.catalog()) as usize,
            format: self.settings_app.hexpick.settings().picker.copy_format,
            favourites: self.settings_app.hexpick.favourites(),
            today,
        }
    }

    /// Every entry of the list as the window shows it.
    fn modules_feed(&self) -> HistoryWindowFeed {
        let zone = WindowsZones.local();
        let wall = |instant: i64| WallTime::from_wall_seconds(wall_of_instant(zone.as_ref(), instant));
        let favourites = self.settings_app.hexpick.favourites();
        let format = self.settings_app.hexpick.settings().picker.copy_format;
        let facts = RowFacts { catalog: self.catalog(), format, favourites: &favourites, wall: &wall };
        let known = &self.module_history.known;
        let feed = known.feed().cloned();
        let listed: &[FeedItem] = feed.as_deref().unwrap_or_default();
        let items: Vec<WindowItem> = listed
            .iter()
            .map(|item| {
                let state = picture_entry(item).and_then(|entry| known.state_of(&entry.id));
                window_item(item, state, &facts)
            })
            .collect();
        let snapped = listed.iter().filter(|item| matches!(item, FeedItem::Entry(entry) if entry.kind().module() == HistoryModule::Hexsnap)).count();
        let cap = HistoryModule::Hexsnap.count_cap();
        let now = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |since| i64::try_from(since.as_secs()).unwrap_or(0));
        HistoryWindowFeed {
            items,
            today: wall(now).map_or(CivilDate { year: 1970, month: 1, day: 1 }, |wall| wall.date),
            capture_key: self.capture_key_text(),
            cut: (snapped >= cap).then_some(cap),
            read: feed.is_some(),
        }
    }

    /// A still's copy came to its end: the window's row says how it went.
    pub(super) fn mark_modules_copy(&mut self, key: u64, failed: bool) {
        if let Some(instance) = self.settings_app.modules_window.as_mut() {
            instance.view.modules_copied(key, failed, std::time::Instant::now());
            instance.handle.invalidate_all();
            let _ = self.host.handle().start_interval_timer(COPIED_FLASH_TIMER, COPIED_FLASH_STEP);
        }
    }
}

impl super::ModuleHistoryApp {
    /// The pictures' entries among the rows under `keys`, each with its
    /// key, in the order of `keys`.
    fn picture_ids(&self, keys: &[u64]) -> Vec<(u64, EntryId)> {
        let Some(feed) = self.known.feed().filter(|_| !keys.is_empty()) else {
            return Vec::new();
        };
        let found: Vec<(u64, EntryId)> =
            feed.iter().filter_map(|item| Some((row_key(item), picture_entry(item)?.id.clone()))).filter(|(key, _)| keys.contains(key)).collect();
        keys.iter().filter_map(|key| found.iter().find(|(held, _)| held == key).cloned()).collect()
    }
}

/// The window's item for `item`, its file in `state` (`None` before it was
/// checked).
fn window_item(item: &FeedItem, state: Option<&FileState>, facts: &RowFacts<'_>) -> WindowItem {
    let thumb = if picture_entry(item).is_some() { RowThumb::Loading } else { RowThumb::None };
    let row = history_row(item, state, thumb, facts);
    let day = (facts.wall)(item.created()).map(|wall| wall.date);
    let words = |file: Option<&FileReference>| file.map(|file| file.path.to_string_lossy().into_owned());
    let (kind, favourite, bytes, mut search) = match item {
        FeedItem::Colour { colour, .. } => (HistoryKind::Colour, facts.favourites.contains(colour), None, vec![colour.canonical_text()]),
        FeedItem::Entry(entry) => match &entry.body {
            EntryBody::Screenshot(shot) => {
                let bytes = shot.file.as_ref().map(|file| file.size).or_else(|| entry.kept_payload_bytes());
                (HistoryKind::Screenshot, false, bytes, words(shot.file.as_ref()).into_iter().collect())
            }
            EntryBody::Recording(recording) => {
                (HistoryKind::Recording, false, recording.file.as_ref().map(|file| file.size), words(recording.file.as_ref()).into_iter().collect())
            }
            EntryBody::Text(_) => (HistoryKind::Text, false, None, Vec::new()),
            EntryBody::Measure(measure) => (HistoryKind::Measure, false, None, vec![measure.copied.clone()]),
        },
    };
    search.push(row.title.clone());
    WindowItem { name: row.title.clone(), row, kind, favourite, day, bytes, search }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{RowFacts, window_item};
    use crate::app::module_history::{FeedItem, entry_of_measure};
    use crate::calendar::{CivilDate, WallTime};
    use crate::config::module_history::{
        EntryBody, EntryId, FileReference, HistoryEntry, Payload, Recording, Screenshot, Sound, TextRead,
    };
    use crate::config::{CaptureMode, CopyFormat, HexColour, RulerMode};
    use crate::locale::Catalog;
    use crate::ui::{HistoryKind, RowThumb};
    use std::path::PathBuf;

    // 2026-11-13T09:00:00Z.
    const NOON: i64 = 1_794_560_400;

    fn id(counter: u16) -> EntryId {
        EntryId::from_parts(NOON, 5, counter).expect("in range")
    }

    fn wall(instant: i64) -> Option<WallTime> {
        WallTime::from_wall_seconds(instant)
    }

    fn shot(counter: u16, file: Option<&str>, payload: Option<Payload>) -> FeedItem {
        let file = file.map(|path| FileReference { path: PathBuf::from(path), size: 612_000, written: 1, file_id: None, volume: None });
        let body = EntryBody::Screenshot(Screenshot { mode: CaptureMode::Region, width: 1920, height: 1080, file, payload, edited: None, thumb_rev: 0 });
        FeedItem::Entry(HistoryEntry { id: id(counter), created: NOON, body })
    }

    fn item(feed_item: &FeedItem, favourites: &[HexColour]) -> crate::ui::WindowItem {
        let catalog = Catalog::bundled("en").expect("bundled");
        let facts = RowFacts { catalog, format: CopyFormat::Hex, favourites, wall: &wall };
        window_item(feed_item, None, &facts)
    }

    #[test]
    fn a_screenshot_is_searched_by_its_name_and_path_sorted_by_its_file_and_dated_by_the_local_day() {
        let made = item(&shot(1, Some(r"C:\Pictures\invoice march.png"), None), &[]);
        assert_eq!((made.kind, made.bytes, made.favourite), (HistoryKind::Screenshot, Some(612_000), false));
        assert_eq!(made.day, Some(CivilDate { year: 2026, month: 11, day: 13 }));
        assert_eq!(made.name, "invoice march.png");
        assert!(made.search.iter().any(|words| words == r"C:\Pictures\invoice march.png"), "{:?}", made.search);
        assert_eq!(made.row.thumb, RowThumb::Loading, "a picture waits for its file to be checked");
        let clipboard = item(&shot(2, None, Some(Payload::Kept { bytes: 9_000 })), &[]);
        assert_eq!(clipboard.bytes, Some(9_000), "a clipboard-only image has its kept image's size");
        let gone = item(&shot(3, None, Some(Payload::Dropped)), &[]);
        assert_eq!(gone.bytes, None);
    }

    #[test]
    fn the_reader_is_asked_again_only_for_other_entries_than_it_was_last_asked_about() {
        let mut ask = super::WindowAsk::default();
        assert!(ask.needs_read(&[]), "the first look reads, even with nothing on screen");
        assert!(!ask.needs_read(&[]), "an answer that moved no row asks nothing new");
        assert!(ask.needs_read(&[id(1), id(2)]));
        assert!(!ask.needs_read(&[id(1), id(2)]));
        assert!(ask.needs_read(&[id(2)]), "a scroll that changes the rows does");
    }

    #[test]
    fn a_recording_a_colour_a_measure_and_text_each_say_what_the_filters_and_the_search_need() {
        let file = FileReference { path: PathBuf::from(r"C:\Videos\a.mp4"), size: 48_000_000, written: 1, file_id: None, volume: None };
        let body = EntryBody::Recording(Recording { file: Some(file), width: None, height: None, duration_ms: Some(42_000), sound: Sound::None, recovered: false });
        let recording = item(&FeedItem::Entry(HistoryEntry { id: id(4), created: NOON, body }), &[]);
        assert_eq!((recording.kind, recording.bytes), (HistoryKind::Recording, Some(48_000_000)));

        let orange = HexColour { red: 242, green: 140, blue: 40 };
        let colour = FeedItem::Colour { colour: orange, picked: NOON };
        let starred = item(&colour, &[orange]);
        assert_eq!((starred.kind, starred.favourite, starred.row.thumb), (HistoryKind::Colour, true, RowThumb::None));
        assert!(starred.search.iter().any(|words| words == "#F28C28"), "{:?}", starred.search);
        assert!(!item(&colour, &[]).favourite);

        let measure = item(&FeedItem::Entry(entry_of_measure(id(5), NOON, RulerMode::Box, (142, 68), "142 x 68")), &[]);
        assert_eq!(measure.kind, HistoryKind::Measure);
        assert!(measure.search.iter().any(|words| words == "142 x 68"));

        let body = EntryBody::Text(TextRead { characters: 118, lines: 3, text_kept: false });
        let text = item(&FeedItem::Entry(HistoryEntry { id: id(6), created: NOON, body }), &[]);
        assert_eq!((text.kind, text.bytes), (HistoryKind::Text, None));
        assert_eq!(text.search, ["Text from screen"], "the text is not kept, so only its name is searched");
    }
}
