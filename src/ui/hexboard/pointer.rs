//! The pointer on the panel: moving onto an item chooses it, unless the move
//! goes from the one chosen towards the buttons under the preview, and a press
//! and release on the same one pastes it, as Enter does. A press that slides off
//! does nothing. The wheel scrolls the list and leaves the selection where it
//! is, even with another item now under the pointer. While a menu or an ask is
//! open nothing under it is reached, and a right click opens an item's menu.

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::acts::{BoardAct, asking};
use super::item_menu::MenuOf;
use super::lines::{FILTERS, Line};
use super::{BoardPanel, BoardPhase};
use crate::config::PanelFilter;
use crate::hexboard::Kind;
use crate::render::LogicalPoint;
use crate::ui::controls::field_text_box;
use crate::ui::status::{PanelOutcome, PanelPointer};

/// How long the pointer stays on a row before that is chosen, though it was on
/// its way to the buttons.
const REST: Duration = Duration::from_millis(150);
/// How far one notch of the wheel, 120, scrolls.
const NOTCH: f32 = 80.0;
/// Room before the field's text, for its glyph.
pub(super) const FIELD_LEAD: f32 = 22.0;

/// What the pointer can land on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Target {
    Field,
    Filter(PanelFilter),
    Item(u64),
    Paste,
    Plain,
    Copy,
    Pin,
    Delete,
    Open,
    Folder,
    /// The head's buttons.
    Pause,
    Eye,
    More,
    /// The buttons of the lines under the head.
    Resume,
    TurnOn,
    Told,
    Held { remove: bool },
    /// The line with the Undo, and its button.
    Toast,
    Undo,
    /// A line of the open menu.
    Entry(usize),
    /// The choice and the buttons of an ask.
    Tick,
    Cancel,
    Accept,
    /// The welcome's choice, then its buttons.
    WinV,
    NotNow,
    StartKeeping,
}

impl BoardPanel {
    pub fn on_pointer(&mut self, event: PanelPointer) -> PanelOutcome {
        match event {
            PanelPointer::Moved(position) => PanelOutcome::redraw(self.pointer_moved(position)),
            PanelPointer::Exited => {
                self.field.release();
                let lit = self.hovered.take().is_some() | self.pressed.take().is_some();
                (self.pointer_at, self.acts.passing) = (None, None);
                PanelOutcome::redraw(lit)
            }
            PanelPointer::Pressed(position) => {
                self.pressed = self.target_at(position);
                self.acts.pressed_at = Some(Instant::now());
                self.acts.pressed_on = self.selected;
                // A press beside an open menu closes it, and does nothing more.
                if self.acts.menu.is_some() && self.pressed.is_none() && !self.is_on_menu(position) {
                    self.acts.menu = None;
                    return PanelOutcome::redraw(true);
                }
                if self.pressed == Some(Target::Field) {
                    let drawn = self.field_drawn.borrow().clone();
                    self.field.press(&mut self.query, drawn.as_ref(), position, false, Instant::now());
                }
                PanelOutcome::redraw(self.pressed.is_some())
            }
            PanelPointer::Released(position) => {
                self.field.release();
                let pressed = self.pressed.take();
                match pressed.filter(|_| pressed == self.target_at(position)) {
                    Some(target) => self.act(target),
                    None => PanelOutcome::redraw(pressed.is_some()),
                }
            }
            PanelPointer::Menu(position) => self.open_menu_under(position),
            PanelPointer::Wheel { .. } if self.acts.menu.is_some() || self.acts.ask.is_some() => PanelOutcome::redraw(false),
            PanelPointer::Wheel { delta, .. } => {
                let before = self.scroll;
                self.scroll -= delta as f32 / 120.0 * NOTCH;
                self.keep_scroll_in_bounds();
                PanelOutcome::redraw(self.scroll != before)
            }
        }
    }

    /// Whether the pointer at `position` is over text that can be edited.
    pub fn takes_text_at(&self, position: LogicalPoint) -> bool {
        self.target_at(position) == Some(Target::Field)
    }

