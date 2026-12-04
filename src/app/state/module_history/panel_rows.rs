//! The rows of the History panel, worded: each of the latest entries of the
//! list as the panel shows it, from the entry, what became of its file and
//! the state of its thumbnail. A file that is not as it was captured says so
//! in words and a mark, and the actions that need it grey out; a file on a
//! share, never probed, stays usable. A row's key is a hash of the entry's id
//! (a colour's value and time), so a new entry above never moves the
//! selection to another one.

// -- Crate Imports --
use super::super::history_edit::edit_source;
use super::edit_lookup::recording_source;
use super::thumbs::ThumbShown;
use crate::app::module_history::{FeedItem, UNTIMED};
use crate::calendar::WallTime;
use crate::config::module_history::{EntryBody, FileReference, FileState, HistoryEntry, Payload, Recording, Screenshot};
use crate::config::{CopyFormat, HexColour, RulerMode};
use crate::locale::Catalog;
use crate::screen_tools::{Pixel, StampTime, file_stem};
use crate::ui::copy::{
    HISTORY_CHANGED, HISTORY_CHARACTERS, HISTORY_CLIPBOARD_ONLY, HISTORY_COLOUR, HISTORY_DRIVE_ABSENT, HISTORY_FACT_EDITED, HISTORY_LINES,
    HISTORY_MEASURE_MODE, HISTORY_MISSING, HISTORY_NETWORK, HISTORY_NOT_KEPT, HISTORY_TEXT_READ, SNAP_FILE_SCREENSHOT,
    SPAN_BOX, SPAN_LINE, SPAN_SPACING, clock_time,
};
use crate::ui::{DetailInk, DetailMark, HistoryRow, RowAct, RowAction, RowDetail, RowThumb, Well, colour_text};

/// What the words of a row depend on besides the entry.
pub(super) struct RowFacts<'a> {
    pub(super) catalog: &'a Catalog,
    pub(super) format: CopyFormat,
    pub(super) favourites: &'a [HexColour],
    /// The local wall time of an instant, in seconds since 1970 UTC.
    pub(super) wall: &'a dyn Fn(i64) -> Option<WallTime>,
}

/// What became of the file an entry points to, as a row says it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Look {
    Fine,
    Changed,
    Missing,
    Drive,
    Network,
    /// A clipboard-only image the cap dropped.
    NotKept,
}

impl Look {
    /// What a file in this state gives the row: whether its actions work.
    fn reachable(self) -> bool {
        matches!(self, Look::Fine | Look::Changed | Look::Network)
    }
}

/// The key the panel hands back for `item`.
pub(super) fn row_key(item: &FeedItem) -> u64 {
    let identity = match item {
        FeedItem::Entry(entry) => entry.id.to_string().to_ascii_lowercase(),
        FeedItem::Colour { colour, picked } => format!("colour {} {picked}", colour.canonical_text()),
    };
    identity.bytes().fold(0xcbf2_9ce4_8422_2325, |hash, byte| (hash ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01b3))
}

/// How a thumbnail's state draws in a row.
pub(super) fn row_thumb(shown: ThumbShown) -> RowThumb {
    match shown {
        ThumbShown::Image(key) => RowThumb::Image(key),
        ThumbShown::Loading => RowThumb::Loading,
        ThumbShown::Placeholder => RowThumb::None,
    }
}

/// The entry of `item` that has a picture to show: a screenshot or a
/// recording.
pub(super) fn picture_entry(item: &FeedItem) -> Option<&HistoryEntry> {
    match item {
        FeedItem::Entry(entry) if matches!(entry.body, EntryBody::Screenshot(_) | EntryBody::Recording(_)) => Some(entry),
        _ => None,
    }
}

