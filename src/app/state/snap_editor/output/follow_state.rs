//! One editor's clipboard as a state, with no clipboard and no clock of its
//! own: what the clipboard holds of the document, under which sequence
//! number and whether its history has it, the document as last seen and since
//! when, and the guard that copies only while the clipboard still holds the
//! editor's image.

// -- Std Imports --
use std::sync::Arc;
use std::time::{Duration, Instant};

// -- Crate Imports --
use crate::platform::CopyFailure;
use crate::screen_tools::{Document, Mark, VirtualRect};

/// How long an edit rests before the clipboard takes it, and how long one
/// of a picture drawn in tiles rests.
pub(super) const FOLLOW_IDLE: Duration = Duration::from_secs(1);
pub(super) const FOLLOW_IDLE_TILED: Duration = Duration::from_secs(3);

/// When the clipboard is asked to follow.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum FollowWhen {
    /// The idle timer fired at `now`; an edit must have rested `rest`.
    Idle { now: Instant, rest: Duration },
    Deactivated,
    Closing,
}

/// One state of a document's history: its marks and its crop.
#[derive(Clone, Debug)]
pub(in crate::app::state) struct Shown {
    marks: Arc<[Arc<Mark>]>,
    crop: Option<VirtualRect>,
}

impl Shown {
    pub(super) fn of(document: &Document) -> Shown {
        Shown { marks: Arc::clone(document.marks()), crop: document.crop() }
    }

    pub(super) fn same(&self, other: &Shown) -> bool {
        Arc::ptr_eq(&self.marks, &other.marks) && self.crop == other.crop
    }
}

/// What came of putting the editor's image on the clipboard.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::app::state) enum FollowCopy {
    /// It holds the image, under this sequence number.
    Copied(u32),
    /// Another program had taken it: it was left alone.
    Taken,
    Failed,
}

/// One editor's clipboard.
#[derive(Debug)]
pub(super) struct ClipboardFollow {
    pub(super) editor: u32,
    /// The clipboard's sequence number once it took the editor's image;
    /// `None` while it holds none.
    held: Option<u32>,
    /// The image it took is in the clipboard history.
    listed: bool,
    /// The document as the clipboard holds it.
    shown: Shown,
    /// The document as last seen, and when it first was so.
    seen: Shown,
    changed: Option<Instant>,
    /// An image is on its way to the clipboard.
    asked: bool,
    /// The editor lost the foreground; the follow is posted.
    pub(super) deactivated: bool,
}

impl ClipboardFollow {
    /// Editor `editor`'s clipboard, its document opened as `shown`.
    pub(super) fn new(editor: u32, shown: Shown) -> ClipboardFollow {
        ClipboardFollow { editor, held: None, listed: false, seen: shown.clone(), shown, changed: None, asked: false, deactivated: false }
    }

    /// The document is `document` at `now`. Returns whether it changed just
    /// now, with an edit waiting for the clipboard.
    pub(super) fn see(&mut self, document: Shown, now: Instant) -> bool {
        let changed = !document.same(&self.seen);
        if changed {
            (self.seen, self.changed) = (document, Some(now));
        }
        changed && self.waits()
    }

    /// Whether an edit waits for the clipboard, which holds the editor's image.
    pub(super) fn waits(&self) -> bool {
        self.held.is_some() && !self.seen.same(&self.shown)
    }

    /// The clipboard's number while it holds the editor's image.
    pub(super) fn held(&self) -> Option<u32> {
        self.held
    }

    /// Whether the clipboard takes the document now, for `when`, its
    /// sequence number being `sequence`: the number it held the editor's
    /// image under, when it does. A close takes an edit, and an image the
    /// history was kept from though nothing changed since. One another
    /// program took is let go; while a follow is on its way, whose own copy
    /// moves the number, nothing is.
    pub(super) fn due(&mut self, when: FollowWhen, sequence: u32) -> Option<u32> {
        if self.asked {
            return None;
        }
        if self.held.is_some_and(|held| held != sequence) {
            self.held = None;
        }
        let unlisted = when == FollowWhen::Closing && self.held.is_some() && !self.listed;
        if !self.waits() && !unlisted {
            return None;
        }
        let rested = match when {
            FollowWhen::Idle { now, rest } => self.changed.is_some_and(|at| now.saturating_duration_since(at) >= rest),
            FollowWhen::Deactivated | FollowWhen::Closing => true,
        };
        if rested {
            self.asked = true;
        }
        self.held.filter(|_| rested)
    }

    /// What came of a copy: the document as `shown` is on the clipboard,
    /// or the capture when `None`; `listed` when the copy went into the
    /// clipboard history.
    pub(super) fn copied(&mut self, copy: FollowCopy, shown: Option<Shown>, listed: bool) {
        self.asked = false;
        match copy {
            FollowCopy::Copied(sequence) => {
                (self.held, self.listed) = (Some(sequence), listed);
                self.shown = shown.unwrap_or_else(|| self.shown.clone());
            }
            FollowCopy::Taken => self.held = None,
            FollowCopy::Failed => {}
        }
    }
}

/// Put an image on the clipboard through `copy` only while the clipboard,
/// read through `sequence`, still holds `held`; what came of it.
pub(super) fn follow_copy(held: u32, sequence: impl Fn() -> u32, copy: impl FnOnce() -> Result<(), CopyFailure>) -> FollowCopy {
    if sequence() != held {
        return FollowCopy::Taken;
    }
    match copy() {
        Ok(()) => FollowCopy::Copied(sequence()),
        Err(failure) => {
            eprintln!("hexway: the clipboard did not take the edited image: {failure}");
            FollowCopy::Failed
        }
    }
}
