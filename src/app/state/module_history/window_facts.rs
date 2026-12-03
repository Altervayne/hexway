//! What the history window says of an entry beyond its row: the strip over a
//! grid cell's well when its file is not as it was captured, the hour and
//! minute it was made at, and the lines of the detail sheet (its kind, when it
//! was made, its pixels, its length, its size and where it is, as the entry's
//! kind has them). A file that moved shows the place it is at now.

// -- Std Imports --
use std::path::PathBuf;

// -- Crate Imports --
use super::panel_rows::{RowFacts, measure_mode_text};
use crate::app::module_history::FeedItem;
use crate::config::module_history::{EntryBody, FileReference, FileState, Payload};
use crate::ui::copy::{HISTORY_CLIPBOARD_ONLY, HISTORY_KIND_RECORDING, HISTORY_KIND_SCREENSHOT, HISTORY_TEXT_KEPT};
use crate::ui::{Fact, FactLabel, HistoryRow, Strip, file_size_words};

/// What the strip over `item`'s cell says of its file in `state` (`None`
/// before it was checked), when it says anything.
pub(super) fn strip_of(item: &FeedItem, state: Option<&FileState>) -> Option<Strip> {
    let FeedItem::Entry(entry) = item else {
        return None;
    };
    let of_state = || match state {
        Some(FileState::Missing) => Some(Strip::Missing),
        Some(FileState::DriveAbsent) => Some(Strip::DriveAbsent),
        Some(FileState::NotChecked) => Some(Strip::Network),
        Some(FileState::Changed { .. }) => Some(Strip::Changed),
        Some(FileState::Present | FileState::Moved(_)) | None => None,
    };
    match &entry.body {
        EntryBody::Screenshot(shot) => match (&shot.file, shot.payload) {
            (Some(_), _) => of_state(),
            (None, Some(Payload::Kept { .. })) => None,
            (None, _) => Some(Strip::NotKept),
        },
        EntryBody::Recording(recording) if recording.file.is_some() => of_state(),
        EntryBody::Recording(_) => Some(Strip::Missing),
        EntryBody::Text(_) | EntryBody::Measure(_) => None,
    }
}

/// The local hour and minute `instant` falls at.
pub(super) fn time_of(instant: i64, facts: &RowFacts<'_>) -> Option<(u8, u8)> {
    (facts.wall)(instant).map(|wall| (wall.hour() as u8, wall.minute() as u8))
}

/// The lines of the detail sheet of `item`, whose row is `row` and whose file
/// is in `state`. A colour has no sheet, so none.
pub(super) fn sheet_facts(item: &FeedItem, row: &HistoryRow, state: Option<&FileState>, facts: &RowFacts<'_>) -> Vec<Fact> {
    let FeedItem::Entry(entry) = item else {
        return Vec::new();
    };
    let catalog = facts.catalog;
    let text_row = |label, words: String| Fact::Row(label, words);
    match &entry.body {
        EntryBody::Screenshot(shot) => {
            let kind = if shot.file.is_some() { HISTORY_KIND_SCREENSHOT } else { HISTORY_CLIPBOARD_ONLY };
            let size = shot.file.as_ref().map(|file| file.size).or_else(|| entry.kept_payload_bytes());
            let mut lines = vec![
                text_row(FactLabel::Kind, catalog.text(kind).to_owned()),
                Fact::Taken,
                text_row(FactLabel::Pixels, format!("{} x {}", shot.width, shot.height)),
            ];
            lines.extend(size.map(|bytes| text_row(FactLabel::Size, file_size_words(bytes, catalog))));
            lines.extend(shot.edited.map(|instant| Fact::Edited { day: (facts.wall)(instant).map(|wall| wall.date), at: time_of(instant, facts) }));
            lines.extend(location(shot.file.as_ref(), state).map(|place| text_row(FactLabel::Location, place)));
            lines
        }
        EntryBody::Recording(recording) => {
            let mut lines = vec![text_row(FactLabel::Kind, catalog.text(HISTORY_KIND_RECORDING).to_owned()), Fact::Taken];
            if let (Some(width), Some(height)) = (recording.width, recording.height) {
                lines.push(text_row(FactLabel::Pixels, format!("{width} x {height}")));
            }
            lines.extend(row.length.clone().map(|length| text_row(FactLabel::Length, length)));
            lines.extend(recording.file.as_ref().map(|file| text_row(FactLabel::Size, file_size_words(file.size, catalog))));
            lines.extend(location(recording.file.as_ref(), state).map(|place| text_row(FactLabel::Location, place)));
            lines
        }
        EntryBody::Text(text) => {
            let mut lines = vec![
                text_row(FactLabel::Lines, text.lines.to_string()),
                text_row(FactLabel::Characters, text.characters.to_string()),
                Fact::Taken,
            ];
            lines.push(match (text.text_kept, text.too_long) {
                (true, _) => text_row(FactLabel::Text, catalog.text(HISTORY_TEXT_KEPT).to_owned()),
                (false, true) => Fact::TextTooLong,
                (false, false) => Fact::TextNotKept,
            });
            lines
        }
        EntryBody::Measure(measure) => vec![text_row(FactLabel::Mode, measure_mode_text(measure.mode, facts)), Fact::Taken],
    }
}