/// The row for `item`, its file in `state` (`None` before it was checked),
/// its picture drawing as `thumb`.
pub(super) fn history_row(item: &FeedItem, state: Option<&FileState>, thumb: RowThumb, facts: &RowFacts<'_>) -> HistoryRow {
    let key = row_key(item);
    match item {
        FeedItem::Colour { colour, picked } => colour_row(key, *colour, *picked, facts),
        FeedItem::Entry(entry) => match &entry.body {
            EntryBody::Screenshot(shot) => screenshot_row(key, entry, shot, state, thumb, facts),
            EntryBody::Recording(recording) => recording_row(key, entry, recording, state, thumb, facts),
            EntryBody::Text(text) => {
                let counts = [
                    facts.catalog.count(HISTORY_LINES, text.lines as usize, []),
                    facts.catalog.count(HISTORY_CHARACTERS, text.characters as usize, []),
                    time_text(facts, entry.created),
                ];
                let detail = RowDetail::plain(joined(counts));
                let mut made = row(key, Well::Letters, facts.catalog.text(HISTORY_TEXT_READ).to_owned(), detail);
                if text.text_kept {
                    made.actions = vec![RowAction { act: RowAct::Copy, enabled: true }];
                    made.primary = made.actions.first().copied();
                }
                made
            }
            EntryBody::Measure(measure) => {
                let words = [measure_mode_text(measure.mode, facts), time_text(facts, entry.created)];
                let mut made = row(key, Well::Ruler, measure.copied.clone(), RowDetail::plain(joined(words)));
                made.actions = vec![RowAction { act: RowAct::Copy, enabled: true }];
                made.primary = made.actions.first().copied();
                made
            }
        },
    }
}

/// `row` as the panel shows it: with no menu there, the Open a still keeps
/// for the menu takes the first slot among its icons.
pub(super) fn panel_row(mut row: HistoryRow) -> HistoryRow {
    if let Some(open) = row.open.take() {
        row.actions.insert(0, open);
    }
    row
}

/// A measure's mode as its row and the window's sheet word it: "Box, px".
pub(super) fn measure_mode_text(mode: RulerMode, facts: &RowFacts<'_>) -> String {
    let name = facts.catalog.text(match mode {
        RulerMode::Spacing => SPAN_SPACING,
        RulerMode::Line => SPAN_LINE,
        RulerMode::Box => SPAN_BOX,
    });
    facts.catalog.fill(HISTORY_MEASURE_MODE, [name])
}

/// A row with no thumbnail, no actions and no main act.
fn row(key: u64, well: Well, title: String, detail: RowDetail) -> HistoryRow {
    HistoryRow {
        key,
        well,
        thumb: RowThumb::None,
        length: None,
        title,
        dimmed: false,
        detail,
        actions: Vec::new(),
        primary: None,
        open: None,
    }
}

fn colour_row(key: u64, colour: HexColour, picked: i64, facts: &RowFacts<'_>) -> HistoryRow {
    let pixel = Pixel { red: colour.red, green: colour.green, blue: colour.blue };
    let when = if picked == UNTIMED { String::new() } else { time_text(facts, picked) };
    let words = [facts.catalog.text(HISTORY_COLOUR).to_owned(), when];
    let mut made = row(key, Well::Colour(colour.red, colour.green, colour.blue), colour_text(facts.format, pixel), RowDetail::plain(joined(words)));
    let starred = facts.favourites.contains(&colour);
    made.actions = vec![RowAction { act: RowAct::Copy, enabled: true }, RowAction { act: RowAct::Star { on: starred }, enabled: true }];
    made.primary = made.actions.first().copied();
    made
}

fn screenshot_row(key: u64, entry: &HistoryEntry, shot: &Screenshot, state: Option<&FileState>, thumb: RowThumb, facts: &RowFacts<'_>) -> HistoryRow {
    let kept = matches!(shot.payload, Some(Payload::Kept { .. }));
    let look = match &shot.file {
        Some(_) => look_of(state),
        None if kept => Look::Fine,
        None => Look::NotKept,
    };
    let title = match &shot.file {
        Some(file) => file_name(file),
        None => clipboard_title(entry.created, facts),
    };
    let size = format!("{} x {}", shot.width, shot.height);
    let clip = shot.file.is_none().then(|| facts.catalog.text(HISTORY_CLIPBOARD_ONLY).to_owned());
    let edited = shot.edited.map(|_| facts.catalog.text(HISTORY_FACT_EDITED).to_owned());
    let normal = joined(clip.into_iter().chain(edited).chain([size, time_text(facts, entry.created)]));
    let enabled = look.reachable();
    let mut made = row(key, Well::Picture, title, detail_of(look, normal, entry.created, facts));
    made.thumb = thumb;
    made.dimmed = look == Look::Missing;
    made.actions = vec![RowAction { act: RowAct::CopyImage, enabled }];
    // A still leads with Edit, which a file on a share, never probed, does not allow.
    made.primary = Some(RowAction { act: RowAct::Edit, enabled: edit_source(shot, state).is_some() });
    if shot.file.is_some() {
        made.actions.push(RowAction { act: RowAct::ShowInFolder, enabled });
        made.open = Some(RowAction { act: RowAct::Open, enabled });
    }
    made
}

