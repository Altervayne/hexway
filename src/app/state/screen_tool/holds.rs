//! What holds still while a screen tool is open, from its trigger to its
//! close. The bars' appbar re-asserts are held, as a display settle holds
//! them, since one would lift a bar over the overlays. A popped-out bar
//! neither slides out nor hides. The bars do not step back into the top-most
//! band either: the overlay in front covers its screen, and the shell may
//! say a fullscreen app closed while one it held is still under the frozen
//! frame. Whatever the shell lifted anyway, the overlays rise above again.

// -- Crate Imports --
use super::super::AppState;
use crate::platform::{BandCause, Foreground, foreground, hold_appbar_reasserts};
use crate::screen_tools::CloseReason;

impl AppState {
    /// The trigger: hold the bars' re-asserts.
    pub(super) fn hold_bars_for_screen_tool(&mut self) {
        hold_appbar_reasserts(true);
    }

    /// The session ended or never opened: the re-asserts go on again unless
    /// a display settle still holds them, the chips hidden for it show again,
    /// the bars follow the window in front, a
    /// popped-out bar the pointer left may hide, and an editor that asked
    /// for a pick hears how it `ended`: none when its grab never opened.
    pub(super) fn release_screen_tool_holds(&mut self, ended: Option<CloseReason>) {
        self.end_ink_pick(ended);
        if !self.topology_settling {
            hold_appbar_reasserts(false);
        }
        self.show_hidden_chips();
        self.follow_fullscreen(BandCause::ScreenToolClosed);
        self.release_pop_holds();
    }

    /// The window in front changed, or a fullscreen app came or went, while
    /// a screen tool holds the bars: a foreground another app took ends the
    /// session, and otherwise the overlays rise over any bar the shell
    /// lifted.
    pub(in crate::app::state) fn keep_overlays_on_top(&mut self) {
        let Some(session) = self.screen_tool.session.as_ref() else {
            return;
        };
        let in_front = session.overlays.iter().any(|overlay| overlay.handle.is_foreground());
        if session.activated && !in_front && matches!(foreground(), Foreground::Window(_)) {
            return self.end_screen_tool(CloseReason::FocusLost);
        }
        for overlay in &session.overlays {
            overlay.handle.move_to(overlay.bounds);
        }
    }
}
