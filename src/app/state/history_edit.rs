//! Opening the Hexsnap editor on a still that is already saved: from the
//! history's Edit (the panel or the history window) and from the chip's. The
//! file, or the image the history kept of a clipboard-only capture, is decoded
//! by the still reader's own worker, never on the UI thread; the editor then
//! opens on the screen the person acted on (`history_edit_run`). One editor
//! holds an entry at a time: a second Edit of it brings that window forward.
//! Edit is not offered for a file that is gone, on an absent drive or on a
//! share (never probed), for an image the cap let go, or for a still past the
//! editor's size; one that fails after being asked says so on the chip.

// -- Std Imports --
use std::path::PathBuf;

// -- Crate Imports --
use super::snap_editor::SnapEditors;
use crate::app::module_history::StillReader;
use crate::config::module_history::{EntryId, FileState, Payload, Screenshot};
use crate::platform::{ScreenRectangle, WindowHandle};
use crate::screen_tools::{PixelLedger, Refusal};

/// Where a still opened for editing is read from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::app::state) enum EditSource {
    /// The capture's file, where it is now: a file changed in place is read
    /// as it is on disk.
    File(PathBuf),
    /// The image the history kept of a clipboard-only capture.
    Payload,
}

/// Where `shot`, its file in `state` (`None` before it was checked), is read
/// for editing; none when it cannot be.
pub(in crate::app::state) fn edit_source(shot: &Screenshot, state: Option<&FileState>) -> Option<EditSource> {
    PixelLedger::new().claim(shot.width, shot.height).ok()?;
    match &shot.file {
        Some(file) => match state {
            Some(FileState::Missing | FileState::DriveAbsent | FileState::NotChecked) => None,
            Some(FileState::Moved(path) | FileState::Changed { now_at: Some(path) }) => Some(EditSource::File(path.clone())),
            Some(FileState::Present | FileState::Changed { now_at: None }) | None => Some(EditSource::File(file.path.clone())),
        },
        None => matches!(shot.payload, Some(Payload::Kept { .. })).then_some(EditSource::Payload),
    }
}

/// Why an Edit that was asked did not open an editor.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::app::state) enum EditFailure {
    TooLarge,
    /// The open editors already hold the pixels they share.
    TooMany,
    /// The still could not be read, or no screen was there to open on.
    NotRead,
}

/// The limit a still of `pixels` runs into against `ledger`, which holds
/// what the open editors do; none when it fits.
pub(in crate::app::state) fn edit_refusal(ledger: &mut PixelLedger, pixels: (u32, u32)) -> Option<EditFailure> {
    match ledger.claim(pixels.0, pixels.1) {
        Ok(_) => None,
        Err(Refusal::Ledger) => Some(EditFailure::TooMany),
        Err(_) => Some(EditFailure::TooLarge),
    }
}

/// A still to open in an editor.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::app::state) struct EditRequest {
    /// Its history entry, when it has one.
    pub(in crate::app::state) id: Option<EntryId>,
    pub(in crate::app::state) path: PathBuf,
    /// Its file, when `path` is one rather than the image the history kept.
    pub(in crate::app::state) saved: Option<PathBuf>,
    /// The screen to open on, by its bounds; else the history window's.
    pub(in crate::app::state) near: Option<ScreenRectangle>,
    pub(in crate::app::state) pixels: (u32, u32),
    /// Asked from Hexsnap's chip, which goes once the editor is open.
    pub(in crate::app::state) from_chip: bool,
}

/// A still being read for an editor.
pub(super) struct Reading {
    pub(super) key: u64,
    pub(super) request: EditRequest,
}

/// What the reader's answer for a still comes to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Step {
    /// Nobody waits for it: it is dropped.
    Ignore,
    Fail,
    /// An editor holds the entry now: it comes forward.
    Forward,
    Open,
}

