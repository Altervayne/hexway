//! The calendar panel's input: the pointer in its window's DIPs, a click as a
//! press and a release on the same target; the wheel stepping months over the
//! grid and scrolling the agenda over it; and the keys while the panel holds
//! the focus: arrows move the selected day (crossing into another month
//! turns the grid), Page Up and Page Down turn months, Home goes back to
//! today, Tab walks the targets, Enter or Space presses one, Esc closes.

// -- Crate Imports --
use super::geometry::ROW;
use super::{CalendarPanel, Target, View};
use crate::calendar::{CivilDate, month_grid, month_step};
use crate::render::{LogicalPoint, LogicalSize};

/// One wheel notch, as Windows counts the wheel.
const NOTCH: i32 = 120;

/// A pointer event in the panel window's DIPs; the wheel's `delta` is
/// positive away from the person.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PanelPointer {
    Moved(LogicalPoint),
    Exited,
    Pressed(LogicalPoint),
    Released(LogicalPoint),
    Wheel { position: LogicalPoint, delta: i32 },
}

/// A key the panel answers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PanelKey {
    Left,
    Right,
    Up,
    Down,
    PageUp,
    PageDown,
    Home,
    Enter,
    Space,
    Tab { back: bool },
    Escape,
}

/// What the panel asks of the application.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PanelAction {
    /// Close, and open Hexway's settings on the calendar files.
    OpenCalendarSettings,
}

/// The result of one input.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PanelOutcome {
    pub redraw: bool,
    pub dismiss: bool,
    pub action: Option<PanelAction>,
}

impl PanelOutcome {
    fn redraw(redraw: bool) -> PanelOutcome {
        PanelOutcome {
            redraw,
            ..PanelOutcome::default()
        }
    }
}

impl CalendarPanel {
    /// Fold a pointer event in.
    pub fn on_pointer(&mut self, event: PanelPointer) -> PanelOutcome {
        let before = (self.hovered, self.pressed);
        let panel = self.frame.panel_rect(self.panel_size());
        let local = |point: LogicalPoint| LogicalPoint {
            x: point.x - panel.left,
            y: point.y - panel.top,
        };
        match event {
            PanelPointer::Moved(point) => self.hovered = self.target_at(local(point)),
            PanelPointer::Exited => self.hovered = None,
            PanelPointer::Pressed(point) => {
                self.keyboard = false;
                self.pressed = self.target_at(local(point));
                self.hovered = self.pressed;
            }
            PanelPointer::Released(point) => {
                let target = self.target_at(local(point));
                let pressed = self.pressed.take();
                self.hovered = target;
                if let Some(target) = target.filter(|target| pressed == Some(*target)) {
                    return self.activate(target);
                }
            }
            PanelPointer::Wheel { position, delta } => return self.on_wheel(local(position), delta),
        }
        PanelOutcome::redraw((self.hovered, self.pressed) != before)
    }

    /// Fold a key in.
    pub fn on_key(&mut self, key: PanelKey) -> PanelOutcome {
        self.keyboard = true;
        match key {
            PanelKey::Escape => {
                return PanelOutcome {
                    dismiss: true,
                    ..PanelOutcome::default()
                };
            }
            PanelKey::Left => self.move_selection(-1),
            PanelKey::Right => self.move_selection(1),
            PanelKey::Up => self.move_selection(-7),
            PanelKey::Down => self.move_selection(7),
            PanelKey::PageUp => self.step(-1),
            PanelKey::PageDown => self.step(1),
            PanelKey::Home => self.back_to_today(),
            PanelKey::Enter | PanelKey::Space => return self.activate(self.focus),
            PanelKey::Tab { back } => self.focus = self.next_focus(back),
        }
        PanelOutcome::redraw(true)
    }

    fn panel_size(&self) -> LogicalSize {
        let geometry = self.geometry();
        LogicalSize {
            width: geometry.width,
            height: geometry.height,
        }
    }

    /// What a press or a key on `target` does.
    fn activate(&mut self, target: Target) -> PanelOutcome {
        self.focus = target;
        match target {
            Target::Today => self.back_to_today(),
            Target::Title => {
                self.view = match self.view {
                    View::Month => View::Year(self.shown.0),
                    View::Year(_) => View::Month,
                };
            }
            Target::Previous => self.step(-1),
            Target::Next => self.step(1),
            Target::Day(index) => {
                if let Some(day) = self.days.get(index).copied() {
                    self.select(day);
                }
            }
            Target::Month(month) => {
                if let View::Year(year) = self.view {
                    if self.grid_shows(year, month) {
                        self.shown = (year, month);
                        self.view = View::Month;
                        self.refresh();
                        self.bring_selection_along();
                        self.focus = self.selected_target();
                    }
                }
            }
            Target::Event(row) => {
                self.open = if self.open == Some(row) { None } else { Some(row) };
                self.open_key = self.open.and_then(|row| self.day_rows.events.get(row)).map(|event| event.key.clone());
                self.detail_lines.clear();
                self.clamp_scroll();
            }
            Target::Link => {
                return PanelOutcome {
                    redraw: false,
                    dismiss: true,
                    action: Some(super::PanelAction::OpenCalendarSettings),
                };
            }
        }
        PanelOutcome::redraw(true)
    }

    fn on_wheel(&mut self, point: LogicalPoint, delta: i32) -> PanelOutcome {
        let total = self.wheel_rest + delta;
        self.wheel_rest = total % NOTCH;
        let notches = total / NOTCH;
        if notches == 0 {
            return PanelOutcome::default();
        }
        let geometry = self.geometry();
        if geometry.grid_area().contains(point) {
            self.step(-notches.signum());
            return PanelOutcome::redraw(true);
        }
        if geometry.agenda.is_some_and(|agenda| agenda.viewport.contains(point)) {
            let before = self.scroll;
            self.scroll -= notches as f32 * ROW;
            self.scrolled = true;
            self.clamp_scroll();
            return PanelOutcome::redraw(self.scroll != before);
        }
        PanelOutcome::default()
    }

    /// Whether a grid can show `month` of `year`.
    fn grid_shows(&self, year: i32, month: u8) -> bool {
        month_grid(year, month, self.feed.weeks.first_day).is_some()
    }

    /// Turn the grid `steps` months, or years in the year view; at the
    /// years' bound it stays.
    fn step(&mut self, steps: i32) {
        match self.view {
            View::Year(year) => {
                // A year whose middle a grid can show has months to pick.
                if self.grid_shows(year + steps, 6) {
                    self.view = View::Year(year + steps);
                }
            }
            View::Month => {
                let (year, month) = month_step(self.shown.0, self.shown.1, steps);
                if self.grid_shows(year, month) {
                    self.shown = (year, month);
                    self.refresh();
                    self.bring_selection_along();
                    if matches!(self.focus, Target::Day(_)) {
                        self.focus = self.selected_target();
                    }
                }
            }
        }
    }

    /// Select `day`, turning the grid when it lies in another month; a day
    /// in a month no grid can show is not selected.
    fn select(&mut self, day: CivilDate) {
        if !self.grid_shows(day.year, day.month) {
            return;
        }
        self.selected = day;
        self.shown = (day.year, day.month);
        self.view = View::Month;
        self.open = None;
        self.open_key = None;
        self.scroll = 0.0;
        self.scrolled = false;
        self.refresh();
        self.focus = self.selected_target();
    }

    fn move_selection(&mut self, days: i64) {
        if let Some(day) = self.selected.add_days(days) {
            self.select(day);
        }
    }

    /// The grid back on today's month, today selected.
    fn back_to_today(&mut self) {
        self.select(self.feed.now.today);
    }
}
