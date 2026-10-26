//! A menu's rows swapped in place for a deeper level, such as the watch's
//! choices, and brought back by a Back row or Esc, one level at a time; Esc
//! on the menu's own rows closes it.

// -- Crate Imports --
use super::flyout::WindowFlyout;
use super::rows::FlyoutRow;

impl WindowFlyout {
    /// Show `rows` in place of the rows shown, which Back or Esc bring back.
    pub fn show_rows(&mut self, rows: Vec<FlyoutRow>) {
        self.earlier.push(self.rows.clone());
        self.set_rows(rows);
    }

    /// Bring back the rows shown before the last `show_rows`; false on the
    /// menu's own rows.
    pub fn go_back(&mut self) -> bool {
        let Some(rows) = self.earlier.pop() else {
            return false;
        };
        self.set_rows(rows);
        true
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::super::flyout::FlyoutKind;
    use super::super::flyout_events::FlyoutKey;
    use super::{FlyoutRow, WindowFlyout};
    use crate::config::BarStyle;
    use crate::locale::Catalog;
    use crate::ui::MenuAction;

    fn row(action: MenuAction, label: &str) -> FlyoutRow {
        FlyoutRow::Action {
            action,
            label: label.to_owned(),
            note: None,
            separated: false,
            confirm: None,
            access: None,
        }
    }

    #[test]
    fn esc_goes_back_one_level_then_closes() {
        let menu = vec![row(MenuAction::PinToBar, "Pin"), row(MenuAction::Watch, "Watch...")];
        let mut flyout = WindowFlyout::new(FlyoutKind::Menu, menu.clone(), BarStyle::Premium, None, Catalog::english());
        flyout.show_rows(vec![row(MenuAction::WatchBack, "Back")]);
        flyout.show_rows(vec![row(MenuAction::WatchUntilCloses(7), "Until it closes")]);
        let back = flyout.on_key(FlyoutKey::Escape);
        assert!(back.redraw && !back.dismiss);
        assert_eq!(flyout.rows(), [row(MenuAction::WatchBack, "Back")]);
        assert!(flyout.go_back(), "the Back row's way");
        assert_eq!(flyout.rows(), menu.as_slice());
        assert!(flyout.on_key(FlyoutKey::Escape).dismiss);
    }
}
