//! Hexsnap's remembered snapping mode: what the bar's magnet button and S turn
//! off or on, what the settings row stores, and how Ctrl inverts it for a
//! drawn, moved or resized area (`magnetism`). A change of mode is kept in
//! the tool for the session; the app writes it to the settings.

// -- Crate Imports --
use super::super::magnetism::effective_snapping;
use super::capture_kinds::Held;
use super::snap_tool::SnapTool;

impl SnapTool {
    /// The remembered snapping mode, which Ctrl inverts for a gesture.
    pub fn snapping(&self) -> bool {
        self.snapping
    }

    /// Start from the remembered mode `snapping`, as the settings hold it.
    pub fn with_snapping(mut self, snapping: bool) -> SnapTool {
        self.snapping = snapping;
        self
    }

    /// Turn the remembered mode off, or on again; returns the new mode.
    pub fn toggle_snapping(&mut self) -> bool {
        self.snapping = !self.snapping;
        self.snapping
    }

    /// Whether a gesture made with `held` snaps: the remembered mode, inverted
    /// by Ctrl.
    pub(super) fn snaps(&self, held: Held) -> bool {
        effective_snapping(self.snapping, held.control)
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::super::capture_kinds::{Held, SnapKind, SnapMode, SnapOffer};
    use super::super::snap_tool::SnapTool;

    fn tool() -> SnapTool {
        SnapTool::new(SnapKind::Photo, SnapMode::Region, SnapOffer { screens: 1, text: true, video: false }, 0)
    }

    #[test]
    fn snapping_starts_on_and_follows_the_mode_the_settings_hold() {
        assert!(tool().snapping(), "on unless the settings say otherwise");
        assert!(!tool().with_snapping(false).snapping());
    }

    #[test]
    fn ctrl_inverts_the_remembered_mode_for_a_gesture_and_the_toggle_keeps_the_mode() {
        let (plain, control) = (Held { control: false, space: false }, Held { control: true, space: false });
        let mut tool = tool();
        assert_eq!((tool.snaps(plain), tool.snaps(control)), (true, false), "on: Ctrl skips");
        assert!(!tool.toggle_snapping());
        assert_eq!((tool.snaps(plain), tool.snaps(control)), (false, true), "off: Ctrl snaps once");
        assert!(!tool.snapping(), "Ctrl never changed the mode");
        assert!(tool.toggle_snapping());
    }
}
