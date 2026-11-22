//! Recording an area of one screen into a video, off the UI thread. A
//! recording is one request to its own worker thread (`worker`), which runs
//! it from the free-space and area rules to the finished file (`record_run`)
//! and reports how it went as outcomes: started once its first frame is in,
//! failed, finished when it was asked to stop, stopped on its own, or
//! discarded. The file is written under a partial name created only while it
//! is free and renamed to its real name, without replacing anything, once it
//! is finished; a partial that cannot become a real file is kept and named,
//! and only a discard the person confirmed removes one that holds frames.
//! For each sound source asked for, the system's sound and the microphone,
//! a `record-audio` thread captures it (`audio_worker`, on the platform in
//! `platform_sound`) and the run lays it on the video's time and mixes the
//! two into the file's one track (`record_sound`). The clicks it marks with
//! rings are heard and drawn as `record_clicks` says. Which sources can be
//! recorded is read on a worker and kept for the UI thread (`sound_offers`).
//! The flow from Record to the chip, and the border, bar and countdown it
//! shows, are Hexway's side of it: what each event asks is decided in
//! `run`, carried out in `flow`, on the chrome of `chrome` and
//! `chrome_windows`, with the bar's pointer in `bar_input` and the
//! recorders' reports in `outcomes`. What stops it from outside (the lock,
//! a sleep, its screen changed) is in `lifecycle`, a quit that waits for its
//! file in `deferred_exit`, the session's end in `session_stop`, and the
//! partials a crash left, saved at the next start, in `recovery`.

// Submodules.
mod audio_worker;
#[cfg(test)]
mod audio_worker_tests;
mod bar_input;
mod chrome;
mod chrome_windows;
mod deferred_exit;
#[cfg(test)]
mod fake_engine;
mod flow;
mod lifecycle;
#[cfg(test)]
mod lifecycle_tests;
mod outcomes;
mod platform_host;
mod platform_sound;
mod record_clicks;
#[cfg(test)]
mod record_clicks_tests;
mod record_end;
mod record_file;
#[cfg(test)]
mod record_microphone_tests;
mod record_sound;
#[cfg(test)]
mod record_sound_run_tests;
#[cfg(test)]
mod record_sound_tests;
mod recovery;
mod recovery_worker;
mod run;
mod session_stop;
mod sound_offers;
#[cfg(test)]
mod run_tests;
#[cfg(test)]
mod record_file_tests;
mod record_run;
#[cfg(test)]
mod record_run_tests;
#[cfg(test)]
mod record_run_harness;
#[cfg(test)]
mod record_run_pause_tests;
#[cfg(test)]
mod spike_harness;
#[cfg(test)]
mod spike_tests;
mod worker;

// -- Std Imports --
use std::fmt::{self, Display, Formatter};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64};
use std::time::Duration;

// -- Crate Imports --
use crate::platform::{RecordingFailure, ScreenRectangle};
use crate::screen_tools::{Track, Tracks, VirtualRect};

use record_clicks::ClickMarks;

pub(super) use flow::{FinishingRecorder, Recording};
pub(super) use lifecycle::Lifecycle;
pub(super) use sound_offers::SoundOffers;

/// Where a recording is saved.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum RecordTo {
    /// The folder of this one plain name in Videos, made when missing.
    Recordings(String),
    /// The person's chosen folder, which is never made.
    Chosen(PathBuf),
}

/// What to record and where.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct RecordingRequest {
    /// The recorded screen's bounds on the virtual desktop.
    pub(super) screen: ScreenRectangle,
    /// The chosen area on the virtual desktop, before the area rules.
    pub(super) area: VirtualRect,
    /// The width of the border drawn outside the area, in physical pixels.
    pub(super) border: u32,
    /// Record the pointer.
    pub(super) pointer: bool,
    /// Mark the clicks with rings.
    pub(super) clicks: Option<ClickMarks>,
    /// The sound sources recorded beside the video, mixed into one track.
    pub(super) tracks: Tracks,
    pub(super) save_to: RecordTo,
    /// The file's name without its extension.
    pub(super) stem: String,
}