    fn inside(&self, position: LogicalPoint) -> LogicalPoint {
        let origin = self.origin();
        LogicalPoint { x: position.x - origin.x, y: position.y - origin.y }
    }

    fn pointer_moved(&mut self, position: LogicalPoint) -> bool {
        // Opening under a still pointer, or a repaint, reports a move that is
        // none, and must not take the selection from the newest item.
        let Some(before) = self.pointer_at.replace(position).filter(|before| *before != position) else {
            return false;
        };
        if self.field.is_dragging() {
            let drawn = self.field_drawn.borrow().clone();
            return self.field.drag(&mut self.query, drawn.as_ref(), position);
        }
        let target = self.target_at(position);
        let lit = std::mem::replace(&mut self.hovered, target) != target;
        self.acts.passing = None;
        let chosen = match target {
            Some(Target::Item(id)) if self.selected != Some(id) && self.goes_to_buttons(before, position) => {
                self.acts.passing = Some(Instant::now());
                false
            }
            Some(Target::Item(id)) => self.choose_under(id, position),
            Some(Target::Entry(index)) => self.acts.menu.as_mut().is_some_and(|menu| menu.selected.replace(index) != Some(index)),
            _ => false,
        };
        lit | chosen
    }

    fn choose_under(&mut self, id: u64, position: LogicalPoint) -> bool {
        self.moved = true;
        self.acts.chosen_at = Some((id, position));
        self.select(Some(id))
    }

    /// Whether the pointer passes over rows on its way to the buttons.
    pub fn is_passing(&self) -> bool {
        self.acts.passing.is_some()
    }

    /// Choose the row the pointer came to rest on by `now`, unless a key chose
    /// one meanwhile. Returns whether that shows.
    pub fn settle_pointer(&mut self, now: Instant) -> bool {
        if self.acts.passing.take_if(|moved| now.saturating_duration_since(*moved) >= REST).is_none() {
            return false;
        }
        let Some(position) = self.pointer_at.filter(|_| self.acts.chosen_at.map(|(id, _)| id) == self.selected) else {
            return false;
        };
        match self.target_at(position) {
            Some(Target::Item(id)) => self.choose_under(id, position),
            _ => false,
        }
    }

    /// Whether the move from `before` to `position` goes from the row chosen to
    /// the buttons under the preview: rightwards, within the angle they take up
    /// from where the pointer left that row.
    fn goes_to_buttons(&self, before: LogicalPoint, position: LogicalPoint) -> bool {
        let Some((_, from)) = self.acts.chosen_at.filter(|(id, _)| self.selected == Some(*id)) else {
            return false;
        };
        let (first, last) = (self.layout().paste(), self.layout().cells()[3]);
        let (from, to) = (self.inside(from), self.inside(position));
        // Over zero while `to` lies under the line from `from` through the corner.
        let under = |x: f32, y: f32| (x - from.x) * (to.y - from.y) - (y - from.y) * (to.x - from.x);
        position.x >= before.x && under(first.right, first.top) >= 0.0 && under(first.left, last.bottom) <= 0.0
    }

    /// A right click on an item opens its menu there.
    fn open_menu_under(&mut self, position: LogicalPoint) -> PanelOutcome {
        if self.acts.ask.is_some() || self.is_on_menu(position) {
            return PanelOutcome::redraw(false);
        }
        let closed = self.acts.menu.take().is_some();
        let Some(Target::Item(id)) = self.target_at(position) else {
            return PanelOutcome::redraw(closed);
        };
        self.moved = true;
        self.select(Some(id));
        self.open_menu(MenuOf::Item(id), self.inside(position), false)
    }

    fn is_on_menu(&self, position: LogicalPoint) -> bool {
        let plate = self.acts.menu.map(|menu| self.menu_layout(&menu, &self.menu_lines(menu.of)).0);
        plate.is_some_and(|plate| plate.contains(self.inside(position)))
    }

