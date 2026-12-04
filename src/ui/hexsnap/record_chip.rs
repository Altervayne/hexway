//! What Hexsnap's chip says once a recording ends, on the capture chip's
//! card and line: a saved video with its length and size and the actions
//! Open, Edit (after Open, which leads), Show in folder and Copy file; one
//! kept under its partial name, or discarded and not removed, with Show in
//! folder; a stop of its own that kept the file; a recording a crash cut
//! short, saved at the next start, with Show in folder; or a line for a
//! discard, a recording that never started and why, a file still being
//! saved, and a file not copied. A recording's length and size are worded
//! here for the control bar too.

// -- Std Imports --
use std::time::Duration;

// -- Crate Imports --
use super::capture_chip::{ChipAction, ChipFace, NoteMark};
use crate::locale::Catalog;
use crate::ui::copy::{
    RECORD_CANCELLED_SCREENS, RECORD_CHROME_LOST, RECORD_COPY_FILE, RECORD_DISCARDED, RECORD_DISK_FULL,
    RECORD_FILE_NOT_COPIED, RECORD_GIGABYTES, RECORD_INTERRUPTED, RECORD_KEPT_AS, RECORD_LENGTH_SIZE, RECORD_MEGABYTES, RECORD_NO_CHROME,
    RECORD_NO_ENCODER, RECORD_NO_FOLDER, RECORD_NO_SPACE, RECORD_NOT_DISCARDED, RECORD_NOT_SAVED, RECORD_NOT_STARTED,
    RECORD_NOTHING, RECORD_SAVED, RECORD_SCREENS_CHANGED, RECORD_STILL_SAVING, RECORD_STOPPED, RECORD_TOO_SMALL,
    RECORD_WITHOUT_EITHER, RECORD_WITHOUT_MICROPHONE, RECORD_WITHOUT_SOUND, SNAP_EDIT, SNAP_OPEN, SNAP_SHOW_IN_FOLDER,
};
use crate::ui::copy::{HISTORY, HISTORY_SIZE_KILOBYTES};
use crate::screen_tools::Tracks;

const MEGABYTE: u64 = 1 << 20;
const GIGABYTE: u64 = 1 << 30;

/// Why a saved recording stopped.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SavedAfter {
    /// Stop, the hotkey or the Snip item.
    Asked,
    /// The room on its drive ran low.
    LowSpace,
    /// The recorded screen changed or went.
    ScreensChanged,
    /// A step failed while it recorded.
    Fault,
    /// Its border or bar was lost while it recorded.
    ChromeLost,
}

/// How a recording ended, for the chip.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RecordEnd {
    /// Saved, `length` long, `bytes` on disk when read; `sound_lost` the
    /// sources asked for that could not be recorded, `sound` those the
    /// file holds.
    Saved { length: Duration, bytes: Option<u64>, after: SavedAfter, sound_lost: Tracks, sound: Tracks },
    /// Not finished; `kept` names the partial file left in place.
    NotSaved { kept: Option<String> },
    Discarded,
    /// Discarded, but its file could not be removed; `kept` names it.
    NotDiscarded { kept: Option<String> },
    /// Asked to stop, and its file still being finished.
    StillSaving,
    /// Stopped before its first frame.
    Nothing,
    NoFolder,
    NoSpace,
    NoEncoder,
    TooSmall,
    NotStarted,
    /// Its border or bar could not be shown.
    NoChrome,
    /// The screens changed during the countdown.
    CancelledScreens,
    FileNotCopied,
    /// A recording a crash cut short, saved at the next start under `file`.
    Interrupted { file: String },
}

/// A recording's length as the control bar's clock shows it: minutes and
/// seconds on two digits each, with the hours in front past an hour.
pub fn length_words(length: Duration) -> String {
    let seconds = length.as_secs();
    let (hours, minutes, seconds) = (seconds / 3600, seconds / 60 % 60, seconds % 60);
    if hours > 0 { format!("{hours}:{minutes:02}:{seconds:02}") } else { format!("{minutes:02}:{seconds:02}") }
}

/// A recording's length as the chip says it: the minutes without a leading
/// zero.
fn chip_length(length: Duration) -> String {
    let words = length_words(length);
    match words.strip_prefix('0') {
        Some(rest) if words.len() == 5 => rest.to_owned(),
        _ => words,
    }
}