/// What an answer comes to: whether a still was waited for under its key,
/// whether it was read, whether an editor holds its entry, and whether a
/// screen is there to open on.
pub(super) fn answer_step(waited: bool, read: bool, held: bool, screen: bool) -> Step {
    match (waited, read, held, screen) {
        (false, ..) => Step::Ignore,
        (true, false, ..) | (true, true, false, false) => Step::Fail,
        (true, true, true, _) => Step::Forward,
        (true, true, false, true) => Step::Open,
    }
}

/// The still reader for editors, the stills it is reading, and which editor
/// holds which history entry.
#[derive(Default)]
pub(super) struct EntryEdits {
    pub(super) reader: Option<StillReader>,
    pub(super) reading: Vec<Reading>,
    editors: Vec<(EntryId, u32)>,
    pub(super) next_key: u64,
    /// How many serials `take_capture` has given.
    taken: u64,
}

impl EntryEdits {
    /// Editor `serial` holds `id`; entries of editors since closed go.
    pub(super) fn note(&mut self, id: EntryId, serial: u32, open: &SnapEditors) {
        self.keep(id, serial, |held| open.handle_of(held).is_some());
    }

    /// The window of the editor holding `id`, while it is open.
    pub(super) fn editor_of(&self, id: &EntryId, open: &SnapEditors) -> Option<WindowHandle> {
        self.serial_of(id, |held| open.handle_of(held).is_some()).and_then(|serial| open.handle_of(serial))
    }

    /// `note`, with `is_open` saying which editors still are.
    fn keep(&mut self, id: EntryId, serial: u32, is_open: impl Fn(u32) -> bool) {
        self.editors.retain(|(held, other)| *held != id && is_open(*other));
        self.editors.push((id, serial));
    }

    /// The serial of the editor holding `id`, while `is_open` says it is.
    fn serial_of(&self, id: &EntryId, is_open: impl Fn(u32) -> bool) -> Option<u32> {
        self.editors.iter().find(|(held, serial)| held == id && is_open(*serial)).map(|(_, serial)| *serial)
    }

