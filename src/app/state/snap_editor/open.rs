//! Opening a Hexsnap editor from Hexsnap's overlay, in the one order that
//! leaves it in front with the keyboard. At the shot the overlay holds the
//! foreground (a click or the hotkey gave it), and that right goes with the
//! overlay. So the session closes first, and its focus is never given back,
//! which would hand the right to the app under it; the editor is made
//! hidden, draws its first frame, shows and asks for the foreground while
//! the overlay still holds it; only then do the overlays go. Showing and
//! taking the foreground inside a handler loses the activation and size
//! messages they send, so nothing waits on them: the size is read back after
//! the show. A refused foreground is never asked for again: the editor's
//! button on Hexway's bar asks for attention instead, beside the flash
//! Windows gives its own taskbar.

// -- Std Imports --
use std::path::PathBuf;

// -- Crate Imports --
use super::super::AppState;
use super::super::settings_windows::centred_client;
use super::output::Facts;
use super::{EditorInstance, SnapEditors};
use crate::config::module_history::EntryId;
use crate::config::{hexsnap_state_path, load_editor_state};
use crate::platform::{ImagePixels, Monitor, ScreenRectangle, WindowHandle};
use crate::render::{DpiScale, LogicalSize};
use crate::screen_tools::{CloseReason, Document, PixelLedger, Refusal, VirtualPoint};
use crate::ui::copy::{EDITOR_INTRODUCED, SNAP_EDITOR_TITLE};
use crate::ui::{EditorView, minimum_size, open_size};

/// What an editor opens on: the capture's pixels, whether it went to a
/// file, which gives Done its two choices, and what its output follows: the
/// still's serial, the name it is saved under and its history entry.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::app::state) struct EditorCapture {
    pub(in crate::app::state) image: ImagePixels,
    pub(in crate::app::state) saving: bool,
    pub(in crate::app::state) serial: u64,
    pub(in crate::app::state) stem: String,
    pub(in crate::app::state) history: Option<EntryId>,
    /// The still is an earlier capture opened again from the history, not
    /// the one just taken: its edits are never written without being asked
    /// for, and closing or quitting treats it as older work.
    pub(in crate::app::state) reopened: bool,
}

/// One step of handing a capture, already cut, copied and on its way to
/// its file, from Hexsnap's overlay to its editor.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum HandOffStep {
    /// The session closes: losing the foreground no longer ends it, and
    /// its overlays stay.
    CloseSession,
    /// The editor is made, hidden, centred on the capture's screen.
    CreateHidden,
    DrawFirstFrame,
    /// It shows and asks for the foreground the overlay still holds.
    ShowInFront,
    /// The overlays go, and the focus goes back to nothing.
    DropOverlays,
}

/// The hand-off's steps, in order.
const HAND_OFF_STEPS: [HandOffStep; 5] = [
    HandOffStep::CloseSession,
    HandOffStep::CreateHidden,
    HandOffStep::DrawFirstFrame,
    HandOffStep::ShowInFront,
    HandOffStep::DropOverlays,
];

impl SnapEditors {
    /// The pixels the open editors' stills hold, against the shared cap.
    pub(in crate::app::state) fn ledger(&self) -> PixelLedger {
        let mut ledger = PixelLedger::new();
        for editor in &self.open {
            // Stills already open were claimed once; one past the cap cannot recur.
            let _ = ledger.claim(editor.base.width(), editor.base.height());
        }
        ledger
    }
}

impl AppState {
    /// Hand the session's capture on to a new editor centred in
    /// `work_area`, on a screen of `dpi`, the confirming input having left
    /// the pointer at `pointer`. An editor that cannot open ends the
    /// session as any capture does, the focus going back.
    pub(in crate::app::state) fn hand_off_to_editor(
        &mut self,
        (work_area, dpi): (ScreenRectangle, u32),
        pointer: Option<VirtualPoint>,
        capture: EditorCapture,
    ) {
        let (mut opened, mut capture) = (None, Some(capture));
        for step in HAND_OFF_STEPS {
            match (step, opened) {
                (HandOffStep::CloseSession, _) => self.close_session_for_hand_off(),
                (HandOffStep::CreateHidden, _) => match capture.take().and_then(|capture| self.create_snap_editor((work_area, dpi), pointer, capture, true)) {
                    Some(window) => opened = Some(window),
                    None => return self.end_screen_tool(CloseReason::Finished),
                },
                (HandOffStep::DrawFirstFrame, Some(window)) => self.draw_snap_editor(window),
                (HandOffStep::ShowInFront, Some(window)) => self.show_snap_editor(window),
                (HandOffStep::DrawFirstFrame | HandOffStep::ShowInFront, None) => {}
                (HandOffStep::DropOverlays, _) => self.end_screen_tool(CloseReason::HandedOn),
            }
        }
    }

