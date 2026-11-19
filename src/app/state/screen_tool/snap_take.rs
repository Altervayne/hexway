//! Hexsnap's cut: a capture, or a Text-mode area to read, is cut from the
//! session's frozen frames and handed on, and the session ends, which gives
//! the focus back. The chip about the area shows on the screen holding its
//! middle.

// -- Crate Imports --
use super::super::AppState;
use super::session_host::Session;
use super::snap_cut::{cut_image, hidden_app};
use crate::platform::ScreenRectangle;
use crate::screen_tools::{SessionInput, VirtualPoint, VirtualRect};

/// The screen, with its DPI, the chip about `region` shows on: the one
/// holding its middle, else the one the bar is on.
fn chip_screen(session: &Session, region: VirtualRect) -> Option<(ScreenRectangle, u32)> {
    let middle = VirtualPoint { x: (region.left + region.right) / 2, y: (region.top + region.bottom) / 2 };
    let holder = session.overlays.iter().find(|overlay| overlay.screen().contains(middle));
    holder.or(session.overlays.get(session.bar_on)).map(|overlay| (overlay.bounds, overlay.dpi))
}

impl AppState {
    /// Cut `area` (every screen for `None`) from the frozen frames, hand it
    /// on, and end the session, which gives the focus back.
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
        match cut_image(&session.frames, area) {
            Some(image) => self.begin_capture(image, (hidden, false), chip_screen),
            None => eprintln!("hexway: the capture held no pixel of any screen, so nothing was copied"),
        }
        self.feed_session(SessionInput::Finished);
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
