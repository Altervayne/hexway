//! How Hexsnap opens and what a capture does, as its two files say: the
//! hotkey, whether a capture is also saved and where, whether smart
//! selection finds controls inside apps, and how a recording starts and
//! where it goes, from its `settings.ini`, held by the settings app's side
//! of that file; the kind, mode and loupe used last, from its `state.ini`.
//! The settings follow the side's store, which is read from disk again at
//! each capture so a hand edit is taken in, and which the settings window
//! writes; the state is read at the same times and written by the snap
//! output worker when a session leaves it changed.

// -- Std Imports --
use std::path::PathBuf;

// -- Crate Imports --
use crate::config::{
    CaptureAfter, CaptureKind, CaptureMode, HexsnapSettings, HotkeyChord, HotkeySetting, SnapState, StateChange, configured_folder,
    configured_record_folder, hexsnap_state_path, load_snap_state,
};
use crate::screen_tools::{SnapKind, SnapMode, Tracks};

/// How a recording starts and where it goes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct RecordStart {
    /// The countdown, in whole seconds; 0 is none.
    pub(super) countdown: u32,
    pub(super) tracks: Tracks,
    /// Whether the pointer is in the video.
    pub(super) pointer: bool,
    /// Whether a ring marks each click in the video.
    pub(super) clicks: bool,
    /// The chosen folder; `None` for Videos\Screen Recordings.
    pub(super) folder: Option<PathBuf>,
}

/// How Hexsnap opens and saves.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct SnapStart {
    pub(super) kind: SnapKind,
    pub(super) mode: SnapMode,
    pub(super) loupe: bool,
    pub(super) hotkey: Option<HotkeyChord>,
    /// Whether a capture is saved as well as copied.
    pub(super) save: bool,
    /// The chosen folder; `None` for the Screenshots folder.
    pub(super) folder: Option<PathBuf>,
    /// Whether smart selection asks UI Automation for the controls inside
    /// apps.
    pub(super) find_controls: bool,
    /// The remembered snapping mode a session opens with.
    pub(super) snapping: bool,
    /// What a Photo capture opens once copied and saved.
    pub(super) after: CaptureAfter,
    pub(super) record: RecordStart,
}

impl SnapStart {
    /// Hexsnap as `settings` and `state` set it. A chosen folder that is
    /// refused is said, and captures go to the Screenshots folder.
    fn from_files(settings: &HexsnapSettings, state: SnapState) -> SnapStart {
        let folder = configured_folder(settings).unwrap_or_else(|refusal| {
            eprintln!("hexway: Hexsnap's save folder is not used: {refusal}; captures go to the Screenshots folder");
            None
        });
        let record_folder = configured_record_folder(settings).unwrap_or_else(|refusal| {
            eprintln!("hexway: Hexsnap's recordings folder is not used: {refusal}; recordings go to Videos");
            None
        });
        let record = &settings.record;
        let tracks = Tracks { microphone: record.microphone, system_sound: record.system_sound };
        SnapStart {
            kind: snap_kind(state.kind),
            mode: snap_mode(state.mode),
            loupe: state.loupe,
            hotkey: match settings.capture.hotkey {
                HotkeySetting::Chord(chord) => Some(chord),
                HotkeySetting::Off => None,
            },
            save: settings.capture.save,
            folder,
            find_controls: settings.capture.find_controls,
            snapping: settings.capture.snap,
            after: settings.capture.after,
            record: RecordStart {
                countdown: record.countdown,
                tracks,
                pointer: record.pointer,
                clicks: record.clicks,
                folder: record_folder,
            },
        }
    }

    /// The state changes a session that ends at `kind`, `mode` and `loupe`
    /// leaves to write.
    pub(super) fn changes(&self, (kind, mode, loupe): (SnapKind, SnapMode, bool)) -> Vec<StateChange> {
        let mut changes = Vec::new();
        if kind != self.kind {
            changes.push(StateChange::Kind(capture_kind(kind)));
        }
        if mode != self.mode {
            changes.push(StateChange::Mode(capture_mode(mode)));
        }
        if loupe != self.loupe {
            changes.push(StateChange::Loupe(loupe));
        }
        changes
    }
}

/// What `read` from the files becomes while `writes` to the state are still
/// queued: the kind, mode and loupe of `current`, which the files have not
/// caught up with yet; with none queued, the files.
pub(super) fn with_state_kept(mut read: SnapStart, current: &SnapStart, writes: u32) -> SnapStart {
    if writes > 0 {
        (read.kind, read.mode, read.loupe) = (current.kind, current.mode, current.loupe);
    }
    read
}