    /// A new editor, hidden, centred in `work_area` at the size its capture
    /// asks for and armed as the last one left it: its window, once made.
    fn create_snap_editor(
        &mut self,
        (work_area, dpi): (ScreenRectangle, u32),
        pointer: Option<VirtualPoint>,
        capture: EditorCapture,
        handed_off: bool,
    ) -> Option<WindowHandle> {
        let size = (capture.image.width(), capture.image.height());
        if self.snap_editors.ledger().claim(size.0, size.1) == Err(Refusal::Ledger) {
            eprintln!("hexway: the open Hexsnap editors hold too many pixels for a still of {} x {}", size.0, size.1);
            return None;
        }
        let document = match Document::new(size.0, size.1) {
            Ok(document) => document,
            Err(refusal) => {
                eprintln!("hexway: the Hexsnap editor does not open a still of {} x {} pixels: {refusal:?}", size.0, size.1);
                return None;
            }
        };
        // The centring reads only the work area and the scale.
        let screen = Monitor { device_name: String::new(), bounds: work_area, work_area, is_primary: false, dpi };
        let scale = DpiScale::from_dots_per_inch(dpi);
        let room = LogicalSize { width: scale.physical_to_logical(work_area.width()), height: scale.physical_to_logical(work_area.height()) };
        let client = centred_client(&screen, open_size(size, dpi, room));
        let state = load_editor_state(hexsnap_state_path().as_deref());
        let mut view = EditorView::restored(&state, size, dpi, capture.saving);
        let introduce = self.snap_editors.introduction_due(&state, handed_off);
        if introduce {
            view.set_outcome(Some((self.catalog().text(EDITOR_INTRODUCED).to_owned(), false)));
        }
        let title = self.catalog().text(SNAP_EDITOR_TITLE);
        let serial = self.snap_editors.take_serial();
        let facts = Facts { capture: capture.serial, saving: capture.saving, stem: capture.stem, history: capture.history, reopened: capture.reopened };
        let entry = facts.history.clone();
        let still = (document, capture.image);
        if let Err(error) = self.render_device.upload_big_image(EditorInstance::key_of(serial), &still.1) {
            eprintln!("hexway: the Hexsnap editor could not hold its still: {error}");
            return None;
        }
        match EditorInstance::new(&self.render_device, (client, dpi), (title, serial), (pointer, view, minimum_size(room)), still) {
            Ok(editor) => {
                let window = editor.handle;
                self.snap_editors.open.push(editor);
                if introduce {
                    self.snap_editors.introduction_carried(serial);
                }
                if let Some(id) = entry {
                    self.entry_edits.note(id, serial, &self.snap_editors);
                }
                self.follow_editor_output(serial, facts);
                Some(window)
            }
            Err(error) => {
                self.render_device.release_big_image(EditorInstance::key_of(serial));
                eprintln!("hexway: the Hexsnap editor could not open: {error}");
                None
            }
        }
    }

    /// Open an editor on a still read from a file or the history's kept
    /// image, centred in `work_area` on a screen of `dpi`, with no capture
    /// overlay to hand on from. `saved` is its file, when it has one: the
    /// editor reads what the file is now before Done may write over it.
    /// Whether an editor opened.
    pub(in crate::app::state) fn open_editor_on_still(&mut self, (work_area, dpi): (ScreenRectangle, u32), capture: EditorCapture, saved: Option<PathBuf>) -> bool {
        let serial = capture.serial;
        let Some(window) = self.create_snap_editor((work_area, dpi), None, capture, false) else {
            return false;
        };
        self.draw_snap_editor(window);
        self.show_snap_editor(window);
        self.editor_capture_reached(serial, saved);
        true
    }

    /// Show the editor `window` and ask for the foreground, once; its
    /// button joins Hexway's bar, asking for attention when refused.
    pub(super) fn show_snap_editor(&mut self, window: WindowHandle) {
        window.show_normal();
        let shown = self.snap_editors.find(window).map(|editor| editor.serial);
        if shown.is_some_and(|serial| self.snap_editors.introduction_shown(serial)) {
            self.keep_editor_introduced();
        }
        if !window.request_foreground() {
            eprintln!("hexway: Windows kept the foreground from the Hexsnap editor, so its button asks for attention");
            self.snap_editors.find_mut(window).into_iter().for_each(|editor| editor.refused = true);
        }
        self.sync_snap_editor(window);
        self.refresh_window_lists();
    }

    /// Follow the size and scale the editor `window` reports now, then draw:
    /// a show from inside a handler loses its own size message.
    pub(in crate::app::state) fn sync_snap_editor(&mut self, window: WindowHandle) {
        if window.is_minimized() {
            return;
        }
        self.on_snap_editor_resize(window, window.client_size(), window.dpi());
    }
}
