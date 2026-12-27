//! The clipboard following an editor's document. The capture's own copy
//! is kept out of the clipboard history once an editor opens on it, and
//! the clipboard then takes each committed edit: once it has rested a
//! second (three for a picture drawn in tiles), as the editor loses the
//! foreground (posted, so the change of foreground never waits on it), and
//! as it closes. It follows only while it still holds the editor's image:
//! its sequence number is read when it took it, and again before each
//! follow and right before the copy, and a clipboard another program took
//! is let go for good. A copy the person asked for counts as the editor's
//! image too. The document is drawn one part per turn (`follow_flight`);
//! a close waits for the drawing, never for the copy, and uses Done's own
//! drawing when Done closed it, or the still itself with nothing drawn on
//! it. Of these copies only the one made as the editor closes goes into the
//! clipboard history: the last edit, or, with nothing to follow, the same
//! image once more, unless a copy the person asked for put it there. What
//! the copies come to is taken in `follow_land`.

// -- Std Imports --
use std::cell::RefCell;
use std::rc::Rc;
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::super::super::AppState;
use super::super::super::timers::tool_timers::EDITOR_FOLLOW_TIMER;
use super::super::SnapEditors;
use super::super::edit_worker::{EditJob, EditRequest};
use super::super::flatten::is_tiled;
use super::follow_flight::{Flight, Stage, first_at};
use super::follow_state::{FOLLOW_IDLE, FOLLOW_IDLE_TILED, FollowCopy, FollowWhen, Shown};
use super::outside::Outside;
use crate::platform::{SystemCommand, SystemEvent, TimerId, WindowHandle, clipboard_sequence};
use crate::screen_tools::VirtualRect;

/// How long an edit of a picture of `area` rests before the clipboard takes it.
fn rest_of(area: VirtualRect) -> Duration {
    if is_tiled(area) { FOLLOW_IDLE_TILED } else { FOLLOW_IDLE }
}

/// The editor on a capture, for the capture's own copy.
pub(in crate::app::state) struct CaptureFollower {
    editor: u32,
    slot: Rc<RefCell<Vec<(u32, Outside)>>>,
}

impl CaptureFollower {
    /// The clipboard took the capture: the editor follows from its number now.
    pub(in crate::app::state) fn copied(&self) {
        self.slot.borrow_mut().push((self.editor, Outside::Followed(FollowCopy::Copied(clipboard_sequence()), None, false)));
    }
}

impl SnapEditors {
    /// The editor open on still `capture`, whose copy is then kept out of the
    /// clipboard history until it closes; none once it has closed.
    pub(in crate::app::state) fn capture_follower(&self, capture: u64) -> Option<CaptureFollower> {
        let editor = self.outputs.each.iter().find(|output| output.facts.capture == capture)?.editor;
        self.handle_of(editor)?;
        Some(CaptureFollower { editor, slot: Rc::clone(&self.outputs.outside) })
    }
}

impl AppState {
    /// The editor `window`'s document after a press or a key: a change the
    /// clipboard waits for starts the idle timer, and a follow still drawing
    /// an older document starts again.
    pub(super) fn see_editor_document(&mut self, window: WindowHandle) {
        let Some(instance) = self.snap_editors.find(window) else {
            return;
        };
        let (editor, shown, area) = (instance.serial, Shown::of(&instance.document), instance.document.output_area());
        let outputs = &mut self.snap_editors.outputs;
        outputs.flights.iter_mut().filter(|flight| flight.editor == editor).for_each(|flight| {
            flight.restart(&shown, area);
        });
        let follow = outputs.follows.iter_mut().find(|follow| follow.editor == editor);
        if follow.is_some_and(|follow| follow.see(shown, Instant::now())) {
            if let Err(error) = window.start_interval_timer(EDITOR_FOLLOW_TIMER, FOLLOW_IDLE) {
                eprintln!("hexway: the clipboard follows the edit only as the editor closes or goes behind: {error}");
            }
        }
    }

    /// The idle timer on `window`, when `timer` is it: the clipboard takes
    /// an edit that has rested, and the timer stops once none waits.
    pub(in crate::app::state) fn on_editor_follow_timer(&mut self, window: WindowHandle, timer: TimerId) -> bool {
        let found = self.snap_editors.find(window).filter(|_| timer == EDITOR_FOLLOW_TIMER);
        let Some((editor, area)) = found.map(|instance| (instance.serial, instance.document.output_area())) else {
            return false;
        };
        self.follow_clipboard(editor, FollowWhen::Idle { now: Instant::now(), rest: rest_of(area) });
        if !self.snap_editors.outputs.follows.iter().any(|follow| follow.editor == editor && follow.waits()) {
            window.stop_timer(EDITOR_FOLLOW_TIMER);
        }
        true
    }

