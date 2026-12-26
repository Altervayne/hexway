//! What the hidden icons' face does with the pointer and the keys: a press
//! and a release on one icon hand the icon up with its click or its menu,
//! the face staying open (a second click may make a double; the app taking
//! the foreground closes it); the foot opens the tray's settings, closing
//! the face; the wheel scrolls only rows the screen
//! has no room for; arrows move the focus, which scrolls into view, Enter or
//! Space selects, the menu key opens the app's menu, and typing finds an
//! icon by its tooltip.

// -- Crate Imports --
use super::layout::{ACROSS, Line, placed};
use super::{Target, TrayPanel};
use crate::render::LogicalPoint;
use crate::tray::TrayGesture;
use crate::ui::status::panel_input::{PanelAction, PanelKey, PanelOutcome, PanelPointer};

impl TrayPanel {
    pub fn on_pointer(&mut self, event: PanelPointer) -> PanelOutcome {
        let before = (self.hovered, self.pressed);
        match event {
            PanelPointer::Moved(position) => self.hovered = self.target_at(position),
            PanelPointer::Exited => self.hovered = None,
            PanelPointer::Pressed(position) => {
                self.focus_shown = false;
                self.pressed = self.target_at(position).map(|target| (target, false));
            }
            PanelPointer::Released(position) => {
                let pressed = self.pressed.take();
                return match (pressed, self.target_at(position)) {
                    (Some((Target::Icon(id), false)), Some(Target::Icon(at))) if id == at => {
                        PanelOutcome::asking(PanelAction::TrayGesture { id, gesture: TrayGesture::Click })
                    }
                    (Some((Target::Foot, _)), Some(Target::Foot)) => PanelOutcome::closing(Some(PanelAction::OpenTraySettings)),
                    _ => PanelOutcome::redraw(true),
                };
            }
            PanelPointer::Menu(_) => return PanelOutcome::redraw(false),
            PanelPointer::Wheel { delta, .. } => return PanelOutcome::redraw(self.scroll_by_wheel(delta)),
        }
        PanelOutcome::redraw((self.hovered, self.pressed) != before)
    }

    /// The right button went down or came up at `position`; a press and a
    /// release on one icon open its app's menu, the face staying under it.
    pub fn on_secondary(&mut self, position: LogicalPoint, released: bool) -> PanelOutcome {
        let at = self.target_at(position);
        if !released {
            self.pressed = at.map(|target| (target, true));
            return PanelOutcome::redraw(true);
        }
        match (self.pressed.take(), at) {
            (Some((Target::Icon(id), true)), Some(Target::Icon(here))) if id == here => {
                PanelOutcome::asking(PanelAction::TrayGesture { id, gesture: TrayGesture::ContextClick })
            }
            _ => PanelOutcome::redraw(true),
        }
    }

    pub fn on_key(&mut self, key: PanelKey) -> PanelOutcome {
        let count = self.entries().len();
        let moved = |focus: usize, step: isize| (focus as isize + step).clamp(0, count.saturating_sub(1) as isize) as usize;
        let focus = match key {
            PanelKey::Escape => return PanelOutcome::closing(None),
            PanelKey::Enter | PanelKey::Space => return self.focused_gesture(TrayGesture::KeySelect),
            PanelKey::Left => moved(self.focus, -1),
            PanelKey::Right => moved(self.focus, 1),
            PanelKey::Up => moved(self.focus, -(ACROSS as isize)),
            PanelKey::Down => moved(self.focus, ACROSS as isize),
            PanelKey::Home => 0,
            PanelKey::End => count.saturating_sub(1),
            _ => return PanelOutcome::redraw(false),
        };
        self.focus_shown = true;
        self.focus = focus;
        self.reveal_focus();
        PanelOutcome::redraw(true)
    }

    /// Shift+F10 or the menu key: the focused icon's app's menu, the face
    /// staying under it.
    pub fn on_menu_key(&mut self) -> PanelOutcome {
        match self.entries().get(self.focus) {
            Some((_, cell)) => PanelOutcome::asking(PanelAction::TrayGesture { id: cell.id, gesture: TrayGesture::KeyMenu }),
            None => PanelOutcome::redraw(false),
        }
    }

    /// A character typed: it joins the filter, or Backspace takes one off.
    pub fn on_typed(&mut self, typed: Option<char>) -> PanelOutcome {
        if !self.sections {
            return PanelOutcome::redraw(false);
        }
        match typed {
            Some(character) if !character.is_control() => self.query.push(character),
            Some(_) => return PanelOutcome::redraw(false),
            None => {
                self.query.pop();
            }
        }
        self.focus = 0;
        self.first_line = 0;
        PanelOutcome::redraw(true)
    }

    fn focused_gesture(&self, gesture: TrayGesture) -> PanelOutcome {
        match self.entries().get(self.focus) {
            Some((_, cell)) => PanelOutcome::closing(Some(PanelAction::TrayGesture { id: cell.id, gesture })),
            None => PanelOutcome::redraw(false),
        }
    }

    /// Scroll so the focused icon's row is in view.
    fn reveal_focus(&mut self) {
        let Some((hidden, cell)) = self.entries().get(self.focus).map(|(hidden, cell)| (*hidden, cell.id)) else {
            return;
        };
        let lines = self.lines();
        let entries = self.entries();
        let index = entries.iter().filter(|(in_hidden, _)| *in_hidden == hidden).position(|(_, shown)| shown.id == cell).unwrap_or(0);
        let Some(line) = lines.iter().position(|line| matches!(line, Line::Cells { hidden: h, first, count } if *h == hidden && (*first..first + count).contains(&index))) else {
            return;
        };
        if line < self.first_line {
            self.first_line = line;
        }
        let most_rows = self.most_rows;
        while placed(&lines, self.first_line, most_rows).iter().all(|(placed_line, _)| *placed_line != lines[line]) && self.first_line < line {
            self.first_line += 1;
        }
    }

    /// Scroll by the wheel: one row a notch.
    fn scroll_by_wheel(&mut self, delta: i32) -> bool {
        let total = self.wheel_rest.saturating_add(delta);
        let notches = total / 120;
        self.wheel_rest = total % 120;
        let lines = self.lines();
        let cell_rows = lines.iter().filter(|line| matches!(line, Line::Cells { .. })).count();
        let most_rows = self.most_rows;
        if notches == 0 || cell_rows <= most_rows {
            return false;
        }
        let last = lines.len().saturating_sub(1);
        let before = self.first_line;
        self.first_line = (self.first_line as isize - notches as isize).clamp(0, last as isize) as usize;
        while self.first_line > 0
            && placed(&lines, self.first_line, most_rows).len() < placed(&lines, self.first_line - 1, most_rows).len()
        {
            self.first_line -= 1;
        }
        before != self.first_line
    }
}
