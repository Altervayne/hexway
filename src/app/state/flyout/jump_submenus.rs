//! The submenus of a menu carrying a jump list, each on the submenu window
//! as Win+X's is: a section's "{count} more" opens its rest beside the menu,
//! all of it the app's well, by a click, Enter, Right or the pointer's rest;
//! and a recent or frequent item's right-click, or the menu key on it, opens
//! its own on the panel's glass: Open, and
//! Remove from this list, which closes the whole menu before Windows takes
//! the item off. A right-click on a task or one of the app's own items does
//! nothing. Left or Esc closes a submenu alone.

// -- Crate Imports --
use super::super::AppState;
use super::jump_menu::jump_row;
use crate::render::LogicalPoint;
use crate::ui::copy::{JUMP_OPEN, JUMP_REMOVE};
use crate::ui::{FlyoutKind, FlyoutRow, MenuAction, WindowButtonHit};

impl AppState {
    /// Whether the open menu is a window button's that carries a jump list.
    pub(in crate::app::state) fn jump_menu_open(&self) -> bool {
        let menu = self.workers.jump_lists.as_ref().and_then(|jump| jump.menu.as_ref());
        let a_menu = self.flyout.flyout.as_ref().is_some_and(|flyout| flyout.kind() == FlyoutKind::Menu);
        self.flyout.visible
            && a_menu
            && menu.is_some_and(|(bar, key, _)| self.flyout.opened_for == Some((*bar, WindowButtonHit::Slot(*key))))
    }

    /// Whether the open menu has rows that open a submenu beside it.
    pub(in crate::app::state) fn menu_has_submenus(&self) -> bool {
        self.quick_link_open() || self.jump_menu_open() || self.entry_menu_open()
    }

    /// The pointer rested on a row that opens a submenu: open it.
    pub(in crate::app::state) fn open_rested_submenu(&mut self) {
        if self.quick_link_open() {
            return self.open_power_submenu(false);
        }
        let rows = self.flyout.flyout.as_ref().map(|flyout| flyout.rows());
        let rested = self.flyout.submenu.hover.0.and_then(|row| rows?.get(row));
        match rested {
            Some(FlyoutRow::Action { action: MenuAction::JumpMore(index), .. }) => self.open_jump_more(*index, false),
            Some(FlyoutRow::Action { action: MenuAction::AppSubmenu(line), .. }) => self.open_entry_submenu(*line, false),
            _ => {}
        }
    }

    /// Open the rest of a section, its "more" row `index`'s items, beside
    /// the menu, unless it is open; opened by the keyboard, its first row is
    /// marked.
    pub(in crate::app::state) fn open_jump_more(&mut self, index: u8, by_keyboard: bool) {
        let Some((_, _, menu)) = self.workers.jump_lists.as_ref().and_then(|jump| jump.menu.as_ref()) else {
            return;
        };
        let Some(places) = menu.more.get(usize::from(index)) else {
            return;
        };
        let rows = places
            .iter()
            .filter_map(|place| menu.items.get(usize::from(*place)).map(|shown| (place, shown)))
            .map(|(place, shown)| jump_row(MenuAction::JumpItem(*place), shown.item.title.clone()))
            .collect();
        let Some(flyout) = self.flyout.flyout.as_mut() else {
            return;
        };
        let Some(opener) = flyout.row_of(MenuAction::JumpMore(index)).filter(|opener| flyout.opener() != Some(*opener))
        else {
            return;
        };
        flyout.close_child();
        flyout.open_well_child(rows, opener, by_keyboard);
        self.place_and_draw_flyout();
    }

    /// A right-click at `at` on the menu, or on its submenu when `in_child`,
    /// or the menu key on the row marked where the keys go (`at` none): a
    /// recent or frequent item opens its own choices, beside the menu, or in
    /// place of a "more" submenu's rows, which Left or Esc bring back.
    /// Returns whether the menu carries a jump list, so it took the input.
    pub(in crate::app::state) fn open_jump_cascade(&mut self, at: Option<LogicalPoint>, in_child: bool) -> bool {
        if !self.jump_menu_open() {
            return false;
        }
        let catalog = self.catalog();
        let Some(menu) = self.flyout.flyout.as_ref() else {
            return true;
        };
        let in_child = in_child || (at.is_none() && menu.child().is_some());
        let Some(surface) = (if in_child { menu.child() } else { Some(menu) }) else {
            return true;
        };
        let row = match at {
            Some(point) => surface.hovered_row(point),
            None => surface.marked(),
        };
        let Some((row, place)) = row.and_then(|row| match surface.rows().get(row) {
            Some(FlyoutRow::Action { action: MenuAction::JumpItem(place), .. }) => Some((row, *place)),
            _ => None,
        }) else {
            return true;
        };
        // An item's own choices already show.
        let showing = surface.row_of(MenuAction::JumpRemove(place)).is_some();
        if showing || !self.shown_jump_item(place).is_some_and(|shown| shown.removable) {
            return true;
        }
        let rows = vec![
            jump_row(MenuAction::JumpItem(place), catalog.text(JUMP_OPEN).to_owned()),
            jump_row(MenuAction::JumpRemove(place), catalog.text(JUMP_REMOVE).to_owned()),
        ];
        let Some(menu) = self.flyout.flyout.as_mut() else {
            return true;
        };
        match menu.child_mut().filter(|_| in_child) {
            Some(child) => child.show_rows(rows),
            None => {
                menu.close_child();
                menu.open_child(rows, row, at.is_none());
            }
        }
        self.place_and_draw_flyout();
        true
    }

    /// Take the item at `place` off its app's list: the whole menu closes,
    /// then Windows is asked.
    pub(in crate::app::state) fn remove_jump_item(&mut self, place: u16) {
        let found = self.workers.jump_lists.as_ref().and_then(|jump| {
            let (_, _, menu) = jump.menu.as_ref()?;
            let shown = menu.items.get(usize::from(place)).filter(|shown| shown.removable)?;
            Some((menu.id.clone(), menu.app.clone(), shown.item.target.clone()))
        });
        self.close_flyout(true);
        if let Some((id, app, target)) = found {
            self.request_jump_removal(id, app, target);
        }
    }
}