    /// The foreground moved: each editor behind is followed by the next
    /// work drain.
    pub(in crate::app::state) fn ask_clipboard_follows(&mut self) {
        let SnapEditors { open, outputs, .. } = &mut self.snap_editors;
        let mut asked = false;
        for follow in outputs.follows.iter_mut().filter(|follow| follow.waits()) {
            follow.deactivated = open.iter().any(|editor| editor.serial == follow.editor && !editor.handle.is_foreground());
            asked |= follow.deactivated;
        }
        if asked {
            if let Err(error) = self.host.handle().worker_poster().post_signal(SystemEvent::WorkResultsReady) {
                eprintln!("hexway: the clipboard does not follow the editor that went behind: {error}");
            }
        }
    }

    /// The editor `window` asks to close: the clipboard takes its last
    /// edit, behind a follow of an older one on its way, or lists the image
    /// it holds when its history was kept from it. Returns whether the
    /// close waits for the drawing, which asks for it again once drawn.
    pub(in crate::app::state) fn follow_clipboard_closing(&mut self, window: WindowHandle) -> bool {
        window.stop_timer(EDITOR_FOLLOW_TIMER);
        let Some(instance) = self.snap_editors.find(window) else {
            return false;
        };
        let (editor, shown, area) = (instance.serial, Shown::of(&instance.document), instance.document.output_area());
        let bare = instance.document.marks().is_empty() && instance.document.crop().is_none();
        let still = bare.then(|| instance.base.clone());
        self.hear_followed(editor);
        let outputs = &mut self.snap_editors.outputs;
        let done = outputs.closed.iter().position(|(held, _, _)| *held == editor).map(|index| outputs.closed.remove(index));
        let Some(follow) = outputs.follows.iter_mut().find(|follow| follow.editor == editor) else {
            return false;
        };
        follow.see(shown.clone(), Instant::now());
        if let Some(index) = first_at(&outputs.flights, editor, |stage| matches!(stage, Stage::Flattening(_))) {
            let flight = &mut outputs.flights[index];
            flight.restart(&shown, area);
            (flight.listed, flight.closing) = (true, true);
            return self.step_follow(editor);
        }
        let edited = follow.waits();
        let held = match outputs.flights.iter_mut().rev().find(|flight| flight.editor == editor) {
            // A copy already handed to the clipboard keeps the mark it went with.
            Some(flight) if flight.shown.same(&shown) && (flight.listed || !matches!(flight.stage, Stage::Copying)) => {
                flight.listed = true;
                return false;
            }
            Some(_) => follow.held(),
            None => follow.due(FollowWhen::Closing, clipboard_sequence()),
        };
        let Some(held) = held else {
            return false;
        };
        let mut flight = Flight::new(editor, held, (shown.clone(), area));
        // The entry already keeps an image listed with nothing changed.
        let keep = if edited { self.kept_follow(editor) } else { None };
        (flight.keep, flight.listed, flight.closing) = (keep, true, true);
        let drawn = done.filter(|(_, _, drawn)| drawn.same(&shown)).map(|(_, image, _)| image);
        match drawn.or(still) {
            Some(image) => {
                flight.stage = Stage::Encoding(image);
                self.snap_editors.outputs.flights.push(flight);
                self.encode_follow(editor);
                false
            }
            None => {
                self.snap_editors.outputs.flights.push(flight);
                self.step_follow(editor)
            }
        }
    }

    /// The editor `window` closes as Hexway quits: the clipboard takes its
    /// last edit as `follow_clipboard_closing` has it, a drawing it waits
    /// for drawn whole now, as the quit starts, then handed on.
    pub(in crate::app::state) fn follow_clipboard_quitting(&mut self, window: WindowHandle) {
        if !self.follow_clipboard_closing(window) {
            return;
        }
        let Some(editor) = self.snap_editors.find(window).map(|instance| instance.serial) else {
            return;
        };
        let flights = self.snap_editors.outputs.flights.iter_mut();
        flights.filter(|flight| flight.editor == editor).for_each(|flight| flight.closing = false);
        while self.step_follow(editor) {}
    }

