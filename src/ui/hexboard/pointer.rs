//! The pointer on the panel: moving onto an item chooses it, and a press and
//! release on the same one pastes it, as Enter does. A press that slides off
//! does nothing. The wheel scrolls the list and leaves the selection where it
//! is, even with another item now under the pointer.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::lines::{FILTERS, Line};
use super::{BoardPanel, BoardPhase};
use crate::config::PanelFilter;
use crate::hexboard::Kind;
use crate::render::LogicalPoint;
use crate::ui::controls::field_text_box;
use crate::ui::status::{PanelAction, PanelOutcome, PanelPointer};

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
                self.pointer_at = None;
                PanelOutcome::redraw(lit)
            }
            PanelPointer::Pressed(position) => {
                self.pressed = self.target_at(position);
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
        if self.pointer_at.replace(position).is_none_or(|before| before == position) {
            return false;
        }
        if self.field.is_dragging() {
            let drawn = self.field_drawn.borrow().clone();
            return self.field.drag(&mut self.query, drawn.as_ref(), position);
        }
        let target = self.target_at(position);
        let lit = std::mem::replace(&mut self.hovered, target) != target;
        let chosen = match target {
            Some(Target::Item(id)) => {
                self.moved = true;
                self.select(Some(id))
            }
            _ => false,
        };
        lit | chosen
    }

    fn act(&mut self, target: Target) -> PanelOutcome {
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
            Target::Paste => self.pick(self.selected, false),
            Target::Plain => self.pick(self.selected, true),
            Target::NotNow => PanelOutcome::closing(None),
            Target::StartKeeping => PanelOutcome::asking(PanelAction::StartKeeping),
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
                () => None,
            };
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
        (takes_plain(item.kind) && layout.plain().contains(point)).then_some(Target::Plain)
    }
}

/// Whether the button that pastes the text alone is one for `kind`.
pub(super) fn takes_plain(kind: Kind) -> bool {
    matches!(kind, Kind::Text | Kind::Rich | Kind::Colour)
}
