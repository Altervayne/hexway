//! What a row of the History panel or of the history window asks of the
//! application, by the row's key. Open and Show in folder go to the launcher worker with the file's
//! place now (where it moved to, or where it changed in place); copying a
//! colour or a measure puts its text on the clipboard, a recording puts its
//! file there as Explorer does, and a still is read and decoded by its own
//! worker before the UI thread puts it on the clipboard, outside every
//! handler, one at a time. The row says "Copied" only once the clipboard took
//! the image, and says it was not copied when the read or the clipboard
//! failed. A file that is gone, on an absent drive or dropped by the cap is
//! not asked of: the panel greys those actions, and an entry with a file
//! never falls back to the image the history kept. Star changes Hexpick's
//! favourites.

// -- Std Imports --
use std::path::PathBuf;
use std::rc::Rc;

// -- Crate Imports --
use super::super::AppState;
use super::super::start_runs::folder_request;
use super::panel_rows::row_key;
use crate::app::module_history::{CopyJob, CopyRead, FeedItem, StillReader};
use crate::config::module_history::{
    EntryBody, FileReference, FileState, HistoryEntry, Payload, PayloadKind, payload_path,
};
use crate::platform::{LaunchRequest, SystemEvent, copy_file, copy_image, copy_text};
use crate::screen_tools::Pixel;
use crate::ui::colour_text;

/// Where a still's image is read from.
#[derive(Debug, PartialEq, Eq)]
enum StillSource {
    /// The capture file, where it is now.
    File(PathBuf),
    /// The image the history kept of a clipboard-only capture.
    Payload,
}

/// The file `file` is at now: its path, or where it moved to or was changed
/// in place; none when it cannot be reached.
fn file_place(file: &FileReference, state: Option<&FileState>) -> Option<PathBuf> {
    match state {
        Some(FileState::Moved(path) | FileState::Changed { now_at: Some(path) }) => Some(path.clone()),
        Some(FileState::Missing | FileState::DriveAbsent) => None,
        _ => Some(file.path.clone()),
    }
}

/// Where a still is copied from: its file when it has one, never the kept
/// image instead of a file that is gone; a clipboard-only capture only
/// while its image is kept.
fn still_source(file: Option<&FileReference>, payload: Option<Payload>, state: Option<&FileState>) -> Option<StillSource> {
    match file {
        Some(file) => file_place(file, state).map(StillSource::File),
        None => matches!(payload, Some(Payload::Kept { .. })).then_some(StillSource::Payload),
    }
}

impl AppState {
    /// The item of the list whose row has `key`: a row of the panel, or of
    /// the history window.
    fn panel_item(&self, key: u64) -> Option<FeedItem> {
        self.module_history.known.feed()?.iter().find(|item| row_key(item) == key).cloned()
    }

    /// The file of `entry` where it is now; none when it cannot be reached.
    fn history_file(&self, entry: &HistoryEntry) -> Option<PathBuf> {
        let file = match &entry.body {
            EntryBody::Screenshot(shot) => shot.file.as_ref()?,
            EntryBody::Recording(recording) => recording.file.as_ref()?,
            EntryBody::Text(_) | EntryBody::Measure(_) => return None,
        };
        file_place(file, self.module_history.known.state_of(&entry.id))
    }

    /// The row's file, opened with the program Windows keeps for it.
    pub(in crate::app::state) fn open_history_entry(&mut self, key: u64) {
        let file = self.panel_item(key).and_then(|item| match item {
            FeedItem::Entry(entry) => self.history_file(&entry),
            FeedItem::Colour { .. } => None,
        });
        if let Some(file) = file {
            self.request_launch("the history entry", LaunchRequest::open(file.to_string_lossy().into_owned()));
        }
    }

    /// The row's file, shown selected in its folder.
    pub(in crate::app::state) fn show_history_entry(&mut self, key: u64) {
        let file = self.panel_item(key).and_then(|item| match item {
            FeedItem::Entry(entry) => self.history_file(&entry),
            FeedItem::Colour { .. } => None,
        });
        if let Some(file) = file {
            self.request_launch("the history entry's folder", folder_request(file.to_string_lossy().into_owned()));
        }
    }