/// Where the entry's file is, as the sheet writes it: where it moved to, or
/// where it was changed in place, else where it was captured.
fn location(file: Option<&FileReference>, state: Option<&FileState>) -> Option<String> {
    let file = file?;
    let place: PathBuf = match state {
        Some(FileState::Moved(path) | FileState::Changed { now_at: Some(path) }) => path.clone(),
        _ => file.path.clone(),
    };
    Some(place.to_string_lossy().into_owned())
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{sheet_facts, strip_of, time_of};
    use crate::app::module_history::{FeedItem, entry_of_measure};
    use crate::calendar::WallTime;
    use super::super::panel_rows::{RowFacts, history_row};
    use crate::config::module_history::{
        EntryBody, EntryId, FileReference, FileState, HistoryEntry, Payload, Recording, Screenshot, Sound, TextRead,
    };
    use crate::config::{CaptureMode, CopyFormat, RulerMode};
    use crate::locale::Catalog;
    use crate::ui::{Fact, FactLabel, RowThumb, Strip};
    use std::path::PathBuf;

    // 2026-11-13T09:00:00Z.
    const NOON: i64 = 1_794_560_400;

    fn id(counter: u16) -> EntryId {
        EntryId::from_parts(NOON, 5, counter).expect("in range")
    }

    fn wall(instant: i64) -> Option<WallTime> {
        WallTime::from_wall_seconds(instant)
    }

    fn file(path: &str) -> FileReference {
        FileReference { path: PathBuf::from(path), size: 612_000, written: 1, file_id: None, volume: None }
    }

    fn shot(file: Option<FileReference>, payload: Option<Payload>) -> FeedItem {
        let body = EntryBody::Screenshot(Screenshot { mode: CaptureMode::Region, width: 1920, height: 1080, file, payload, edited: None, thumb_rev: 0 });
        FeedItem::Entry(HistoryEntry { id: id(1), created: NOON, body })
    }

    fn recording(file: Option<FileReference>, size: Option<(u32, u32)>) -> FeedItem {
        let body = EntryBody::Recording(Recording {
            file,
            width: size.map(|size| size.0),
            height: size.map(|size| size.1),
            duration_ms: Some(42_000),
            sound: Sound::None,
            recovered: false,
            edited: None,
            thumb_rev: 0,
        });
        FeedItem::Entry(HistoryEntry { id: id(2), created: NOON, body })
    }

    fn lines(item: &FeedItem, state: Option<&FileState>) -> Vec<Fact> {
        let catalog = Catalog::bundled("en").expect("bundled");
        let facts = RowFacts { catalog, format: CopyFormat::Hex, favourites: &[], wall: &wall };
        let row = history_row(item, state, RowThumb::None, &facts);
        sheet_facts(item, &row, state, &facts)
    }

    fn row_of(label: FactLabel, value: &str) -> Fact {
        Fact::Row(label, value.to_owned())
    }

    #[test]
    fn a_strip_says_what_is_amiss_with_a_file_and_a_present_or_moved_one_has_none() {
        let saved = shot(Some(file(r"C:\a.png")), None);
        for (state, strip) in [
            (None, None),
            (Some(FileState::Present), None),
            (Some(FileState::Moved(PathBuf::from(r"D:\a.png"))), None),
            (Some(FileState::Missing), Some(Strip::Missing)),
            (Some(FileState::DriveAbsent), Some(Strip::DriveAbsent)),
            (Some(FileState::NotChecked), Some(Strip::Network)),
            (Some(FileState::Changed { now_at: None }), Some(Strip::Changed)),
        ] {
            assert_eq!(strip_of(&saved, state.as_ref()), strip, "{state:?}");
        }
        assert_eq!(strip_of(&shot(None, Some(Payload::Kept { bytes: 9 })), None), None, "a kept clipboard image is fine");
        assert_eq!(strip_of(&shot(None, Some(Payload::Dropped)), None), Some(Strip::NotKept));
        assert_eq!(strip_of(&recording(None, None), None), Some(Strip::Missing), "a recording with no file is gone");
        let measure = FeedItem::Entry(entry_of_measure(id(3), NOON, RulerMode::Box, (1, 1), "1 x 1"));
        assert_eq!(strip_of(&measure, Some(&FileState::Missing)), None, "only pictures have a strip");
    }

    #[test]
    fn a_screenshots_sheet_names_its_kind_pixels_size_and_where_it_moved_to() {
        let saved = shot(Some(file(r"C:\Pictures\a.png")), None);
        assert_eq!(
            lines(&saved, None),
            [
                row_of(FactLabel::Kind, "Screenshot"),
                Fact::Taken,
                row_of(FactLabel::Pixels, "1920 x 1080"),
                row_of(FactLabel::Size, "598 KB"),
                row_of(FactLabel::Location, r"C:\Pictures\a.png"),
            ]
        );
        let moved = lines(&saved, Some(&FileState::Moved(PathBuf::from(r"D:\Kept\a.png"))));
        assert_eq!(moved.last(), Some(&row_of(FactLabel::Location, r"D:\Kept\a.png")), "the sheet shows where it is now");
        let clipboard = lines(&shot(None, Some(Payload::Kept { bytes: 9_000 })), None);
        assert_eq!(clipboard[0], row_of(FactLabel::Kind, "Clipboard only"));
        assert!(clipboard.contains(&row_of(FactLabel::Size, "9 KB")), "a small image reads in kilobytes");
        let tiny = lines(&shot(None, Some(Payload::Kept { bytes: 9 })), None);
        assert!(tiny.contains(&row_of(FactLabel::Size, "1 KB")), "a started kilobyte counts");
        let big = shot(Some(FileReference { size: 5 << 20, ..file(r"C:\a.png") }), None);
        assert!(lines(&big, None).contains(&row_of(FactLabel::Size, "5 MB")), "a megabyte and over reads as the chip's");
        assert!(!clipboard.iter().any(|fact| matches!(fact, Fact::Row(FactLabel::Location, _))), "no file, no location");
    }

    #[test]
    fn an_edited_still_says_when_it_was_last_edited_between_its_size_and_its_place() {
        let body = EntryBody::Screenshot(Screenshot { mode: CaptureMode::Region, width: 1920, height: 1080, file: Some(file(r"C:\a.png")), payload: None, edited: Some(NOON + 3600), thumb_rev: 1 });
        let edited = FeedItem::Entry(HistoryEntry { id: id(1), created: NOON, body });
        let shown = lines(&edited, None);
        let at = shown.iter().position(|fact| matches!(fact, Fact::Edited { at: Some((10, 0)), day: Some(_) }));
        assert_eq!(at, Some(4), "after Type, Date, Pixels and Size: {shown:?}");
        assert!(matches!(shown[5], Fact::Row(FactLabel::Location, _)));
        assert!(!lines(&shot(Some(file(r"C:\a.png")), None), None).iter().any(|fact| matches!(fact, Fact::Edited { .. })), "an untouched still has none");
    }

    #[test]
    fn a_recordings_sheet_has_its_length_and_pixels_only_once_they_are_known() {
        let known = lines(&recording(Some(file(r"C:\v.mp4")), Some((1920, 1080))), None);
        let labels: Vec<_> = known.iter().map(|fact| match fact { Fact::Row(label, _) => Some(*label), _ => None }).collect();
        assert_eq!(
            labels,
            [Some(FactLabel::Kind), None, Some(FactLabel::Pixels), Some(FactLabel::Length), Some(FactLabel::Size), Some(FactLabel::Location)]
        );
        let unknown = lines(&recording(Some(file(r"C:\v.mp4")), None), None);
        assert!(!unknown.iter().any(|fact| matches!(fact, Fact::Row(FactLabel::Pixels, _))), "no frame read yet");
    }

    #[test]
    fn text_and_a_measure_say_their_counts_and_mode_and_a_colour_has_no_sheet() {
        let body = EntryBody::Text(TextRead { characters: 118, lines: 3, text_kept: false, too_long: false });
        let text = FeedItem::Entry(HistoryEntry { id: id(4), created: NOON, body });
        assert_eq!(
            lines(&text, None),
            [row_of(FactLabel::Lines, "3"), row_of(FactLabel::Characters, "118"), Fact::Taken, Fact::TextNotKept]
        );
        let kept = FeedItem::Entry(HistoryEntry { id: id(6), created: NOON, body: EntryBody::Text(TextRead { characters: 118, lines: 3, text_kept: true, too_long: false }) });
        assert_eq!(
            lines(&kept, None),
            [row_of(FactLabel::Lines, "3"), row_of(FactLabel::Characters, "118"), Fact::Taken, row_of(FactLabel::Text, "Kept")],
            "kept text says so, in place of the note under the preview"
        );
        let long = FeedItem::Entry(HistoryEntry { id: id(8), created: NOON, body: EntryBody::Text(TextRead { characters: 118, lines: 3, text_kept: false, too_long: true }) });
        assert_eq!(
            lines(&long, None).last(),
            Some(&Fact::TextTooLong),
            "a text past the cap has its own note, apart from the setting being off"
        );
        let measure = FeedItem::Entry(entry_of_measure(id(5), NOON, RulerMode::Box, (142, 68), "142 x 68"));
        assert_eq!(lines(&measure, None), [row_of(FactLabel::Mode, "Box, px"), Fact::Taken]);
        let colour = FeedItem::Colour { colour: crate::config::HexColour { red: 1, green: 2, blue: 3 }, picked: NOON };
        assert!(lines(&colour, None).is_empty());
    }

    #[test]
    fn the_time_is_the_local_hour_and_minute() {
        let catalog = Catalog::bundled("en").expect("bundled");
        let facts = RowFacts { catalog, format: CopyFormat::Hex, favourites: &[], wall: &wall };
        assert_eq!(time_of(NOON, &facts), Some((9, 0)));
        let nowhere = |_: i64| -> Option<WallTime> { None };
        let none = RowFacts { wall: &nowhere, ..facts };
        assert_eq!(time_of(NOON, &none), None);
    }
}
