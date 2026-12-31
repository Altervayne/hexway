//! The keys of the items' card, which is one stop of the focus: the arrows go
//! from slot to slot and a digit goes to its slot, Alt with an arrow moves
//! the slot's item, Enter adds on a free slot or opens a second ring, Insert
//! adds after the item, Delete removes it or closes a free slot, and Esc
//! drops a drag or leaves a second ring.

// -- Crate Imports --
use super::follow::line_of;
use super::model::RingKind;
use super::RingPart;
use crate::config::{RingEdit, RingSpot};
use crate::ui::settings::outcome::{SettingsAction, SettingsOutcome};
use crate::ui::settings::pages::Page;
use crate::ui::settings::rows::{Control, RowId, spec_of};
use crate::ui::settings::target::Target;
use crate::ui::settings::SettingsView;
use crate::ui::start::{StartKey, StartModifiers};

impl SettingsView {
    /// Whether the row `row` is a track of switches.
    pub(in crate::ui) fn holds_toggles(&self, row: RowId) -> bool {
        spec_of(row).is_some_and(|spec| matches!(spec.control, Control::Toggles(_)))
    }

    /// Left and Right along a track of switches move the focus, and switch nothing.
    pub(in crate::ui) fn walk_toggles(&mut self, (row, at): (RowId, usize), right: bool) -> SettingsOutcome {
        let last = self.hits.iter().filter(|(_, hit)| matches!(hit, Target::Segment(of, _) if *of == row)).count().saturating_sub(1);
        let next = if right { (at + 1).min(last) } else { at.saturating_sub(1) };
        self.focus = Some(Target::Segment(row, next));
        SettingsOutcome::redraw(next != at)
    }

    /// A key the page answers before the window does: every one but the
    /// focus's and the history's while the sheet is open.
    pub(in crate::ui) fn ring_key(&mut self, key: StartKey, modifiers: StartModifiers, repeat: bool) -> Option<SettingsOutcome> {
        if self.model.ring.view.sheet.is_some() {
            return self.ring_sheet_key(key);
        }
        if key == StartKey::Escape {
            if self.ring_drag_cancel() {
                return Some(SettingsOutcome::redraw(true));
            }
            let innermost = self.confirm.is_none()
                && self.sheet.is_none()
                && self.search.is_empty()
                && !self.status.as_ref().is_some_and(|status| status.guard.is_some());
            if !innermost || self.page != Page::QuickRing {
                return None;
            }
            if std::mem::take(&mut self.model.ring.view.moving) {
                self.focus_ring(RingPart::Into(None));
                return Some(SettingsOutcome::redraw(true));
            }
            return self.model.ring.inside().is_some().then(|| self.leave_second_ring());
        }
        if self.ring_dragging() {
            return (!matches!(key, StartKey::Undo | StartKey::Redo)).then(SettingsOutcome::unchanged);
        }
        let Some(Target::Ring(part)) = self.focus else {
            return None;
        };
        let at = line_of(part)?;
        let places = self.model.ring.places();
        let next = |forward: bool| (at + if forward { 1 } else { places - 1 }) % places;
        match key {
            StartKey::Up | StartKey::Down | StartKey::Left | StartKey::Right => {
                let forward = matches!(key, StartKey::Down | StartKey::Right);
                if modifiers.alt {
                    return Some(self.move_ring_item(at, next(forward)));
                }
                self.focus_ring(RingPart::Slot(next(forward)));
                Some(SettingsOutcome::redraw(true))
            }
            StartKey::Enter | StartKey::Insert | StartKey::Delete if repeat => Some(SettingsOutcome::unchanged()),
            StartKey::Enter if matches!(part, RingPart::Slot(_)) => Some(match self.model.ring.line(at) {
                None => self.open_ring_sheet(RingSpot::Slot(at as u8 + 1)),
                Some(line) if line.kind == RingKind::Second => self.open_second_ring(at),
                Some(_) => SettingsOutcome::unchanged(),
            }),
            StartKey::Insert if self.model.ring.line(at).is_none() => Some(self.open_ring_sheet(RingSpot::Slot(at as u8 + 1))),
            StartKey::Insert if self.model.ring.is_full() => {
                Some(SettingsOutcome::action(SettingsAction::Ring(super::RingAction::SayFull)))
            }
            StartKey::Insert => Some(self.open_ring_sheet(RingSpot::Before(at as u8 + 2))),
            StartKey::Delete if self.model.ring.line(at).is_some() => Some(self.remove_ring_item(at)),
            StartKey::Delete => Some(self.close_ring_slot(at)),
            _ => None,
        }
    }

    /// Whether a character typed is the card's: a slot holds the focus.
    pub(in crate::ui) fn ring_types(&self) -> bool {
        matches!(self.focus, Some(Target::Ring(RingPart::Slot(_)))) && !self.ring_sheet_open()
    }

    /// A character typed with a slot focused: a digit goes to that slot.
    pub(in crate::ui) fn ring_typed(&mut self, character: char) -> SettingsOutcome {
        let slot = character.to_digit(10).and_then(|digit| (digit as usize).checked_sub(1));
        match slot.filter(|slot| *slot < self.model.ring.places() && !self.ring_dragging()) {
            Some(slot) => {
                self.focus_visible = true;
                self.focus_ring(RingPart::Slot(slot));
                SettingsOutcome::redraw(true)
            }
            None => SettingsOutcome::unchanged(),
        }
    }

    /// Move what slot `at` holds to slot `to`, changing places with what is
    /// there.
    fn move_ring_item(&mut self, at: usize, to: usize) -> SettingsOutcome {
        let ring = &self.model.ring;
        let Some(line) = ring.line(at).filter(|_| to != at) else {
            return SettingsOutcome::unchanged();
        };
        let name = line.face.name.clone();
        let said = match ring.line(to) {
            Some(other) => crate::ui::copy::Phrase::new(crate::ui::settings::copy::RING_SWAPPED)
                .with("first", name)
                .with("second", other.face.name.clone()),
            None => crate::ui::copy::Phrase::new(crate::ui::settings::copy::RING_MOVED)
                .with("name", name)
                .with("slot", (to + 1).to_string()),
        };
        let edit = RingEdit::Move { id: line.id.clone(), slot: to as u8 + 1 };
        self.focus_ring(RingPart::Slot(to));
        self.ring_change(edit, Some(said))
    }
}