/// How Hexsnap opens as `settings`, which the side file's store holds, and
/// its `state.ini`, read now and never written, say.
pub(super) fn read_snap_start(settings: &HexsnapSettings) -> SnapStart {
    let state = load_snap_state(hexsnap_state_path().as_deref());
    SnapStart::from_files(settings, state)
}

fn snap_kind(kind: CaptureKind) -> SnapKind {
    match kind {
        CaptureKind::Photo => SnapKind::Photo,
        CaptureKind::Video => SnapKind::Video,
    }
}

fn capture_kind(kind: SnapKind) -> CaptureKind {
    match kind {
        SnapKind::Photo => CaptureKind::Photo,
        SnapKind::Video => CaptureKind::Video,
    }
}

fn snap_mode(mode: CaptureMode) -> SnapMode {
    match mode {
        CaptureMode::Region => SnapMode::Region,
        CaptureMode::Window => SnapMode::Window,
        CaptureMode::Screen => SnapMode::Screen,
        CaptureMode::AllScreens => SnapMode::AllScreens,
        CaptureMode::Text => SnapMode::Text,
    }
}

pub(super) fn capture_mode(mode: SnapMode) -> CaptureMode {
    match mode {
        SnapMode::Region => CaptureMode::Region,
        SnapMode::Window => CaptureMode::Window,
        SnapMode::Screen => CaptureMode::Screen,
        SnapMode::AllScreens => CaptureMode::AllScreens,
        SnapMode::Text => CaptureMode::Text,
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{SnapStart, capture_mode, snap_mode};
    use crate::config::{CaptureKind, CaptureMode, HexsnapSettings, HotkeyChord, HotkeySetting, SnapState, StateChange};
    use crate::screen_tools::{SnapKind, SnapMode};

    #[test]
    fn the_files_set_how_hexsnap_opens_and_saves() {
        let mut settings = HexsnapSettings::default();
        let state = SnapState { kind: CaptureKind::Video, mode: CaptureMode::Window, loupe: true };
        let start = SnapStart::from_files(&settings, state);
        assert_eq!((start.kind, start.mode, start.loupe), (SnapKind::Video, SnapMode::Window, true));
        assert_eq!((start.hotkey, start.save, start.folder.clone()), (None, true, None), "no hotkey, saved to Screenshots");
        assert!(!start.find_controls, "UI Automation is asked nothing by default");
        assert!(start.snapping, "snapping opens on");
        assert_eq!((start.record.countdown, start.record.tracks, start.record.pointer), (3, super::Tracks::default(), true));
        assert!(!start.record.clicks, "no click rings by default");
        assert_eq!(start.record.folder, None, "Videos\\Screen Recordings");
        settings.capture.hotkey = HotkeySetting::Chord(HotkeyChord::DEFAULT);
        settings.capture.save = false;
        settings.capture.find_controls = true;
        settings.capture.snap = false;
        settings.save_folder = Some("relative".to_owned());
        let changed = SnapStart::from_files(&settings, SnapState::default());
        assert_eq!((changed.hotkey, changed.save, changed.find_controls), (Some(HotkeyChord::DEFAULT), false, true));
        assert!(!changed.snapping, "the remembered mode follows the file");
        assert_eq!(changed.folder, None, "a refused folder leaves captures in Screenshots");
    }

    #[test]
    fn a_state_write_still_queued_keeps_the_last_mode_over_the_file() {
        let read = SnapStart::from_files(&HexsnapSettings::default(), SnapState::default());
        let mut current = read.clone();
        (current.mode, current.loupe) = (SnapMode::Window, true);
        let kept = super::with_state_kept(read.clone(), &current, 1);
        assert_eq!((kept.mode, kept.loupe), (SnapMode::Window, true), "the queued write has not landed");
        assert_eq!(super::with_state_kept(read.clone(), &current, 0), read, "once written, the file is the truth");
    }

    #[test]
    fn only_what_a_session_changed_is_written_back() {
        let start = SnapStart::from_files(&HexsnapSettings::default(), SnapState::default());
        assert!(start.changes((SnapKind::Photo, SnapMode::Region, false)).is_empty());
        let changes = start.changes((SnapKind::Video, SnapMode::Region, true));
        assert_eq!(changes, [StateChange::Kind(CaptureKind::Video), StateChange::Loupe(true)]);
        for mode in [SnapMode::Region, SnapMode::Window, SnapMode::Screen, SnapMode::AllScreens, SnapMode::Text] {
            assert_eq!(snap_mode(capture_mode(mode)), mode);
        }
    }
}
