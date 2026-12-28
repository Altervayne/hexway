//! What the update's state is told and what it answers with: the events of
//! the worker that asks, downloads and starts Setup, the person's acts, the
//! commands that come out of both, and what the card may have to say of a
//! wait or a failure. Plain values: nothing here reads a clock or a file.

// -- Crate Imports --
use crate::calendar::CivilDate;
use crate::config::{UpdateNotice, UpdateVersion};

/// A moment by the clock on the wall, as the words write it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UpdateMoment {
    pub day: CivilDate,
    pub hour: u8,
    pub minute: u8,
}

/// What an update waits for: the restart would end it, or lose it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UpdateWait {
    Recording,
    /// A Hexsnap editor holds edits not saved.
    UnsavedEdit,
    /// An edited recording is being exported.
    Export,
    Routine,
    /// The taskbar's trial counts down.
    TaskbarTrial,
    /// A change waits for Keep or Revert.
    KeepOrRevert,
    Bluetooth,
}

/// Why an update did not happen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UpdateFailure {
    ConnectionLost,
    /// A proxy asks for a password, which Hexway does not.
    ProxyPassword,
    /// The file downloaded does not carry Hexway's signature.
    NotSigned,
    NoRoom,
    /// The folder the file goes in cannot be written.
    FolderClosed,
    /// Windows refused to start Setup.
    SetupBlocked,
    /// Windows lets this run of Hexway start nothing that outlives it.
    SetupHeldBack,
    /// Setup's file is gone since it was checked.
    SetupGone,
    /// Hexway runs as administrator, where Setup refuses to start.
    Administrator,
    /// Setup ended before the new version was in place.
    NotFinished,
}

/// What a failed card offers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Remedy {
    TryAgain,
    DownloadPage,
}

impl UpdateFailure {
    /// Trying again helps, or only the page does.
    pub fn remedy(self) -> Remedy {
        match self {
            UpdateFailure::ConnectionLost
            | UpdateFailure::NotSigned
            | UpdateFailure::NoRoom
            | UpdateFailure::SetupGone
            | UpdateFailure::NotFinished => Remedy::TryAgain,
            UpdateFailure::ProxyPassword
            | UpdateFailure::FolderClosed
            | UpdateFailure::SetupBlocked
            | UpdateFailure::SetupHeldBack
            | UpdateFailure::Administrator => Remedy::DownloadPage,
        }
    }
}

/// Why a check got no answer to go by.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckFailure {
    NoConnection,
    ProxyPassword,
    /// The page is there, and holds no version to download.
    NothingYet,
    /// What came is not signed by Hexway, or does not read.
    NotHexway,
    /// The answer is older than the last one.
    Stale,
}

/// The update that ran just before this start.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Updated {
    pub from: UpdateVersion,
    pub at: UpdateMoment,
    /// What it brought, for What is new; its version is the one running.
    pub notice: UpdateNotice,
}

/// What the worker, or the application for it, has to tell.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum UpdateEvent {
    /// The last check that succeeded in an earlier run, and the version
    /// skipped then.
    Remembered { last: Option<UpdateMoment>, skipped: Option<UpdateVersion> },
    /// A check nobody asked for began.
    CheckStarted,
    /// The check's answer: a version above the one running, or none.
    Answered { at: UpdateMoment, offer: Option<UpdateNotice> },
    CheckFailed { at: UpdateMoment, why: CheckFailure },
    /// Whether the connection counts what it carries.
    Metered(bool),
    /// Bytes of Setup received so far.
    Received(u64),
    /// Setup is on the disk, whole and verified.
    Downloaded,
    /// The download, or Setup's start, failed.
    Failed(UpdateFailure),
    /// What the restart would end now, if anything.
    Busy(Option<UpdateWait>),
    /// The day Later asked for is over.
    LaterOver,
    /// The run before this one was replaced by this one.
    Updated(Updated),
    /// Setup ended and this Hexway still runs: nothing was changed.
    SetupEnded,
    /// The run before this one asked for `offer`, and Setup did not finish.
    NotFinished { offer: UpdateNotice },
}

/// What the person does, on the card, in the details, in About or on the line
/// after an update.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UpdateAct {
    Check,
    /// Open the notes, which take the card's place.
    Details,
    /// Close them with nothing decided: the card comes back.
    CloseDetails,
    Later,
    Update,
    /// Stop the download.
    Cancel,
    TryAgain,
    Skip,
    DownloadPage,
    /// Bring the editor with unsaved work in front.
    ShowEditor,
    /// Open the notes of the version just installed.
    WhatIsNew,
    CloseLine,
}

/// What the application carries out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UpdateCommand {
    Check,
    /// Download the version offered; a file already there and verified is
    /// answered with `Downloaded` at once.
    Download,
    StopDownload,
    /// Start Setup, which quits Hexway.
    StartSetup,
    /// Write this version down as skipped.
    Skip(UpdateVersion),
    OpenDownloadPage,
    ShowEditor,
}
