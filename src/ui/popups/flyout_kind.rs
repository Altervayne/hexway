//! Which surface a window list surface is, and what that fixes: its width,
//! and its menu rows' height.

// -- Crate Imports --
use super::flyout::{MARGIN, WindowFlyout};
use super::rows::{PADDING, ROW, RowLook};
use crate::ui::motion::{HOVER, MENU, MotionToken, PANEL};

/// The Quick Link menu's rows, tighter than other menus', as Windows' own.
const QUICK_LINK_ROW: f32 = 32.0;
/// The rows of the menu of the window a top bar names, as an app's own menus.
const APP_MENU_ROW: f32 = 28.0;
/// A row of a menu that carries a jump list.
pub(super) const JUMP_ROW: f32 = 32.0;

/// Which surface this is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FlyoutKind {
    /// An app's windows.
    Picker,
    Menu,
    /// The slots that did not fit the bar.
    Overflow,
    /// A pinned app's name, for a button that does not draw it.
    Tip,
    /// The windows to make a hive of, and its name.
    Capture,
    /// A hive's name, colour and mode.
    Naming,
    /// A hive's members and what it does, from a hover.
    HiveCard,
    /// The bar's own menu, from a right-click away from its window buttons.
    BarMenu,
    /// Windows' Quick Link menu, from a right-click on Start or Win+X.
    QuickLink,
    /// The menu of the window a top bar names, from the name.
    AppMenu,
}

impl FlyoutKind {
    pub(super) fn width(self) -> f32 {
        match self {
            FlyoutKind::Menu | FlyoutKind::BarMenu | FlyoutKind::QuickLink | FlyoutKind::AppMenu => 240.0,
            FlyoutKind::Picker | FlyoutKind::Overflow => 280.0,
            FlyoutKind::Tip => super::preview_mode::TIP_WIDEST,
            FlyoutKind::Capture => 440.0,
            FlyoutKind::Naming => 280.0,
            FlyoutKind::HiveCard => 420.0,
        }
    }

    /// A menu row's height on this surface.
    pub(super) fn row_height(self) -> f32 {
        match self {
            FlyoutKind::QuickLink => QUICK_LINK_ROW,
            FlyoutKind::AppMenu => APP_MENU_ROW,
            _ => ROW,
        }
    }

    /// Whether the surface sizes to its words, as a menu does.
    pub(super) fn fits_words(self) -> bool {
        matches!(self, FlyoutKind::Menu | FlyoutKind::BarMenu | FlyoutKind::QuickLink | FlyoutKind::AppMenu)
    }

    /// Whether it opens under the cell it opens from, its leading edge on the
    /// cell's, and scrolls on a screen too short for it.
    pub fn hangs_from_cell(self) -> bool {
        matches!(self, FlyoutKind::QuickLink | FlyoutKind::AppMenu)
    }

    /// How the surface arrives and leaves: a panel for the picker, a hive's
    /// capture and naming; a menu for the menus, the overflow list and a
    /// hive's card; a fade for a tip.
    pub fn motion(self) -> MotionToken {
        match self {
            FlyoutKind::Picker | FlyoutKind::Capture | FlyoutKind::Naming => PANEL,
            FlyoutKind::Menu | FlyoutKind::BarMenu | FlyoutKind::QuickLink | FlyoutKind::AppMenu | FlyoutKind::Overflow | FlyoutKind::HiveCard => {
                MENU
            }
            FlyoutKind::Tip => HOVER,
        }
    }
}

impl WindowFlyout {
    /// How its rows sit: a menu hanging from its cell, taller than its
    /// `room`, scrolls its rows, whole, as many at once as fit.
    pub(super) fn row_look(&self) -> RowLook {
        let row = if self.jump_rows { JUMP_ROW } else { self.kind.row_height() };
        let Some(room) = self.room.filter(|_| self.kind.hangs_from_cell()) else {
            return RowLook { row, ..RowLook::LIST };
        };
        let all = RowLook { row, most_shown: usize::MAX, actions_scroll: false };
        let mut height = PADDING * 2.0;
        for (index, shown) in self.rows.iter().enumerate() {
            let (before, own) = shown.heights(false, index == 0, row);
            height += before + own;
            // The rows before this one are as many as fit.
            if height > room {
                return RowLook { row, most_shown: index.max(1), actions_scroll: true };
            }
        }
        all
    }

    /// The room the window keeps round its panel for the shadow, on every
    /// side.
    pub fn shadow_margin() -> f32 {
        MARGIN
    }

    /// The most a panel's height may be on its screen, or none, for its
    /// submenu too; a new room scrolls back to the marked row.
    pub fn fit_room(&mut self, room: Option<f32>) {
        if let Some(child) = self.child.as_deref_mut() {
            child.fit_room(room);
        }
        if self.room != room {
            self.room = room;
            self.scroll = 0;
            self.reveal_selected();
        }
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::FlyoutKind;
    use crate::ui::motion::{HOVER, MENU, PANEL};

    #[test]
    fn panels_settle_back_menus_fade_in_place_and_a_tip_only_fades() {
        for kind in [FlyoutKind::Picker, FlyoutKind::Capture, FlyoutKind::Naming] {
            assert_eq!(kind.motion(), PANEL, "{kind:?}");
        }
        let menus = [FlyoutKind::AppMenu, FlyoutKind::Menu, FlyoutKind::BarMenu, FlyoutKind::QuickLink, FlyoutKind::Overflow, FlyoutKind::HiveCard];
        for kind in menus {
            assert_eq!(kind.motion(), MENU, "{kind:?}");
        }
        assert_eq!(FlyoutKind::Tip.motion(), HOVER);
    }
}
