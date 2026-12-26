//! The menu of the window a top bar names: put it back to its own size,
//! minimize or maximize it, snap it to a half of its screen, move it to
//! another screen, close it. A row that cannot act in the window's state is
//! disabled; a move shows for each other screen connected, so none with one
//! screen. A window that refuses Hexway or is not responding says so above
//! the rows it takes away. Each row carries its glyph and, at its end,
//! Windows' own shortcut for the same.

// -- Crate Imports --
use super::flyout::WindowFlyout;
use super::menu_action::MenuAction;
use super::rows::FlyoutRow;
use crate::locale::{Catalog, TextKey};
use crate::render::theme::Palette;
use crate::render::{Error as RenderError, Glyph, LogicalRect, RenderContext, TextAlignment, TextStyle};
use crate::shortcuts::KeyRef;
use crate::ui::copy::{
    CLOSE_WINDOW, KEY_ALT, KEY_SHIFT, KEY_WIN, MOVE_TO_SCREEN, NOT_RESPONDING, RUNS_AS_ADMINISTRATOR, WINDOW_MAXIMIZE,
    WINDOW_MINIMIZE, WINDOW_RESTORE, WINDOW_SNAP_LEFT, WINDOW_SNAP_RIGHT, windows_shortcut,
};
use crate::ui::glyphs::glyph_edit::CLOSE;
use crate::ui::glyphs::window_glyphs::{MAXIMIZE, MINIMIZE, OTHER_SCREEN, RESTORE, SNAP_LEFT, SNAP_RIGHT};

/// A row's glyph and how far in it stands, and what parts its label from
/// its shortcut.
pub(super) const GLYPH: f32 = 16.0;
pub(super) const GLYPH_INSET: f32 = 8.0;
pub(super) const SHORTCUT_GAP: f32 = 24.0;
pub(super) const ROW_END: f32 = 8.0;

/// A side of a screen, or the way from one to another.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Left,
    Right,
}

/// What a row does to the window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WindowAct {
    /// From maximized back to its own size.
    Restore,
    Minimize,
    Maximize,
    Snap(Side),
    /// To another screen, by its place among the screens the menu offers;
    /// `toward` is the way Windows' own shortcut takes it there.
    MoveTo { offered: u8, toward: Option<Side> },
    Close,
}

impl WindowAct {
    fn glyph(self) -> &'static Glyph {
        match self {
            WindowAct::Restore => &RESTORE,
            WindowAct::Minimize => &MINIMIZE,
            WindowAct::Maximize => &MAXIMIZE,
            WindowAct::Snap(Side::Left) => &SNAP_LEFT,
            WindowAct::Snap(Side::Right) => &SNAP_RIGHT,
            WindowAct::MoveTo { .. } => &OTHER_SCREEN,
            WindowAct::Close => &CLOSE,
        }
    }

    /// Windows' shortcut for the same, in the keycaps' words.
    pub(super) fn shortcut(self, catalog: &Catalog) -> Option<String> {
        let arrow = |side| if side == Side::Left { KeyRef::Left } else { KeyRef::Right };
        let (held, key): (&[TextKey], KeyRef) = match self {
            WindowAct::Snap(side) => (&[KEY_WIN], arrow(side)),
            WindowAct::MoveTo { toward: Some(side), .. } => (&[KEY_WIN, KEY_SHIFT], arrow(side)),
            WindowAct::Close => (&[KEY_ALT], KeyRef::Function(4)),
            _ => return None,
        };
        Some(windows_shortcut(held, key, catalog))
    }
}

/// Why nothing, or little, can be asked of a window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WindowBar {
    /// It runs as administrator and refused every call: no row can act.
    Refused,
    /// It runs as administrator: Hexway cannot place it, but Windows may still
    /// let a minimize and a close through.
    Administrator,
    /// It is not responding: only what waits in its queue can be asked, to
    /// minimize and to close.
    NotResponding,
}

/// Another screen the window can go to: its number, and the way there when
/// Windows' shortcut takes the window to it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OtherScreen {
    pub number: usize,
    pub toward: Option<Side>,
}

/// What the menu knows of its window.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AppMenuFacts {
    pub maximized: bool,
    pub can_minimize: bool,
    pub can_maximize: bool,
    pub can_size: bool,
    pub barred: Option<WindowBar>,
    pub others: Vec<OtherScreen>,
}