/// A size on disk in the catalog's units: whole megabytes, gigabytes to a
/// tenth from one gigabyte.
pub fn size_words(bytes: u64, catalog: &Catalog) -> String {
    if bytes >= GIGABYTE {
        let tenths = format!("{:.1}", bytes as f64 / GIGABYTE as f64);
        return catalog.fill(RECORD_GIGABYTES, [&catalog.decimal_text(&tenths)]);
    }
    catalog.fill(RECORD_MEGABYTES, [&(bytes.div_ceil(MEGABYTE)).to_string()])
}

/// A size as the history says it: whole kilobytes under a megabyte (a
/// started kilobyte counts, so 9 bytes read "1 KB"), else `size_words`.
pub fn file_size_words(bytes: u64, catalog: &Catalog) -> String {
    if bytes >= MEGABYTE {
        return size_words(bytes, catalog);
    }
    catalog.fill(HISTORY_SIZE_KILOBYTES, [&bytes.div_ceil(1024).to_string()])
}

/// The chip's face for `end`.
pub fn record_chip_face(end: &RecordEnd, catalog: &Catalog) -> ChipFace {
    let line = |key| ChipFace::Line { mark: NoteMark::None, text: catalog.text(key).to_owned(), action: None };
    let action = |action: ChipAction, key| (action, catalog.text(key).to_owned());
    match end {
        RecordEnd::Saved { length, bytes, after, sound_lost, .. } => {
            let title = match after {
                SavedAfter::Asked => RECORD_SAVED,
                SavedAfter::LowSpace => RECORD_DISK_FULL,
                SavedAfter::ScreensChanged => RECORD_SCREENS_CHANGED,
                SavedAfter::Fault => RECORD_STOPPED,
                SavedAfter::ChromeLost => RECORD_CHROME_LOST,
            };
            let length = chip_length(*length);
            let detail = match bytes {
                Some(bytes) => catalog.fill(RECORD_LENGTH_SIZE, [&length, &size_words(*bytes, catalog)]),
                None => length,
            };
            let detail = match (sound_lost.system_sound, sound_lost.microphone) {
                (true, true) => catalog.fill(RECORD_WITHOUT_EITHER, [&detail]),
                (true, false) => catalog.fill(RECORD_WITHOUT_SOUND, [&detail]),
                (false, true) => catalog.fill(RECORD_WITHOUT_MICROPHONE, [&detail]),
                (false, false) => detail,
            };
            // Open leads; Edit comes after it.
            let actions = vec![
                action(ChipAction::Open, SNAP_OPEN),
                action(ChipAction::Edit, SNAP_EDIT),
                action(ChipAction::ShowInFolder, SNAP_SHOW_IN_FOLDER),
                action(ChipAction::CopyFile, RECORD_COPY_FILE),
                action(ChipAction::History, HISTORY),
            ];
            ChipFace::Card { thumbnail: None, title: catalog.text(title).to_owned(), detail, actions }
        }
        RecordEnd::NotSaved { kept: Some(file) } | RecordEnd::NotDiscarded { kept: Some(file) } => ChipFace::Card {
            thumbnail: None,
            title: catalog.text(if matches!(end, RecordEnd::NotSaved { .. }) { RECORD_NOT_SAVED } else { RECORD_NOT_DISCARDED }).to_owned(),
            detail: catalog.fill(RECORD_KEPT_AS, [file]),
            actions: vec![action(ChipAction::ShowInFolder, SNAP_SHOW_IN_FOLDER), action(ChipAction::History, HISTORY)],
        },
        RecordEnd::Interrupted { file } => ChipFace::Card {
            thumbnail: None,
            title: catalog.text(RECORD_INTERRUPTED).to_owned(),
            detail: file.clone(),
            actions: vec![action(ChipAction::ShowInFolder, SNAP_SHOW_IN_FOLDER), action(ChipAction::History, HISTORY)],
        },
        RecordEnd::NotSaved { kept: None } => line(RECORD_NOT_SAVED),
        RecordEnd::NotDiscarded { kept: None } => line(RECORD_NOT_DISCARDED),
        RecordEnd::Discarded => line(RECORD_DISCARDED),
        RecordEnd::StillSaving => line(RECORD_STILL_SAVING),
        RecordEnd::Nothing => line(RECORD_NOTHING),
        RecordEnd::NoFolder => line(RECORD_NO_FOLDER),
        RecordEnd::NoSpace => line(RECORD_NO_SPACE),
        RecordEnd::NoEncoder => line(RECORD_NO_ENCODER),
        RecordEnd::TooSmall => line(RECORD_TOO_SMALL),
        RecordEnd::NotStarted => line(RECORD_NOT_STARTED),
        RecordEnd::NoChrome => line(RECORD_NO_CHROME),
        RecordEnd::CancelledScreens => line(RECORD_CANCELLED_SCREENS),
        RecordEnd::FileNotCopied => line(RECORD_FILE_NOT_COPIED),
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{RecordEnd, SavedAfter, length_words, record_chip_face, size_words};
    use crate::locale::Catalog;
    use crate::screen_tools::Tracks;
    use crate::ui::hexsnap::capture_chip::{ChipAction, ChipFace};
    use std::time::Duration;

    #[test]
    fn the_action_row_with_the_history_icon_fits_the_card_in_every_language() {
        use crate::locale::offered_languages;
        use crate::render::RenderDevice;
        use crate::ui::card_fits;
        let device = RenderDevice::new().expect("a render device");
        let measure = device.text_core().measure_context();
        let saved = RecordEnd::Saved {
            length: Duration::from_secs(42),
            bytes: Some(48 << 20),
            after: SavedAfter::Asked,
            sound_lost: Tracks::default(),
            sound: Tracks::default(),
        };
        let kept = RecordEnd::NotSaved { kept: Some("a.mp4".to_owned()) };
        let cut = RecordEnd::Interrupted { file: "a.mp4".to_owned() };
        for tag in offered_languages() {
            let catalog = Catalog::bundled(tag).expect("bundled");
            for end in [&saved, &kept, &cut] {
                let face = record_chip_face(end, catalog);
                assert!(card_fits(&measure, &face), "{tag}: {face:?} is wider than the card's 480");
            }
        }
    }

    #[test]
    fn a_length_reads_in_minutes_and_seconds_and_hours_past_an_hour() {
        assert_eq!(length_words(Duration::from_millis(42_900)), "00:42");
        assert_eq!(length_words(Duration::from_secs(84)), "01:24");
        assert_eq!(length_words(Duration::from_secs(3723)), "1:02:03");
    }

    #[test]
    fn a_size_reads_in_megabytes_then_gigabytes_with_the_language_s_mark() {
        let english = Catalog::english();
        let french = Catalog::bundled("fr").expect("French is bundled");
        assert_eq!(size_words(48 << 20, english), "48 MB");
        assert_eq!(size_words(1, english), "1 MB", "a started megabyte counts");
        assert_eq!(size_words(0, english), "0 MB");
        assert_eq!(size_words(2 << 30, english), "2.0 GB");
        assert_eq!(size_words(2 << 30, french), "2,0\u{a0}Go", "the unit stays beside its number");
    }

    #[test]
    fn a_saved_video_says_so_with_its_length_size_and_its_actions_ending_with_the_history() {
        let english = Catalog::english();
        let saved = |seconds, bytes, after| RecordEnd::Saved {
            length: Duration::from_secs(seconds),
            bytes,
            after,
            sound_lost: Tracks::default(),
            sound: Tracks::default(),
        };
        let ChipFace::Card { title, detail, actions, thumbnail } = record_chip_face(&saved(42, Some(48 << 20), SavedAfter::Asked), english)
        else {
            panic!("a card")
        };
        assert_eq!((title.as_str(), detail.as_str(), thumbnail), ("Video saved", "0:42, 48 MB", None));
        let chosen: Vec<ChipAction> = actions.iter().map(|(action, _)| *action).collect();
        assert_eq!(chosen, [ChipAction::Open, ChipAction::Edit, ChipAction::ShowInFolder, ChipAction::CopyFile, ChipAction::History], "Open leads");
        assert_eq!(actions.last().map(|(_, tip)| tip.as_str()), Some("History"), "the icon's tip names it");
        let ChipFace::Card { title, detail, .. } = record_chip_face(&saved(137, None, SavedAfter::LowSpace), english) else { panic!("a card") };
        assert_eq!((title.as_str(), detail.as_str()), ("Stopped: the disk is almost full. Kept.", "2:17"));
        let ChipFace::Card { detail, .. } = record_chip_face(&saved(754, None, SavedAfter::Fault), english) else { panic!("a card") };
        assert_eq!(detail, "12:34");
    }

    #[test]
    fn a_video_saved_without_a_source_asked_for_says_which_under_its_length() {
        let french = Catalog::bundled("fr").expect("French is bundled");
        let lost = |microphone, system_sound| RecordEnd::Saved {
            length: Duration::from_secs(42),
            bytes: Some(48 << 20),
            after: SavedAfter::Asked,
            sound_lost: Tracks { microphone, system_sound },
            sound: Tracks { microphone: !microphone, system_sound: !system_sound },
        };
        let detail = |end: &RecordEnd, catalog| match record_chip_face(end, catalog) {
            ChipFace::Card { detail, .. } => detail,
            other => panic!("a card: {other:?}"),
        };
        assert_eq!(detail(&lost(false, true), Catalog::english()), "0:42, 48 MB. System sound was not recorded.");
        assert_eq!(detail(&lost(true, false), Catalog::english()), "0:42, 48 MB. The microphone was not recorded.");
        assert_eq!(detail(&lost(true, true), Catalog::english()), "0:42, 48 MB. System sound and microphone were not recorded.");
        assert!(detail(&lost(false, true), french).ends_with(". Le son du syst\u{e8}me n'a pas \u{e9}t\u{e9} enregistr\u{e9}."));
        assert!(detail(&lost(true, false), french).ends_with(". Le microphone n'a pas \u{e9}t\u{e9} enregistr\u{e9}."));
    }

    #[test]
    fn a_partial_kept_is_named_and_shown_in_its_folder_and_the_rest_are_lines() {
        let english = Catalog::english();
        let kept = RecordEnd::NotSaved { kept: Some("Screen Recording 2026-11-06 101500.hexsnap-recording".to_owned()) };
        let ChipFace::Card { title, detail, actions, .. } = record_chip_face(&kept, english) else { panic!("a card") };
        assert_eq!(title, "Video not saved.");
        assert_eq!(detail, "Kept as Screen Recording 2026-11-06 101500.hexsnap-recording");
        assert_eq!(actions.iter().map(|(action, _)| *action).collect::<Vec<_>>(), [ChipAction::ShowInFolder, ChipAction::History]);
        let cut = RecordEnd::Interrupted { file: "Screen Recording 2026-11-04 145203.mp4".to_owned() };
        let ChipFace::Card { title, detail, actions, thumbnail } = record_chip_face(&cut, english) else { panic!("a card") };
        assert_eq!((title.as_str(), detail.as_str(), thumbnail), ("A recording was interrupted.", "Screen Recording 2026-11-04 145203.mp4", None));
        assert_eq!(actions.iter().map(|(action, _)| *action).collect::<Vec<_>>(), [ChipAction::ShowInFolder, ChipAction::History]);
        let held = RecordEnd::NotDiscarded { kept: Some("Screen Recording.hexsnap-recording".to_owned()) };
        let ChipFace::Card { title, detail, .. } = record_chip_face(&held, english) else { panic!("a card") };
        assert_eq!((title.as_str(), detail.as_str()), ("Video not discarded.", "Kept as Screen Recording.hexsnap-recording"));
        for (end, text) in [
            (RecordEnd::StillSaving, "The last video is still being saved."),
            (RecordEnd::Discarded, "Video discarded."),
            (RecordEnd::Nothing, "Nothing was recorded."),
            (RecordEnd::NoChrome, "Not recorded: the recording's border could not be shown."),
            (RecordEnd::CancelledScreens, "The screens changed, so the recording was cancelled."),
        ] {
            let ChipFace::Line { text: said, .. } = record_chip_face(&end, english) else { panic!("a line") };
            assert_eq!(said, text);
        }
    }
}