    /// Copy the row's entry: a colour as its code in the copy format, a
    /// measure as it was copied, a still as an image.
    pub(in crate::app::state) fn copy_history_entry(&mut self, key: u64) {
        match self.panel_item(key) {
            Some(FeedItem::Colour { colour, .. }) => {
                let format = self.settings_app.hexpick.settings().picker.copy_format;
                let text = colour_text(format, Pixel { red: colour.red, green: colour.green, blue: colour.blue });
                self.copy_row_text(key, text);
            }
            Some(FeedItem::Entry(entry)) => match &entry.body {
                EntryBody::Measure(measure) => self.copy_row_text(key, measure.copied.clone()),
                EntryBody::Screenshot(shot) => {
                    let state = self.module_history.known.state_of(&entry.id);
                    let source = still_source(shot.file.as_ref(), shot.payload, state).and_then(|source| match source {
                        StillSource::File(path) => Some(path),
                        StillSource::Payload => {
                            let folder = self.module_history.folders.as_ref()?.of(entry.kind().module());
                            Some(payload_path(folder, &entry.id, PayloadKind::Image))
                        }
                    });
                    match source {
                        Some(source) => self.copy_still(key, source),
                        None => self.mark_history_copy(key, true),
                    }
                }
                EntryBody::Text(text) if text.text_kept => {
                    let folder = self.module_history.folders.as_ref().map(|folders| folders.of(entry.kind().module()));
                    match folder {
                        Some(folder) => self.copy_read(key, payload_path(folder, &entry.id, PayloadKind::Text), CopyJob::Text),
                        None => self.mark_history_copy(key, true),
                    }
                }
                EntryBody::Recording(_) | EntryBody::Text(_) => {}
            },
            None => {
                if let Some(colour) = self.favourite_of_key(key) {
                    let format = self.settings_app.hexpick.settings().picker.copy_format;
                    self.copy_row_text(key, colour_text(format, Pixel { red: colour.red, green: colour.green, blue: colour.blue }));
                }
            }
        }
    }

    /// Copy the recording's file, as Explorer's Copy does.
    pub(in crate::app::state) fn copy_history_file(&mut self, key: u64) {
        let file = self.panel_item(key).and_then(|item| match item {
            FeedItem::Entry(entry) => self.history_file(&entry),
            FeedItem::Colour { .. } => None,
        });
        let Some(file) = file else {
            return self.mark_history_copy(key, true);
        };
        let (owner, slot) = (self.host.handle(), Rc::clone(&self.module_history.copy_results));
        let poster = owner.worker_poster();
        let scheduled = owner.run_outside_handler(move || {
            let copied = copy_file(owner, &file);
            if let Err(failure) = &copied {
                eprintln!("hexway: the file was not copied: {failure}");
            }
            slot.borrow_mut().push((key, copied.is_err()));
            let _ = poster.post_signal(SystemEvent::WorkResultsReady);
        });
        if let Err(error) = scheduled {
            eprintln!("hexway: the file could not be copied: {error}");
            self.mark_history_copy(key, true);
        }
    }

    /// Put `text` on the clipboard, outside every handler; the row says
    /// "Copied" once the clipboard took it, and "Not copied" when it did not.
    pub(in crate::app::state) fn copy_row_text(&mut self, key: u64, text: String) {
        let (owner, slot) = (self.host.handle(), Rc::clone(&self.module_history.copy_results));
        let poster = owner.worker_poster();
        let scheduled = owner.run_outside_handler(move || {
            let copied = copy_text(owner, &text);
            if let Err(failure) = &copied {
                eprintln!("hexway: the text was not copied: {failure}");
            }
            slot.borrow_mut().push((key, copied.is_err()));
            let _ = poster.post_signal(SystemEvent::WorkResultsReady);
        });
        if let Err(error) = scheduled {
            eprintln!("hexway: the text could not be copied: {error}");
            self.mark_history_copy(key, true);
        }
    }

    /// Star the row's colour, or take its star away.
    pub(in crate::app::state) fn star_history_entry(&mut self, key: u64) {
        let starred = match self.panel_item(key) {
            Some(FeedItem::Colour { colour, .. }) => Some(colour),
            _ => self.favourite_of_key(key),
        };
        if let Some(colour) = starred {
            self.toggle_favourite(colour);
            self.refresh_history_panel(false);
            self.refresh_modules_window(false);
        }
    }

    /// Have the still at `source` read and decoded, to go on the clipboard
    /// once it is. One copy is under way at a time: a second ask while it
    /// is, a double click, is let go.
    fn copy_still(&mut self, key: u64, source: PathBuf) {
        self.copy_read(key, source, CopyJob::Still);
    }