    fn act(&mut self, target: Target) -> PanelOutcome {
        let on = self.acts.pressed_on;
        match target {
            Target::Field => PanelOutcome::redraw(true),
            Target::Filter(filter) => {
                self.choose_filter(filter);
                PanelOutcome::redraw(true)
            }
            Target::Item(id) => {
                self.moved = true;
                self.select(Some(id));
                self.pick(Some(id), false)
            }
            Target::Paste => self.pick(on, false),
            Target::Plain => self.pick(on, true),
            Target::Copy => self.copy_item(on),
            Target::Pin => self.pin_item(on),
            Target::Delete => self.delete_item(on),
            Target::Open => self.open_item(on, false),
            Target::Folder => self.open_item(on, true),
            Target::Pause if self.notes.paused.is_some() => asking(BoardAct::Resume),
            Target::Pause => self.toggle_head_menu(MenuOf::Pause),
            Target::Eye => asking(BoardAct::ToggleHidden),
            Target::More => self.toggle_head_menu(MenuOf::More),
            Target::Resume | Target::TurnOn | Target::Told | Target::Held { .. } => self.answer_line(target),
            Target::Toast => PanelOutcome::redraw(false),
            Target::Undo => asking(BoardAct::Undo),
            Target::Entry(index) => self.do_line(index),
            Target::Tick => self.tick_ask(),
            Target::Cancel => self.cancel_ask(),
            Target::Accept => self.click_ask(self.acts.pressed_at),
            Target::WinV if self.is_armed(self.acts.pressed_at) => self.turn_win_v(),
            Target::WinV => PanelOutcome::redraw(true),
            Target::NotNow => asking(BoardAct::NotNow),
            Target::StartKeeping => self.agree(self.acts.pressed_at),
        }
    }

    /// What `position`, in window DIPs, is on.
    pub(super) fn target_at(&self, position: LogicalPoint) -> Option<Target> {
        let (point, layout) = (self.inside(position), self.layout());
        if self.phase == BoardPhase::Welcome {
            let [not_now, start] = self.welcome_buttons();
            return match () {
                () if not_now.contains(point) => Some(Target::NotNow),
                () if start.contains(point) => Some(Target::StartKeeping),
                () if self.win_v_row().is_some_and(|row| row.contains(point)) => Some(Target::WinV),
                () => None,
            };
        }
        if self.acts.ask.is_some() {
            return self.ask_target(point);
        }
        if let Some(menu) = &self.acts.menu {
            let lines = self.menu_lines(menu.of);
            let index = self.menu_layout(menu, &lines).1.iter().position(|place| place.contains(point));
            return index.filter(|index| lines[*index].enabled).map(Target::Entry);
        }
        if let Some((_, undo)) = self.undo_boxes().filter(|(plate, _)| plate.contains(point)) {
            return Some(if undo.contains(point) { Target::Undo } else { Target::Toast });
        }
        if let Some(at) = layout.head_icons().iter().position(|place| place.contains(point)) {
            let icon = [Target::Pause, Target::Eye, Target::More][at];
            return (icon != Target::Pause || !self.notes.off).then_some(icon);
        }
        if layout.notice_area().contains(point) {
            let mut buttons = self.line_boxes().into_iter().flat_map(|line| line.buttons);
            return buttons.find(|(_, place)| place.contains(point)).map(|(target, _)| target);
        }
        if layout.field().contains(point) {
            return (point.x >= field_text_box(layout.field(), 0.0).left).then_some(Target::Field);
        }
        let (_, cells) = layout.filters(&self.fitted.filters);
        if let Some(at) = cells.iter().position(|cell| cell.contains(point)) {
            return Some(Target::Filter(FILTERS[at].0));
        }
        if let Some(line) = layout.line_at(&self.lines, self.scroll, point) {
            return match self.lines[line] {
                Line::Item(id) => Some(Target::Item(id)),
                Line::Group(_) => None,
            };
        }
        let item = self.chosen()?;
        if layout.paste().contains(point) {
            return Some(Target::Paste);
        }
        let at = layout.cells().iter().position(|cell| cell.contains(point))?;
        let (target, enabled) = self.cell_targets(item)[at];
        enabled.then_some(target)
    }
}

/// Whether the button that pastes the text alone is one for `kind`.
pub(super) fn takes_plain(kind: Kind) -> bool {
    matches!(kind, Kind::Text | Kind::Rich | Kind::Colour)
}