fn recording_row(key: u64, entry: &HistoryEntry, recording: &Recording, state: Option<&FileState>, thumb: RowThumb, facts: &RowFacts<'_>) -> HistoryRow {
    let look = if recording.file.is_some() { look_of(state) } else { Look::Missing };
    let length = recording.duration_ms.map(length_text);
    let title = match &recording.file {
        Some(file) => file_name(file),
        None => file_stem("", stamp_of(facts.wall, entry.created)),
    };
    let normal = joined(length.iter().cloned().chain([time_text(facts, entry.created)]));
    let enabled = look.reachable();
    let mut made = row(key, Well::Video, title, detail_of(look, normal, entry.created, facts));
    made.thumb = thumb;
    made.length = length;
    made.dimmed = look == Look::Missing;
    // Open still leads a recording; Edit comes after it, for a file that can be read.
    let edit = RowAction { act: RowAct::Edit, enabled: recording_source(recording, state).is_some() };
    made.actions = vec![edit, RowAction { act: RowAct::CopyFile, enabled }, RowAction { act: RowAct::ShowInFolder, enabled }];
    made.primary = Some(RowAction { act: RowAct::Open, enabled });
    made
}

fn look_of(state: Option<&FileState>) -> Look {
    match state {
        Some(FileState::Missing) => Look::Missing,
        Some(FileState::DriveAbsent) => Look::Drive,
        Some(FileState::NotChecked) => Look::Network,
        Some(FileState::Changed { .. }) => Look::Changed,
        Some(FileState::Present | FileState::Moved(_)) | None => Look::Fine,
    }
}

/// A row's second line for a file in `look`; `normal` when nothing is amiss.
fn detail_of(look: Look, normal: String, created: i64, facts: &RowFacts<'_>) -> RowDetail {
    let catalog = facts.catalog;
    let with_time = |words: &str| joined([words.to_owned(), time_text(facts, created)]);
    match look {
        Look::Fine => RowDetail::plain(normal),
        Look::Changed => RowDetail::plain(with_time(catalog.text(HISTORY_CHANGED))),
        Look::Missing => RowDetail {
            mark: Some(DetailMark::Warning),
            ink: DetailInk::Critical,
            text: catalog.text(HISTORY_MISSING).to_owned(),
        },
        Look::Drive => RowDetail {
            mark: Some(DetailMark::Warning),
            ink: DetailInk::Tertiary,
            text: catalog.text(HISTORY_DRIVE_ABSENT).to_owned(),
        },
        Look::Network => RowDetail::plain(catalog.text(HISTORY_NETWORK).to_owned()),
        Look::NotKept => RowDetail {
            mark: Some(DetailMark::Clipboard),
            ink: DetailInk::Secondary,
            text: with_time(catalog.text(HISTORY_NOT_KEPT)),
        },
    }
}

/// The file's name, as the row's first line.
fn file_name(file: &FileReference) -> String {
    file.path.file_name().map_or_else(|| file.path.to_string_lossy().into_owned(), |name| name.to_string_lossy().into_owned())
}

/// The name a clipboard-only screenshot would have been saved under.
fn clipboard_title(created: i64, facts: &RowFacts<'_>) -> String {
    file_stem(facts.catalog.text(SNAP_FILE_SCREENSHOT), stamp_of(facts.wall, created))
}

fn stamp_of(wall: &dyn Fn(i64) -> Option<WallTime>, instant: i64) -> StampTime {
    wall(instant).map_or(StampTime { year: 1970, month: 1, day: 1, hour: 0, minute: 0, second: 0 }, |wall| StampTime {
        year: u16::try_from(wall.date.year).unwrap_or(1970),
        month: wall.date.month,
        day: wall.date.day,
        hour: wall.hour() as u8,
        minute: wall.minute() as u8,
        second: (wall.second % 60) as u8,
    })
}

/// The local time of day of `instant` as the bar writes one; nothing when
/// the instant has no local time.
fn time_text(facts: &RowFacts<'_>, instant: i64) -> String {
    (facts.wall)(instant).map_or_else(String::new, |wall| clock_time((wall.hour() as u8, wall.minute() as u8)))
}

/// A recording's length: minutes and seconds, with hours from one.
fn length_text(milliseconds: u64) -> String {
    let seconds = milliseconds / 1000;
    let (hours, minutes, seconds) = (seconds / 3600, seconds / 60 % 60, seconds % 60);
    if hours > 0 { format!("{hours}:{minutes:02}:{seconds:02}") } else { format!("{minutes}:{seconds:02}") }
}