    /// A serial for a still that no capture of this run made, counting down
    /// from the top so it never meets a capture's.
    pub(super) fn take_capture(&mut self) -> u64 {
        self.taken += 1;
        u64::MAX - self.taken
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{EditFailure, EditSource, EntryEdits, Step, answer_step, edit_refusal, edit_source};
    use crate::config::CaptureMode;
    use crate::config::module_history::{EntryId, FileReference, FileState, Payload, Screenshot};
    use crate::screen_tools::PixelLedger;
    use std::path::PathBuf;

    fn entry(counter: u16) -> EntryId {
        EntryId::from_parts(1_794_560_400, 5, counter).expect("in range")
    }

    #[test]
    fn a_second_edit_of_one_entry_finds_the_editor_holding_it_until_that_editor_closes() {
        let mut edits = EntryEdits::default();
        let open = |held: &[u32]| {
            let held = held.to_vec();
            move |serial: u32| held.contains(&serial)
        };
        edits.keep(entry(1), 4, open(&[4]));
        edits.keep(entry(2), 5, open(&[4, 5]));
        assert_eq!(edits.serial_of(&entry(1), open(&[4, 5])), Some(4), "the same window, not a second one");
        assert_eq!(edits.serial_of(&entry(2), open(&[4, 5])), Some(5), "another entry has its own");
        assert_eq!(edits.serial_of(&entry(3), open(&[4, 5])), None, "an entry no editor holds");
        assert_eq!(edits.serial_of(&entry(1), open(&[5])), None, "the editor closed: a new one may open");
        edits.keep(entry(1), 6, open(&[5, 6]));
        assert_eq!(edits.editors.len(), 2, "the closed editor's note is gone");
        assert_eq!(edits.serial_of(&entry(1), open(&[5, 6])), Some(6));
    }

    #[test]
    fn an_answer_opens_an_editor_only_when_it_is_waited_for_read_and_has_a_screen_and_no_editor_holds_the_entry() {
        assert_eq!(answer_step(false, true, false, true), Step::Ignore, "a stale answer, under a key nobody waits on");
        assert_eq!(answer_step(false, false, true, false), Step::Ignore);
        assert_eq!(answer_step(true, false, false, true), Step::Fail, "the read failed");
        assert_eq!(answer_step(true, true, true, true), Step::Forward, "an editor took the entry meanwhile");
        assert_eq!(answer_step(true, true, false, true), Step::Open, "the editor that held it closed");
        assert_eq!(answer_step(true, true, false, false), Step::Fail, "no screen is there");
    }

    #[test]
    fn a_still_that_does_not_fit_the_open_editors_says_which_limit() {
        let mut ledger = PixelLedger::new();
        assert_eq!(edit_refusal(&mut ledger, (8000, 8000)), None);
        assert_eq!(edit_refusal(&mut ledger, (8000, 8001)), Some(EditFailure::TooLarge));
        assert_eq!(edit_refusal(&mut ledger, (8000, 8000)), None, "the second 64 MP fills the ledger");
        assert_eq!(edit_refusal(&mut ledger, (10, 10)), Some(EditFailure::TooMany), "a history Edit while the ledger is full");
    }

    fn shot(width: u32, height: u32, file: Option<&str>, payload: Option<Payload>) -> Screenshot {
        let file = file.map(|path| FileReference { path: PathBuf::from(path), size: 1, written: 1, file_id: None, volume: None });
        Screenshot { mode: CaptureMode::Region, width, height, file, payload, edited: None, thumb_rev: 0 }
    }

    #[test]
    fn each_file_state_decides_whether_edit_works_and_which_file_it_reads() {
        let saved = shot(1920, 1080, Some(r"C:\a.png"), None);
        let here = Some(EditSource::File(PathBuf::from(r"C:\a.png")));
        let elsewhere = PathBuf::from(r"D:\b.png");
        assert_eq!(edit_source(&saved, Some(&FileState::Present)), here);
        assert_eq!(edit_source(&saved, None), here, "not checked yet: the file is tried");
        assert_eq!(edit_source(&saved, Some(&FileState::Changed { now_at: None })), here, "changed: the current file");
        assert_eq!(edit_source(&saved, Some(&FileState::Moved(elsewhere.clone()))), Some(EditSource::File(elsewhere.clone())));
        assert_eq!(edit_source(&saved, Some(&FileState::Changed { now_at: Some(elsewhere.clone()) })), Some(EditSource::File(elsewhere)));
        for state in [FileState::Missing, FileState::DriveAbsent, FileState::NotChecked] {
            assert_eq!(edit_source(&saved, Some(&state)), None, "{state:?}");
        }
    }

    #[test]
    fn the_decoder_accepts_exactly_the_pixels_an_editor_opens() {
        let cap = crate::platform::MAXIMUM_COPY_PIXELS;
        let (wide, tall) = (8000, u32::try_from(cap / 8000).expect("a side"));
        assert_eq!(u64::from(wide) * u64::from(tall), cap);
        assert!(edit_source(&shot(wide, tall, Some(r"C:\a.png"), None), None).is_some(), "the decode cap opens");
        assert_eq!(edit_source(&shot(wide, tall + 1, Some(r"C:\a.png"), None), None), None, "one row past it does not");
    }

    #[test]
    fn a_kept_image_edits_a_dropped_one_does_not_and_a_still_over_the_cap_never_does() {
        assert_eq!(edit_source(&shot(10, 10, None, Some(Payload::Kept { bytes: 9 })), None), Some(EditSource::Payload));
        assert_eq!(edit_source(&shot(10, 10, None, Some(Payload::Dropped)), None), None);
        assert_eq!(edit_source(&shot(10, 10, None, None), None), None);
        assert!(edit_source(&shot(8000, 8000, Some(r"C:\a.png"), None), None).is_some(), "64 MP opens");
        assert_eq!(edit_source(&shot(8000, 8001, Some(r"C:\a.png"), None), None), None, "one row past 64 MP");
        assert_eq!(edit_source(&shot(8000, 8001, None, Some(Payload::Kept { bytes: 9 })), None), None);
    }
}
