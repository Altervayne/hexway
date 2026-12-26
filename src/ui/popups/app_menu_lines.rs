//! The lines of an app's own menus: what each carries besides its row, its
//! shortcut and its tick, and what the arrows do past a menu's own rows. A
//! line's row names it by its place among the lines the menu knows.

// -- Std Imports --
use std::rc::Rc;

// -- Crate Imports --
use super::app_menu::{GLYPH, GLYPH_INSET, ROW_END, SHORTCUT_GAP};
use super::flyout::WindowFlyout;
use super::flyout_events::FlyoutKey;
use super::flyout_kind::FlyoutKind;
use super::menu_action::MenuAction;
use super::rows::FlyoutRow;
use crate::render::theme::Palette;
use crate::render::{Error as RenderError, LogicalRect, RenderContext, TextAlignment, TextStyle};
use crate::ui::glyphs::glyph_edit::CHECK;
use crate::ui::start::StartKey;

/// What a line of an app's own menu shows besides its label.
#[derive(Clone, Default, PartialEq, Eq)]
pub struct AppLine {
    /// The app's own shortcut for it, as the app writes it.
    pub shortcut: Option<String>,
    pub ticked: bool,
}

/// Which way the arrows leave an app's menu for the one beside it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuWalk {
    Previous,
    Next,
}

impl WindowFlyout {
    /// The same menu, its rows carrying `lines`, its submenu's too. Returns
    /// whether they are others.
    pub fn set_app_lines(&mut self, lines: &Rc<Vec<AppLine>>) -> bool {
        let changed = self.app_lines != *lines;
        self.app_lines = Rc::clone(lines);
        if let Some(child) = self.child.as_deref_mut() {
            child.set_app_lines(lines);
        }
        changed
    }

    /// How many levels lie under the rows it shows now.
    pub fn depth(&self) -> usize {
        self.earlier.len()
    }

    /// Show `rows` in place of the rows shown, as a level under them: from its
    /// first row, marked when it is gone into `by_keyboard`.
    pub fn show_level(&mut self, rows: Vec<FlyoutRow>, by_keyboard: bool) {
        self.show_rows(rows);
        self.scroll = 0;
        self.selected = if by_keyboard { self.next_selectable(0, 1) } else { None };
    }

    /// Where `key` leaves this menu for, when it is one of an app's own: Left
    /// from its first level, Right from a row that opens nothing.
    pub fn walk_of(&self, key: FlyoutKey) -> Option<MenuWalk> {
        let FlyoutKey::Field { key, .. } = key else {
            return None;
        };
        let held = self.child().unwrap_or(self);
        match key {
            StartKey::Left if self.child.is_none() => Some(MenuWalk::Previous),
            StartKey::Right if !held.selected.is_some_and(|index| held.opens_submenu_at(index)) => Some(MenuWalk::Next),
            _ => None,
        }
    }

    /// What a row that does `action` carries as a line of an app's own menu.
    pub(super) fn app_line(&self, action: MenuAction) -> Option<&AppLine> {
        match action {
            MenuAction::AppLine(line) | MenuAction::AppSubmenu(line) if self.kind == FlyoutKind::AppMenu => self.app_lines.get(usize::from(line)),
            _ => None,
        }
    }

    /// Draw a line's tick in the glyphs' column and its shortcut at the end of
    /// `head`; returns where its label ends.
    pub(super) fn draw_app_line(
        &self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        (line, enabled, marked): (&AppLine, bool, bool),
        head: LogicalRect,
    ) -> Result<f32, RenderError> {
        let ink = |plain| if enabled { plain } else { palette.text_disabled };
        if line.ticked {
            let middle = (head.top + head.bottom) / 2.0;
            let left = head.left + GLYPH_INSET;
            let square = LogicalRect { left, top: middle - GLYPH / 2.0, right: left + GLYPH, bottom: middle + GLYPH / 2.0 };
            context.stroke_glyph(&CHECK, square, ink(palette.text_primary), self.finish())?;
        }
        let end = head.right - ROW_END;
        let Some(shortcut) = &line.shortcut else {
            return Ok(end);
        };
        let left = end - context.measure_text(shortcut, TextStyle::Caption).width.ceil();
        let quiet = if marked { palette.text_primary } else { palette.text_secondary };
        context.draw_text(shortcut, TextStyle::Caption, LogicalRect { left, right: end, ..head }, ink(quiet), TextAlignment::Leading)?;
        Ok(left - ROW_END)
    }

    /// What a line's shortcut adds to the width its label needs.
    pub(super) fn line_room(&self, action: MenuAction, measure: &dyn Fn(&str, TextStyle) -> f32) -> f32 {
        let shortcut = self.app_line(action).and_then(|line| line.shortcut.as_deref());
        shortcut.map_or(0.0, |text| SHORTCUT_GAP + measure(text, TextStyle::Caption).ceil())
    }
}
