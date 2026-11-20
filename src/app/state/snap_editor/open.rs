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

// -- Crate Imports --
use super::super::AppState;
use super::super::settings_windows::centred_client;
use super::EditorInstance;
use crate::config::{hexsnap_state_path, load_editor_state};
use crate::platform::{Monitor, ScreenRectangle, WindowHandle};
use crate::render::{DpiScale, LogicalSize};
use crate::screen_tools::{CloseReason, VirtualPoint};
use crate::ui::copy::SNAP_EDITOR_TITLE;
use crate::ui::{EditorView, minimum_size, open_size};

/// What an editor opens on: the capture's size in pixels, and whether it
/// went to a file, which gives Done its two choices.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::app::state) struct EditorCapture {
    pub(in crate::app::state) size: (u32, u32),
    pub(in crate::app::state) saving: bool,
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
        let mut opened = None;
        for step in HAND_OFF_STEPS {
            match (step, opened) {
                (HandOffStep::CloseSession, _) => self.close_session_for_hand_off(),
                (HandOffStep::CreateHidden, _) => match self.create_snap_editor((work_area, dpi), pointer, capture) {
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
    ) -> Option<WindowHandle> {
        // The centring reads only the work area and the scale.
        let screen = Monitor { device_name: String::new(), bounds: work_area, work_area, is_primary: false, dpi };
        let scale = DpiScale::from_dots_per_inch(dpi);
        let room = LogicalSize { width: scale.physical_to_logical(work_area.width()), height: scale.physical_to_logical(work_area.height()) };
        let client = centred_client(&screen, open_size(capture.size, dpi, room));
        let state = load_editor_state(hexsnap_state_path().as_deref());
        let view = EditorView::restored(&state, capture.size, dpi, capture.saving);
        let title = self.catalog().text(SNAP_EDITOR_TITLE);
        let serial = self.snap_editors.take_serial();
        match EditorInstance::new(&self.render_device, (client, dpi), (title, serial), (pointer, view, minimum_size(room))) {
            Ok(editor) => {
                let window = editor.handle;
                self.snap_editors.open.push(editor);
                Some(window)
            }
            Err(error) => {
                eprintln!("hexway: the Hexsnap editor could not open: {error}");
                None
            }
        }
    }

    /// Show the editor `window` and ask for the foreground, once; its
    /// button joins Hexway's bar, asking for attention when refused.
    fn show_snap_editor(&mut self, window: WindowHandle) {
        window.show_normal();
        if !window.request_foreground() {
            eprintln!("hexway: Windows kept the foreground from the Hexsnap editor, so its button asks for attention");
            self.snap_editors.find_mut(window).into_iter().for_each(|editor| editor.refused = true);
        }
        self.sync_snap_editor(window);
        self.refresh_window_lists();
    }
}
