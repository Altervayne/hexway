//! A follow of the clipboard under way, from the flatten to the copy. The
//! document is drawn one part per turn of the loop while the editor is open,
//! drawn again from the start when a newer edit comes first; the worker then
//! encodes it, and it goes to the clipboard outside the handler. An editor
//! closing while one is on its way follows again behind it: each copy waits
//! for the one before it to land, and takes the clipboard's number that copy
//! left, so the last committed image is the one the clipboard ends with. A
//! clipboard another program took lets go of every follow behind it.

// -- Std Imports --
use std::sync::Arc;

// -- Crate Imports --
use super::super::flatten::Flatten;
use super::super::history::EntryFollow;
use super::follow_state::{FollowCopy, Shown};
use super::noting::Kept;
use super::outside::Outside;
use crate::platform::ImagePixels;
use crate::screen_tools::VirtualRect;

/// Where a follow stands.
#[derive(Debug)]
pub(super) enum Stage {
    /// Drawn one part per turn, while the editor is open.
    Flattening(Flatten),
    /// The worker encodes the image.
    Encoding(ImagePixels),
    /// Encoded, waiting for an earlier copy of the same editor to land.
    Encoded(ImagePixels, Arc<[u8]>),
    /// On its way to the clipboard.
    Copying,
}

/// A follow under way.
#[derive(Debug)]
pub(super) struct Flight {
    pub(super) editor: u32,
    /// The clipboard's number while it holds the editor's image.
    pub(super) held: u32,
    /// The document drawn.
    pub(super) shown: Shown,
    /// The clipboard-only entry that follows the copy, with saving off.
    pub(super) keep: Option<EntryFollow>,
    /// It goes into the clipboard history: the editor closed.
    pub(super) listed: bool,
    /// The editor's close waits for the flatten.
    pub(super) closing: bool,
    pub(super) stage: Stage,
}

impl Flight {
    /// A follow of the document as `shown`, its output `area`, while the
    /// clipboard holds `held`.
    pub(super) fn new(editor: u32, held: u32, (shown, area): (Shown, VirtualRect)) -> Flight {
        Flight { editor, held, shown, keep: None, listed: false, closing: false, stage: Stage::Flattening(Flatten::new(area)) }
    }

    pub(super) fn flattening(&self) -> bool {
        matches!(self.stage, Stage::Flattening(_))
    }

    /// The document is now `shown`, its output `area`: a flatten of an
    /// older one starts again. Returns whether it did.
    pub(super) fn restart(&mut self, shown: &Shown, area: VirtualRect) -> bool {
        if !self.flattening() || self.shown.same(shown) {
            return false;
        }
        (self.shown, self.stage) = (shown.clone(), Stage::Flattening(Flatten::new(area)));
        true
    }
}

/// Editor `editor`'s first follow at `stage`, by index.
pub(super) fn first_at(flights: &[Flight], editor: u32, stage: impl Fn(&Stage) -> bool) -> Option<usize> {
    flights.iter().position(|flight| flight.editor == editor && stage(&flight.stage))
}

/// Editor `editor`'s follow ahead of the others came to `copy` and is gone:
/// the ones behind it take the clipboard's new number, or go when another
/// program took it. The next one ready to copy, by index.
pub(super) fn settle(flights: &mut Vec<Flight>, editor: u32, copy: FollowCopy) -> Option<usize> {
    match copy {
        FollowCopy::Copied(sequence) => flights.iter_mut().filter(|flight| flight.editor == editor).for_each(|flight| flight.held = sequence),
        FollowCopy::Taken => flights.retain(|flight| flight.editor != editor),
        FollowCopy::Failed => {}
    }
    let next = flights.iter().position(|flight| flight.editor == editor)?;
    matches!(flights[next].stage, Stage::Encoded(..)).then_some(next)
}

/// What editor `editor`'s copy of the document as `shown` sends back: its
/// landing, and, once the clipboard holds it, the image `kept` for the
/// clipboard-only entry. Nothing is kept of a copy the clipboard did not take.
pub(super) fn landing(editor: u32, copied: FollowCopy, shown: Shown, kept: Option<Kept>) -> Vec<(u32, Outside)> {
    let kept = kept.filter(|_| matches!(copied, FollowCopy::Copied(_)));
    let mut answers: Vec<(u32, Outside)> = kept.into_iter().map(|kept| (editor, Outside::Kept(kept))).collect();
    answers.push((editor, Outside::Landed(copied, shown)));
    answers
}