impl AppMenuFacts {
    fn allows(&self, act: WindowAct) -> bool {
        let answers = match self.barred {
            Some(WindowBar::Refused) => false,
            Some(WindowBar::Administrator | WindowBar::NotResponding) => matches!(act, WindowAct::Minimize | WindowAct::Close),
            None => true,
        };
        answers
            && match act {
                WindowAct::Restore => self.maximized,
                WindowAct::Minimize => self.can_minimize,
                WindowAct::Maximize => self.can_maximize && !self.maximized,
                WindowAct::Snap(_) => self.can_size,
                WindowAct::MoveTo { .. } | WindowAct::Close => true,
            }
    }
}

/// The menu's rows for a window with `facts`.
pub fn app_menu_rows(facts: &AppMenuFacts, catalog: &Catalog) -> Vec<FlyoutRow> {
    let row = |act: WindowAct, label: String, separated: bool| FlyoutRow::Action {
        action: MenuAction::Window(act),
        label,
        // Disabled with nothing under it: the line above the rows says why.
        note: (!facts.allows(act)).then(String::new),
        separated,
        confirm: None,
        access: None,
    };
    let text = |key: TextKey| catalog.text(key).to_owned();
    let barred = facts.barred.map(|bar| match bar {
        WindowBar::Refused | WindowBar::Administrator => RUNS_AS_ADMINISTRATOR,
        WindowBar::NotResponding => NOT_RESPONDING,
    });
    let mut rows: Vec<FlyoutRow> = barred.map(|key| FlyoutRow::Note { text: text(key) }).into_iter().collect();
    rows.extend([
        row(WindowAct::Restore, text(WINDOW_RESTORE), false),
        row(WindowAct::Minimize, text(WINDOW_MINIMIZE), false),
        row(WindowAct::Maximize, text(WINDOW_MAXIMIZE), false),
        row(WindowAct::Snap(Side::Left), text(WINDOW_SNAP_LEFT), true),
        row(WindowAct::Snap(Side::Right), text(WINDOW_SNAP_RIGHT), false),
    ]);
    rows.extend(facts.others.iter().zip(0..=u8::MAX).map(|(screen, offered)| {
        let label = catalog.fill(MOVE_TO_SCREEN, [&screen.number.to_string()]);
        row(WindowAct::MoveTo { offered, toward: screen.toward }, label, false)
    }));
    rows.push(row(WindowAct::Close, text(CLOSE_WINDOW), true));
    rows
}

impl MenuAction {
    pub(super) fn window_act(self) -> Option<WindowAct> {
        match self {
            MenuAction::Window(act) => Some(act),
            _ => None,
        }
    }
}

impl WindowFlyout {
    /// What a row's shortcut adds to the width its label needs.
    pub(super) fn shortcut_room(&self, action: MenuAction, measure: &dyn Fn(&str, TextStyle) -> f32) -> f32 {
        let shortcut = action.window_act().and_then(|act| act.shortcut(self.catalog));
        shortcut.map_or(0.0, |text| SHORTCUT_GAP + measure(&text, TextStyle::Caption).ceil())
    }

    /// Draw a window row's glyph and its shortcut in its first line `head`;
    /// returns where its label ends.
    pub(super) fn draw_window_act(
        &self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        (act, enabled, marked): (WindowAct, bool, bool),
        head: LogicalRect,
    ) -> Result<f32, RenderError> {
        let ink = |plain| if enabled { plain } else { palette.text_disabled };
        let middle = (head.top + head.bottom) / 2.0;
        let square = LogicalRect {
            left: head.left + GLYPH_INSET,
            top: middle - GLYPH / 2.0,
            right: head.left + GLYPH_INSET + GLYPH,
            bottom: middle + GLYPH / 2.0,
        };
        context.stroke_glyph(act.glyph(), square, ink(palette.text_primary), self.finish())?;
        let end = head.right - ROW_END;
        let Some(shortcut) = act.shortcut(self.catalog) else {
            return Ok(end);
        };
        let left = end - context.measure_text(&shortcut, TextStyle::Caption).width.ceil();
        let quiet = if marked { palette.text_primary } else { palette.text_secondary };
        context.draw_text(&shortcut, TextStyle::Caption, LogicalRect { left, right: end, ..head }, ink(quiet), TextAlignment::Leading)?;
        Ok(left - ROW_END)
    }

    /// The same menu with its `rows` as they read now: a menu with no row
    /// marked keeps none, and a submenu closes once its row is gone.
    pub fn renew_rows(&mut self, rows: Vec<FlyoutRow>) {
        let marked = self.selected.is_some();
        let opener = self.opener().and_then(|opener| self.rows.get(opener)).cloned();
        self.set_rows(rows);
        self.selected = self.selected.filter(|_| marked);
        if let Some(opener) = opener {
            self.opener = self.rows.iter().position(|row| row.is_same_row(&opener));
            if self.opener.is_none() {
                self.close_child();
            }
        }
    }
}