    /// Have the worker read what `job` names at `source` (a still, or the
    /// text an entry kept) for the row under `key`; the clipboard takes it
    /// once it is read. One copy is under way at a time.
    fn copy_read(&mut self, key: u64, source: PathBuf, job: CopyJob) {
        if self.module_history.still_key.is_some() {
            return;
        }
        if self.module_history.stills.is_none() {
            let poster = self.host.handle().worker_poster();
            let notify = move || {
                if let Err(error) = poster.post_signal(SystemEvent::WorkResultsReady) {
                    eprintln!("hexway: a copied image could not be reported: {error}");
                }
            };
            match StillReader::spawn(notify) {
                Ok(worker) => self.module_history.stills = Some(worker),
                Err(error) => {
                    eprintln!("hexway: {error}; images cannot be copied from the history");
                    return self.mark_history_copy(key, true);
                }
            }
        }
        if self.module_history.stills.as_ref().is_some_and(|worker| worker.ask(key, source, job)) {
            self.module_history.still_key = Some(key);
            self.module_history.copy_asked = Some(std::time::Instant::now());
            return;
        }
        eprintln!("hexway: the image reader stopped, so the image was not copied");
        self.module_history.stills = None;
        self.mark_history_copy(key, true);
    }

    /// Put each still the reader gave back on the clipboard, outside every
    /// handler, and have the rows say how the copies went.
    pub(in crate::app::state) fn drain_still_copies(&mut self) {
        let answers = self.module_history.stills.as_ref().map(StillReader::answers).unwrap_or_default();
        for (key, answer) in answers {
            let still = match answer {
                Some(CopyRead::Still(still)) => still,
                Some(CopyRead::Text(text)) => {
                    // The row's copy follows the text's own path; its result frees the slot.
                    self.copy_row_text(key, text);
                    continue;
                }
                None => {
                    eprintln!("hexway: that could not be read, so it was not copied");
                    self.module_history.still_key = None;
                    self.mark_history_copy(key, true);
                    continue;
                }
            };
            let owner = self.host.handle();
            let poster = owner.worker_poster();
            let slot = std::rc::Rc::clone(&self.module_history.copy_results);
            let scheduled = owner.run_outside_handler(move || {
                let copied = copy_image(owner, &still.pixels, &still.png);
                if let Err(failure) = &copied {
                    eprintln!("hexway: the image was not copied: {failure}");
                }
                slot.borrow_mut().push((key, copied.is_err()));
                let _ = poster.post_signal(SystemEvent::WorkResultsReady);
            });
            if let Err(error) = scheduled {
                eprintln!("hexway: the image could not be copied: {error}");
                self.module_history.still_key = None;
                self.mark_history_copy(key, true);
            }
        }
        let results = std::mem::take(&mut *self.module_history.copy_results.borrow_mut());
        for (key, failed) in results {
            // Only a still's copy holds the one-at-a-time slot.
            if self.module_history.still_key == Some(key) {
                self.module_history.still_key = None;
            }
            self.mark_history_copy(key, failed);
        }
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{StillSource, still_source};
    use crate::config::module_history::{FileReference, FileState, Payload};
    use std::path::PathBuf;

    fn file() -> FileReference {
        FileReference { path: PathBuf::from(r"C:\Shots\a.png"), size: 1, written: 1, file_id: None, volume: None }
    }

    const KEPT: Option<Payload> = Some(Payload::Kept { bytes: 9 });

    #[test]
    fn an_entry_with_a_file_copies_from_it_and_never_from_the_kept_image() {
        let at = |state: Option<&FileState>, payload| still_source(Some(&file()), payload, state);
        let here = Some(StillSource::File(PathBuf::from(r"C:\Shots\a.png")));
        assert_eq!(at(Some(&FileState::Present), KEPT), here);
        assert_eq!(at(None, None), here, "not checked yet: the file is asked");
        assert_eq!(at(Some(&FileState::NotChecked), None), here, "a share is tried");
        assert_eq!(at(Some(&FileState::Missing), KEPT), None, "a gone file has no source, whatever the history kept");
        assert_eq!(at(Some(&FileState::DriveAbsent), KEPT), None);
        let moved = PathBuf::from(r"D:\b.png");
        assert_eq!(at(Some(&FileState::Moved(moved.clone())), None), Some(StillSource::File(moved.clone())));
        assert_eq!(at(Some(&FileState::Changed { now_at: Some(moved.clone()) }), None), Some(StillSource::File(moved)));
        assert_eq!(at(Some(&FileState::Changed { now_at: None }), None), here, "changed in place: the current file");
    }

    #[test]
    fn a_clipboard_only_capture_copies_from_its_image_only_while_it_is_kept() {
        assert_eq!(still_source(None, KEPT, None), Some(StillSource::Payload));
        assert_eq!(still_source(None, Some(Payload::Dropped), None), None);
        assert_eq!(still_source(None, None, None), None);
    }
}