/// What the UI thread tells a running recording, read between its steps,
/// and the size it reads back.
#[derive(Debug, Default)]
pub(super) struct RecordingControls {
    /// Stop and finish the file.
    pub(super) stop: AtomicBool,
    /// Write nothing until it clears; the file's time goes on from where it
    /// was.
    pub(super) pause: AtomicBool,
    /// With the stop: remove the file instead of finishing it.
    pub(super) discard: AtomicBool,
    /// The system's sound is written as silence until it clears; its track
    /// stays.
    pub(super) mute_sound: AtomicBool,
    /// The same for the microphone.
    pub(super) mute_microphone: AtomicBool,
    /// The partial file's size, read every second while it records.
    pub(super) bytes: AtomicU64,
}

impl RecordingControls {
    /// The mute of `track`'s source.
    pub(super) fn mute(&self, track: Track) -> &AtomicBool {
        match track {
            Track::Microphone => &self.mute_microphone,
            Track::SystemSound => &self.mute_sound,
        }
    }
}

/// A finished recording file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct RecordedFile {
    pub(super) path: PathBuf,
    /// How long the video plays.
    pub(super) length: Duration,
    /// Its size on disk, when it could be read.
    pub(super) bytes: Option<u64>,
    /// The sources asked for and not recorded: the file took no sound
    /// stream, or the source's capture never opened.
    pub(super) sound_lost: Tracks,
    /// The sources the file holds.
    pub(super) sound: Tracks,
}

/// Why a recording stopped on its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum StopReason {
    /// The room left fell under the stop floor.
    LowSpace,
    /// The recorded screen changed size, rotation or scale.
    ScreenChanged,
    /// The recorded screen is gone: unplugged, or turned off.
    ScreenGone,
    /// A step failed while recording: the device lost, the capture or the
    /// writer refused.
    Fault(RecordingFailure),
}

/// Why a recording could not start, or its file could not be finished.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum RecordingCause {
    /// The folder does not exist or is not a folder.
    NoFolder,
    /// The volume has less room than a start needs.
    NoSpace,
    /// The area left on its screen is under the minimum.
    AreaTooSmall,
    /// No H.264 encoder exists.
    NoEncoder,
    /// The stop came before the first frame: nothing was recorded.
    NoFrames,
    /// Every number up to the highest was taken.
    NamesTaken,
    /// Windows refused the rename, with its error code.
    Rename(u32),
    /// A discarded file could not be removed, with Windows' error code.
    NotRemoved(u32),
    /// A recording step failed.
    Engine(RecordingFailure),
}

impl Display for RecordingCause {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            RecordingCause::NoFolder => write!(formatter, "the folder is missing"),
            RecordingCause::NoSpace => write!(formatter, "the drive has too little room"),
            RecordingCause::AreaTooSmall => write!(formatter, "the area is too small"),
            RecordingCause::NoEncoder => write!(formatter, "no H.264 encoder is installed"),
            RecordingCause::NoFrames => write!(formatter, "no frame arrived before the stop"),
            RecordingCause::NamesTaken => write!(formatter, "every file name is taken"),
            RecordingCause::Rename(code) => write!(formatter, "the rename failed (hresult 0x{code:08X})"),
            RecordingCause::NotRemoved(code) => write!(formatter, "the discarded file was not removed (hresult 0x{code:08X})"),
            RecordingCause::Engine(failure) => failure.fmt(formatter),
        }
    }
}

/// How a recording went, in the order it happens.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum RecordingOutcome {
    /// The recording runs: its first frame is in. `software` says no
    /// hardware encoder was found, so it is capped at 1080p; `sound` that
    /// the file has a track for the sources asked for.
    Started { software: bool, sound: bool },
    /// It never started, or its file could not be finished; `kept` names the
    /// partial file left in place when there is one.
    Failed { cause: RecordingCause, kept: Option<PathBuf> },
    /// Stopped as asked, the file saved under its name.
    Finished(RecordedFile),
    /// Stopped on its own, the file saved under its name.
    Stopped { reason: StopReason, file: RecordedFile },
    /// Stopped as asked, and its file removed.
    Discarded,
}
