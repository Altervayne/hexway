//! Hexsnap's cut: a capture, or a Text-mode area to read, is cut from the
//! session's frozen frames and handed on, and the session ends, which gives
//! the focus back. The chip about the area shows on the screen holding its
//! middle. A Photo capture that opens the editor hands the session to it
//! instead: the editor comes forward on that screen while the overlay still
//! holds the foreground, and nothing is given back.

// -- Crate Imports --
use super::super::AppState;
use super::super::snap_editor::EditorCapture;
use super::overlay::OverlayInstance;
use super::session_host::Session;
use super::snap_chip_edit::opens_editor;
use super::snap_cut::{cut_image, hidden_app};
use crate::platform::ScreenRectangle;
use crate::screen_tools::{SessionInput, VirtualPoint, VirtualRect};

/// The overlay on the screen holding `region`'s middle, else the bar's.
fn holding_overlay(session: &Session, region: VirtualRect) -> Option<&OverlayInstance> {
    let middle = VirtualPoint { x: (region.left + region.right) / 2, y: (region.top + region.bottom) / 2 };
    let holder = session.overlays.iter().find(|overlay| overlay.screen().contains(middle));
    holder.or(session.overlays.get(session.bar_on))
}

/// The screen, with its DPI, the chip about `region` shows on.
fn chip_screen(session: &Session, region: VirtualRect) -> Option<(ScreenRectangle, u32)> {
    holding_overlay(session, region).map(|overlay| (overlay.bounds, overlay.dpi))
}

impl AppState {
    /// Cut `area` (every screen for `None`) from the frozen frames, hand it
    /// on, and end the session, which gives the focus back; with the editor
    /// to open, the editor takes the session's foreground instead.
    pub(super) fn capture_from_session(&mut self, area: Option<VirtualRect>) {
        let Some(session) = self.screen_tool.session.as_ref() else {
            return;
        };
        let screens = session.overlays.iter().map(|overlay| overlay.screen());
        let all = screens.reduce(|whole, screen| VirtualRect {
            left: whole.left.min(screen.left),
            top: whole.top.min(screen.top),
            right: whole.right.max(screen.right),
            bottom: whole.bottom.max(screen.bottom),
        });
        let region = area.or(all).unwrap_or(VirtualRect { left: 0, top: 0, right: 0, bottom: 0 });
        let hidden = hidden_app(&session.windows, region);
        let chip_screen = chip_screen(session, region);
        let editor = holding_overlay(session, region).map(|overlay| (overlay.work_area, overlay.dpi));
        let pointer = session.pointer;
        let capture = match cut_image(&session.frames, area) {
            Some(image) => {
                self.begin_capture(image.clone(), (hidden, false), chip_screen);
                let (serial, saving) = (self.screen_tool.snap_serial, self.screen_tool.snap.save);
                let pending = self.screen_tool.snap_pending.as_ref().filter(|pending| pending.serial == serial);
                let stem = pending.map(|pending| pending.stem.clone()).unwrap_or_default();
                let history = pending.and_then(|pending| pending.history.as_ref()).map(|note| note.id().clone());
                EditorCapture { image, saving, serial, stem, history, reopened: false }
            }
            None => {
                eprintln!("hexway: the capture held no pixel of any screen, so nothing was copied");
                return self.feed_session(SessionInput::Finished);
            }
        };
        // A capture the output worker refused is neither copied nor saved,
        // and its chip says so: no editor opens on it. Nor does one while
        // Quiet mode holds windows back, or past what an editor may hold:
        // the chip shows, with Edit where it can.
        let serial = self.screen_tool.snap_serial;
        let taken = self.screen_tool.snap_pending.as_ref().is_some_and(|pending| pending.serial == serial);
        let opens = opens_editor(self.screen_tool.snap.after, self.calm_now(), self.edit_offer(&capture.image));
        match editor.filter(|_| taken && opens) {
            Some(screen) => self.hand_off_to_editor(screen, pointer, capture),
            None => self.feed_session(SessionInput::Finished),
        }
    }

    /// The session closes for a hand-off: losing the foreground to the
    /// window it goes to no longer ends it, and its overlays stay until
    /// that window is in front.
    pub(in crate::app::state) fn close_session_for_hand_off(&mut self) {
        if let Some(session) = self.screen_tool.session.as_mut() {
            session.state.handle(SessionInput::HandedOn);
        }
    }

    /// Cut `area` from the frozen frames for its text to be read, and end
    /// the session, which gives the focus back.
    pub(super) fn recognize_from_session(&mut self, area: VirtualRect) {
        let Some(session) = self.screen_tool.session.as_ref() else {
            return;
        };
        let screen = chip_screen(session, area).map(|(screen, _)| screen);
        match cut_image(&session.frames, Some(area)) {
            Some(image) => self.begin_recognition(image, screen),
            None => eprintln!("hexway: the text area held no pixel of any screen, so nothing was read"),
        }
        self.feed_session(SessionInput::Finished);
    }
}