    /// Follow each editor that went behind, and draw the next part of each
    /// follow under way.
    pub(super) fn run_clipboard_follows(&mut self) {
        let follows = self.snap_editors.outputs.follows.iter_mut();
        let behind: Vec<u32> = follows.filter_map(|follow| std::mem::take(&mut follow.deactivated).then_some(follow.editor)).collect();
        behind.into_iter().for_each(|editor| self.follow_clipboard(editor, FollowWhen::Deactivated));
        let drawing: Vec<u32> = self.snap_editors.outputs.flights.iter().filter(|flight| flight.flattening()).map(|flight| flight.editor).collect();
        drawing.into_iter().for_each(|editor| {
            self.step_follow(editor);
        });
    }

    /// Have the clipboard take editor `editor`'s document for `when`, when it
    /// is due and no output is under way.
    fn follow_clipboard(&mut self, editor: u32, when: FollowWhen) {
        let Some(instance) = self.snap_editors.open.iter().find(|instance| instance.serial == editor) else {
            return;
        };
        let (shown, area) = (Shown::of(&instance.document), instance.document.output_area());
        let outputs = &mut self.snap_editors.outputs;
        let busy = outputs.each.iter().any(|output| output.editor == editor && output.busy());
        let Some(follow) = outputs.follows.iter_mut().find(|follow| follow.editor == editor) else {
            return;
        };
        follow.see(shown.clone(), Instant::now());
        if busy {
            return;
        }
        let Some(held) = follow.due(when, clipboard_sequence()) else {
            return;
        };
        let mut flight = Flight::new(editor, held, (shown, area));
        flight.keep = self.kept_follow(editor);
        self.snap_editors.outputs.flights.push(flight);
        self.step_follow(editor);
    }

    /// Draw the next part of editor `editor`'s follow; once whole, the
    /// worker encodes it and a close that waited for it is asked again.
    /// Returns whether it is still drawing.
    fn step_follow(&mut self, editor: u32) -> bool {
        let SnapEditors { open, outputs, .. } = &mut self.snap_editors;
        let Some(index) = first_at(&outputs.flights, editor, |stage| matches!(stage, Stage::Flattening(_))) else {
            return false;
        };
        let Some(instance) = open.iter().find(|instance| instance.serial == editor) else {
            outputs.flights.remove(index);
            return false;
        };
        let Stage::Flattening(flatten) = &mut outputs.flights[index].stage else {
            return false;
        };
        let stepped = (!self.render_device_lost).then(|| flatten.step(&self.render_device, &instance.document, instance.base_still()));
        let (window, closing) = (instance.handle, outputs.flights[index].closing);
        let drawn = match stepped {
            None => {
                eprintln!("hexway: the render device is lost, so the edited image was not drawn for the clipboard");
                None
            }
            Some(Ok(None)) => match self.host.handle().worker_poster().post_signal(SystemEvent::WorkResultsReady) {
                Ok(()) => return true,
                Err(error) => {
                    eprintln!("hexway: the next part of the edited image could not be asked for the clipboard: {error}");
                    None
                }
            },
            Some(Ok(Some(image))) => Some(image),
            Some(Err(error)) => {
                eprintln!("hexway: the edited image was not drawn for the clipboard ({error})");
                None
            }
        };
        let encoded = match drawn {
            Some(image) => {
                self.snap_editors.outputs.flights[index].stage = Stage::Encoding(image);
                self.encode_follow(editor)
            }
            None => {
                self.follow_ended(Some(index), editor, FollowCopy::Failed, None);
                false
            }
        };
        if closing {
            // A close that waited asks again, and does not follow again after a failure.
            if !encoded {
                self.snap_editors.outputs.follows.retain(|follow| follow.editor != editor);
            }
            window.post_system_command(SystemCommand::Close);
        }
        false
    }

    /// Hand editor `editor`'s follow just drawn to the worker to encode.
    /// Returns whether the worker took it.
    fn encode_follow(&mut self, editor: u32) -> bool {
        let flights = &self.snap_editors.outputs.flights;
        let Some(index) = flights.iter().rposition(|flight| flight.editor == editor && matches!(flight.stage, Stage::Encoding(_))) else {
            return false;
        };
        let Stage::Encoding(image) = &flights[index].stage else {
            return false;
        };
        let request = EditRequest { editor, job: EditJob::Follow(image.clone()), entry: None };
        let taken = self.request_snap_edit(request);
        if !taken {
            self.follow_ended(Some(index), editor, FollowCopy::Failed, None);
        }
        taken
    }
}
