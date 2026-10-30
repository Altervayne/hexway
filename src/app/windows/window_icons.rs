//! A window's own icon, as the keys that ask for it know it: each tracked
//! window carries a revision that moves whenever it redraws, so an icon it
//! changed is read again under a new key rather than served from the device's
//! old one.

// -- Crate Imports --
use super::model::{WindowEntry, WindowModel};
use crate::platform::ForeignWindow;
use crate::ui::IconOf;

impl WindowEntry {
    /// The window's own icon as it is now.
    pub(in crate::app) fn icon_of(&self) -> IconOf {
        IconOf::Window {
            bits: self.bits(),
            process_id: self.window().process_id(),
            revision: self.icon_revision,
            earlier: Box::default(),
        }
    }
}

impl WindowModel {
    /// The window with `bits` redrew: its icon may have changed. Returns
    /// whether it is tracked.
    pub(in crate::app) fn redrawn(&mut self, bits: isize) -> bool {
        let Some(entry) = self.entries.iter_mut().find(|entry| entry.bits() == bits) else {
            return false;
        };
        entry.icon_revision = entry.icon_revision.wrapping_add(1);
        true
    }

    /// `window`'s own icon as it is now; the first revision's for a window
    /// not tracked.
    pub(in crate::app) fn icon_of(&self, window: ForeignWindow) -> IconOf {
        self.entry_of(window).map_or_else(
            || IconOf::Window { bits: window.bits(), process_id: window.process_id(), revision: 0, earlier: Box::default() },
            WindowEntry::icon_of,
        )
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use crate::app::windows::model::WindowModel;
    use crate::app::windows::model_tests::entry_of;
    use crate::platform::{ForeignWindow, ProcessFacts, WindowFlags, WindowReading};
    use crate::ui::IconOf;

    fn model_with(bits: isize, process_id: u32) -> WindowModel {
        let reading = WindowReading {
            window: ForeignWindow::for_test(bits, process_id),
            cloaked: false,
            title: String::new(),
            class_name: String::new(),
            flags: WindowFlags::default(),
            screen: None,
        };
        let mut model = WindowModel::default();
        model.take_reading(reading, &mut |_| ProcessFacts { image_path: "a.exe".to_owned(), start_time: 1 });
        model
    }

    #[test]
    fn a_redraw_moves_the_window_s_icon_revision_and_so_its_icon() {
        let mut model = model_with(5, 100);
        let window = ForeignWindow::for_test(5, 100);
        let first = model.icon_of(window);
        assert_eq!(model.entry(5).map(|entry| entry.icon_revision), Some(0), "starts at zero");
        assert_eq!(first, model.icon_of(window), "unchanged until it redraws");
        assert!(model.redrawn(5));
        assert_eq!(model.entry(5).map(|entry| entry.icon_revision), Some(1));
        assert_ne!(first, model.icon_of(window), "the icon the keys follow moved");
        assert!(!model.redrawn(6), "an untracked window has no revision");
    }

    #[test]
    fn the_revision_wraps_and_an_entry_names_its_own_icon() {
        let mut entry = entry_of(9, "a.exe");
        entry.icon_revision = u32::MAX;
        assert_eq!(entry.icon_of(), IconOf::Window { bits: 9, process_id: 10, revision: u32::MAX, earlier: Box::default() });
        let mut model = model_with(9, 10);
        for _ in 0..3 {
            model.redrawn(9);
        }
        assert_eq!(model.entry(9).map(|entry| entry.icon_revision), Some(3));
    }
}
