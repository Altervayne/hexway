//! What the clipboard's follows come to: the image encoded by the worker
//! goes to the clipboard outside the handler, once any earlier copy of the
//! same editor has landed, and each landing moves the editor's clipboard
//! and the follows behind it on. A follow the worker failed, or lost, is
//! let go and the clipboard follows again on the next edit; it never ends
//! an output.

// -- Std Imports --
use std::rc::Rc;
use std::sync::Arc;

// -- Crate Imports --
use super::super::super::AppState;
use super::drive::Effect;
use super::follow_flight::{Stage, first_at, landing, settle};
use super::follow_state::{FollowCopy, Shown, follow_copy};
use super::noting::Kept;
use super::outside::Outside;
use crate::platform::{ImagePixels, SystemEvent, clipboard_sequence, copy_image, copy_image_unlisted};

impl AppState {
    /// The worker encoded editor `editor`'s follow as `png`, or failed: it
    /// goes to the clipboard once the copy ahead of it landed.
    pub(super) fn follow_encoded(&mut self, editor: u32, png: Option<Arc<[u8]>>) {
        let flights = &mut self.snap_editors.outputs.flights;
        let Some(index) = first_at(flights, editor, |stage| matches!(stage, Stage::Encoding(_))) else {
            return;
        };
        let Some(png) = png else {
            return self.follow_ended(Some(index), editor, FollowCopy::Failed, None);
        };
        let Stage::Encoding(image) = std::mem::replace(&mut flights[index].stage, Stage::Copying) else {
            return;
        };
        if first_at(flights, editor, |_| true) != Some(index) {
            flights[index].stage = Stage::Encoded(image, png);
            return;
        }
        self.copy_flight(index, image, png);
    }

    /// Every follow the worker was encoding is lost with it.
    pub(super) fn follows_lost(&mut self) {
        while let Some(index) = self.snap_editors.outputs.flights.iter().position(|flight| matches!(flight.stage, Stage::Encoding(_))) {
            let editor = self.snap_editors.outputs.flights[index].editor;
            self.follow_ended(Some(index), editor, FollowCopy::Failed, None);
        }
    }

    /// Put the follow at `index`, `image` encoded as `png`, on the clipboard
    /// outside the handler, while the clipboard still holds the editor's
    /// image; its clipboard-only entry keeps it only once the clipboard took it.
    fn copy_flight(&mut self, index: usize, image: ImagePixels, png: Arc<[u8]>) {
        let flight = &mut self.snap_editors.outputs.flights[index];
        flight.stage = Stage::Copying;
        let (editor, held, shown, listed) = (flight.editor, flight.held, flight.shown.clone(), flight.listed);
        let kept = flight.keep.take().map(|entry| Kept { entry, image: image.clone(), png: Arc::clone(&png) });
        let (owner, slot) = (self.host.handle(), Rc::clone(&self.snap_editors.outputs.outside));
        let poster = owner.worker_poster();
        let scheduled = owner.run_outside_handler(move || {
            let copy = || if listed { copy_image(owner, &image, &png) } else { copy_image_unlisted(owner, &image, &png) };
            let copied = follow_copy(held, clipboard_sequence, copy);
            slot.borrow_mut().extend(landing(editor, copied, shown, kept));
            let _ = poster.post_signal(SystemEvent::WorkResultsReady);
        });
        if let Err(error) = scheduled {
            eprintln!("hexway: the edited image could not be copied: {error}");
            self.follow_ended(Some(index), editor, FollowCopy::Failed, None);
        }
    }

    /// Editor `editor`'s copy of the document as `shown` landed as `copy`.
    /// One left alone because a copy the person asked for moved the number
    /// meanwhile did not lose the clipboard: the follows behind it go on.
    pub(super) fn follow_landed(&mut self, editor: u32, copy: FollowCopy, shown: Shown) -> Effect {
        let index = first_at(&self.snap_editors.outputs.flights, editor, |stage| matches!(stage, Stage::Copying));
        let held = index.map(|index| self.snap_editors.outputs.flights[index].held);
        let copy = match copy {
            FollowCopy::Taken if held == Some(clipboard_sequence()) => FollowCopy::Failed,
            copy => copy,
        };
        self.follow_ended(index, editor, copy, Some(shown));
        Effect::Quiet
    }

    /// Editor `editor`'s follow at `index` came to `copy`: the clipboard
    /// takes it, the follows behind it move on, and the next one encoded
    /// goes to the clipboard.
    pub(super) fn follow_ended(&mut self, index: Option<usize>, editor: u32, copy: FollowCopy, shown: Option<Shown>) {
        let flights = &mut self.snap_editors.outputs.flights;
        let listed = index.is_some_and(|index| flights.remove(index).listed);
        self.follow_copied(editor, copy, shown, listed);
        let flights = &mut self.snap_editors.outputs.flights;
        let Some(next) = settle(flights, editor, copy) else {
            return;
        };
        if let Stage::Encoded(image, png) = std::mem::replace(&mut flights[next].stage, Stage::Copying) {
            self.copy_flight(next, image, png);
        }
    }

    /// The copies of editor `editor`'s image the clipboard took since the
    /// last drain are heard now: its close reads what the clipboard holds.
    pub(super) fn hear_followed(&mut self, editor: u32) {
        let answers = std::mem::take(&mut *self.snap_editors.outputs.outside.borrow_mut());
        for (from, answer) in answers {
            match answer {
                Outside::Followed(copy, shown, listed) if from == editor => {
                    self.follow_copied(editor, copy, shown, listed);
                }
                answer => self.snap_editors.outputs.outside.borrow_mut().push((from, answer)),
            }
        }
    }

    /// What came of editor `editor`'s copy, the document as `shown`, `listed`
    /// in the clipboard history or kept out of it. A copy the clipboard took
    /// gives the follows under way its number.
    pub(super) fn follow_copied(&mut self, editor: u32, copy: FollowCopy, shown: Option<Shown>, listed: bool) -> Effect {
        let outputs = &mut self.snap_editors.outputs;
        if let FollowCopy::Copied(sequence) = copy {
            outputs.flights.iter_mut().filter(|flight| flight.editor == editor).for_each(|flight| flight.held = sequence);
        }
        if let Some(follow) = outputs.follows.iter_mut().find(|follow| follow.editor == editor) {
            follow.copied(copy, shown, listed);
        }
        Effect::Quiet
    }
}