/// The parts that are not empty, joined by a spaced hyphen.
fn joined(parts: impl IntoIterator<Item = String>) -> String {
    parts.into_iter().filter(|part| !part.is_empty()).collect::<Vec<_>>().join(" - ")
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{Look, RowFacts, history_row, joined, length_text, look_of, row_key};
    use crate::app::module_history::{FeedItem, entry_of_measure};
    use crate::calendar::WallTime;
    use crate::config::module_history::{
        EntryBody, EntryId, FileReference, FileState, HistoryEntry, Payload, Recording, Screenshot, Sound, TextRead,
    };
    use crate::config::{CaptureMode, CopyFormat, HexColour, RulerMode};
    use crate::locale::Catalog;
    use crate::ui::{DetailInk, DetailMark, RowAct, RowThumb, Well};
    use std::path::PathBuf;

    // 2026-11-13T09:00:00Z.
    const NOON: i64 = 1_794_560_400;

    fn id(counter: u16) -> EntryId {
        EntryId::from_parts(NOON, 5, counter).expect("in range")
    }

    fn file(path: &str) -> FileReference {
        FileReference { path: PathBuf::from(path), size: 100, written: 1, file_id: None, volume: None }
    }

    fn shot(counter: u16, file: Option<FileReference>, payload: Option<Payload>) -> FeedItem {
        let body = EntryBody::Screenshot(Screenshot { mode: CaptureMode::Region, width: 1920, height: 1080, file, payload, edited: None, thumb_rev: 0 });
        FeedItem::Entry(HistoryEntry { id: id(counter), created: NOON, body })
    }

    fn recording(counter: u16, file: Option<FileReference>, duration_ms: Option<u64>) -> FeedItem {
        let body = EntryBody::Recording(Recording { file, width: None, height: None, duration_ms, sound: Sound::None, recovered: false, edited: None, thumb_rev: 0 });
        FeedItem::Entry(HistoryEntry { id: id(counter), created: NOON, body })
    }

    /// 14:52 on the day, whatever the instant.
    fn wall(_: i64) -> Option<WallTime> {
        WallTime::from_wall_seconds(1_794_560_400 - 1_794_560_400 % 86_400 + 14 * 3600 + 52 * 60)
    }

    fn row_in(item: &FeedItem, state: Option<&FileState>, tag: &str) -> crate::ui::HistoryRow {
        let catalog = Catalog::bundled(tag).expect("bundled");
        let facts = RowFacts { catalog, format: CopyFormat::Hex, favourites: &[], wall: &wall };
        history_row(item, state, RowThumb::Loading, &facts)
    }

    #[test]
    fn a_present_screenshot_names_its_file_its_size_and_time_and_offers_copy_and_the_folder() {
        let item = shot(1, Some(file(r"C:\Users\a\Pictures\Screenshot 2026-11-13 145204.png")), None);
        let made = row_in(&item, Some(&FileState::Present), "en");
        assert_eq!((made.title.as_str(), made.detail.text.as_str()), ("Screenshot 2026-11-13 145204.png", "1920 x 1080 - 14:52"));
        assert_eq!(made.well, Well::Picture);
        let acts: Vec<(RowAct, bool)> = made.actions.iter().map(|action| (action.act, action.enabled)).collect();
        assert_eq!(acts, [(RowAct::CopyImage, true), (RowAct::ShowInFolder, true)]);
        assert_eq!(made.primary.map(|primary| primary.act), Some(RowAct::Edit), "a still leads with Edit");
        assert_eq!(made.open.map(|open| (open.act, open.enabled)), Some((RowAct::Open, true)), "Open is kept for the menu");
        let recorded = row_in(&recording(4, Some(file(r"C:\v.mp4")), None), Some(&FileState::Present), "en");
        assert_eq!((recorded.primary.map(|primary| primary.act), recorded.open), (Some(RowAct::Open), None), "a recording keeps Open");
    }

    #[test]
    fn the_panel_has_no_menu_so_open_takes_the_first_icon_slot_of_a_still() {
        let item = shot(1, Some(file(r"C:\a.png")), None);
        let row = super::panel_row(row_in(&item, Some(&FileState::Present), "en"));
        let acts: Vec<RowAct> = row.actions.iter().map(|action| action.act).collect();
        assert_eq!((acts, row.primary.map(|primary| primary.act), row.open), (vec![RowAct::Open, RowAct::CopyImage, RowAct::ShowInFolder], Some(RowAct::Edit), None));
    }

    #[test]
    fn an_edited_still_says_so_before_its_pixels() {
        let body = EntryBody::Screenshot(Screenshot { mode: CaptureMode::Region, width: 1920, height: 1080, file: Some(file(r"C:\a.png")), payload: None, edited: Some(NOON + 60), thumb_rev: 1 });
        let item = FeedItem::Entry(HistoryEntry { id: id(1), created: NOON, body });
        assert_eq!(row_in(&item, Some(&FileState::Present), "en").detail.text, "Edited - 1920 x 1080 - 14:52");
    }

    #[test]
    fn each_file_state_says_what_it_is_in_words_and_greys_the_actions_that_need_the_file() {
        let item = shot(1, Some(file(r"C:\a.png")), None);
        for (state, words, mark, ink, usable) in [
            (FileState::Missing, "File not found", Some(DetailMark::Warning), DetailInk::Critical, false),
            (FileState::DriveAbsent, "Drive not connected", Some(DetailMark::Warning), DetailInk::Tertiary, false),
            (FileState::NotChecked, "On the network - not checked", None, DetailInk::Secondary, true),
            (FileState::Changed { now_at: None }, "Changed since capture - 14:52", None, DetailInk::Secondary, true),
            (FileState::Moved(PathBuf::from(r"D:\b.png")), "1920 x 1080 - 14:52", None, DetailInk::Secondary, true),
        ] {
            let made = row_in(&item, Some(&state), "en");
            assert_eq!((made.detail.text.as_str(), made.detail.mark, made.detail.ink), (words, mark, ink), "{state:?}");
            // A file on a share, never probed, opens and copies but is not edited.
            let editable = usable && !matches!(state, FileState::NotChecked);
            assert!(made.actions.iter().all(|action| action.enabled == usable) && made.open.is_some_and(|open| open.enabled == usable), "{state:?}");
            assert!(made.primary.is_some_and(|main| main.act == RowAct::Edit && main.enabled == editable), "{state:?}");
        }
        let gone = row_in(&item, Some(&FileState::Missing), "en");
        assert!(gone.dimmed, "a missing file's name goes quiet");
        assert!(!row_in(&item, None, "en").dimmed && row_in(&item, None, "en").primary.is_some_and(|main| main.enabled), "unchecked: usable");
    }

    #[test]
    fn a_clipboard_only_screenshot_is_named_by_its_time_copies_only_and_says_when_the_cap_dropped_it() {
        let kept = row_in(&shot(2, None, Some(Payload::Kept { bytes: 10 })), None, "en");
        assert_eq!(kept.title, "Screenshot 2026-11-13 145200");
        assert_eq!(kept.detail.text, "Clipboard only - 1920 x 1080 - 14:52");
        assert_eq!(kept.actions.iter().map(|action| action.act).collect::<Vec<_>>(), [RowAct::CopyImage]);
        assert_eq!(kept.primary.map(|main| (main.act, main.enabled)), Some((RowAct::Edit, true)), "the kept image is edited; no file to open");
        assert!(kept.open.is_none());
        let dropped = row_in(&shot(3, None, Some(Payload::Dropped)), None, "en");
        assert_eq!((dropped.detail.text.as_str(), dropped.detail.mark), ("Image no longer kept - 14:52", Some(DetailMark::Clipboard)));
        assert!(dropped.actions.iter().all(|action| !action.enabled));
        assert_eq!(dropped.primary.map(|main| (main.act, main.enabled)), Some((RowAct::Edit, false)), "Edit is offered dimmed");
        let in_french = row_in(&shot(3, None, Some(Payload::Dropped)), None, "fr");
        assert_eq!(in_french.detail.text, "Image non conserv\u{e9}e - 14:52");
    }

    #[test]
    fn a_recording_shows_its_length_copies_its_file_and_opens() {
        let item = recording(4, Some(file(r"C:\Videos\Screen Recording.mp4")), Some(42_000));
        let made = row_in(&item, Some(&FileState::Present), "en");
        assert_eq!((made.detail.text.as_str(), made.length.as_deref()), ("0:42 - 14:52", Some("0:42")));
        let acts: Vec<RowAct> = made.actions.iter().map(|action| action.act).collect();
        assert_eq!((made.well, acts), (Well::Video, vec![RowAct::Edit, RowAct::CopyFile, RowAct::ShowInFolder]));
        assert_eq!(made.primary.map(|primary| primary.act), Some(RowAct::Open), "Open still leads");
        let gone = row_in(&item, Some(&FileState::Missing), "en");
        assert_eq!(gone.actions.iter().find(|action| action.act == RowAct::Edit).map(|action| action.enabled), Some(false), "no file, no Edit");
        let on_a_share = row_in(&item, Some(&FileState::NotChecked), "en");
        let edit = |row: &crate::ui::HistoryRow| row.actions.iter().find(|action| action.act == RowAct::Edit).map(|action| action.enabled);
        assert_eq!((edit(&on_a_share), on_a_share.primary.map(|open| open.enabled)), (Some(false), Some(true)), "a share opens but is not edited");
        let recovered = row_in(&recording(5, Some(file(r"C:\v.mp4")), None), Some(&FileState::Present), "en");
        assert_eq!(recovered.detail.text, "14:52", "no length known");
        assert_eq!(length_text(3_725_000), "1:02:05");
        assert_eq!(length_text(0), "0:00");
    }

    #[test]
    fn text_has_counts_and_no_action_a_colour_copies_and_stars_and_a_measure_copies() {
        let text = FeedItem::Entry(HistoryEntry { id: id(6), created: NOON, body: EntryBody::Text(TextRead { characters: 118, lines: 3, text_kept: false, too_long: false }) });
        let made = row_in(&text, None, "en");
        assert_eq!((made.title.as_str(), made.detail.text.as_str()), ("Text from screen", "3 lines - 118 characters - 14:52"));
        assert!(made.actions.is_empty() && made.primary.is_none(), "the text is not kept: nothing to do");
        let kept = FeedItem::Entry(HistoryEntry { id: id(9), created: NOON, body: EntryBody::Text(TextRead { characters: 118, lines: 3, text_kept: true, too_long: false }) });
        let copies = row_in(&kept, None, "en");
        assert_eq!(copies.actions.iter().map(|action| action.act).collect::<Vec<_>>(), [RowAct::Copy], "kept text can be copied back");
        assert_eq!(copies.primary.map(|main| main.act), Some(RowAct::Copy));
        let one = FeedItem::Entry(HistoryEntry { id: id(7), created: NOON, body: EntryBody::Text(TextRead { characters: 1, lines: 1, text_kept: false, too_long: false }) });
        assert_eq!(row_in(&one, None, "en").detail.text, "1 line - 1 character - 14:52");
        assert_eq!(row_in(&one, None, "fr").detail.text, "1\u{a0}ligne - 1\u{a0}caract\u{e8}re - 14:52");

        let orange = HexColour { red: 242, green: 140, blue: 40 };
        let catalog = Catalog::bundled("en").expect("bundled");
        let favourites = [orange];
        let facts = RowFacts { catalog, format: CopyFormat::Hex, favourites: &favourites, wall: &wall };
        let colour = history_row(&FeedItem::Colour { colour: orange, picked: NOON }, None, RowThumb::None, &facts);
        assert_eq!((colour.title.as_str(), colour.detail.text.as_str(), colour.well), ("#F28C28", "Colour - 14:52", Well::Colour(242, 140, 40)));
        let acts: Vec<RowAct> = colour.actions.iter().map(|action| action.act).collect();
        assert_eq!(acts, [RowAct::Copy, RowAct::Star { on: true }], "a starred colour shows its star filled");

        let measure = FeedItem::Entry(entry_of_measure(id(8), NOON, RulerMode::Box, (142, 68), "142 x 68"));
        let made = row_in(&measure, None, "en");
        assert_eq!((made.title.as_str(), made.detail.text.as_str()), ("142 x 68", "Box, px - 14:52"));
        assert_eq!(made.primary.map(|main| main.act), Some(RowAct::Copy));
    }

    #[test]
    fn a_row_keeps_its_key_when_the_list_grows_above_it_and_colours_never_meet_entries() {
        let first = shot(1, None, Some(Payload::Kept { bytes: 1 }));
        let again = shot(1, None, Some(Payload::Kept { bytes: 1 }));
        assert_eq!(row_key(&first), row_key(&again));
        assert_ne!(row_key(&first), row_key(&shot(2, None, Some(Payload::Kept { bytes: 1 }))));
        let orange = HexColour { red: 242, green: 140, blue: 40 };
        assert_ne!(row_key(&FeedItem::Colour { colour: orange, picked: NOON }), row_key(&FeedItem::Colour { colour: orange, picked: NOON + 1 }));
        assert_eq!(look_of(None), Look::Fine);
        assert_eq!(joined(["a".to_owned(), String::new(), "b".to_owned()]), "a - b");
    }
}
