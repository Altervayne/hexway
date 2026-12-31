//! The sheet that adds an item, answering: a pick adds it to the ring's first
//! empty slot and closes the sheet; "A second ring here" asks for its name
//! first, then shows it to be filled. The sheet is modal: while it is open
//! the arrows walk what it offers, Esc closes the name field and then the
//! sheet, and nothing under it answers.

// -- Crate Imports --
use super::{RingAction, RingPart};
use crate::config::{RingEdit, RingSpot};
use crate::ui::settings::{SettingsView, copy};
use crate::ui::settings::outcome::{SettingsAction, SettingsOutcome};
use crate::ui::settings::rows::RowId;
use crate::ui::settings::target::Target;
use crate::ui::start::{StartKey, StartKeyEvent};

/// How far one wheel notch scrolls the list.
const NOTCH: f32 = 80.0;

impl SettingsView {
    /// Whether the sheet that adds an item is open.
    pub fn ring_sheet_open(&self) -> bool {
        self.model.ring.view.sheet.is_some()
    }

    /// Close the sheet, the focus where an item is added or, on a ring now
    /// full, on its last line.
    pub(super) fn close_ring_sheet(&mut self) {
        self.close_ring_name_field();
        self.model.ring.view.sheet = None;
        self.model.ring.offers.clear();
        self.focus_ring(self.ring_rest(None));
    }

    pub(super) fn filter_ring_offers(&mut self, index: usize) -> SettingsOutcome {
        if let Some(sheet) = self.model.ring.view.sheet.as_mut() {
            sheet.filter = index;
            sheet.scroll = 0.0;
        }
        SettingsOutcome::redraw(true)
    }

    /// The wheel over the window while the sheet is open.
    pub(in crate::ui) fn scroll_ring_sheet(&mut self, notches: f32) -> SettingsOutcome {
        let Some(sheet) = self.model.ring.view.sheet.as_mut() else {
            return SettingsOutcome::unchanged();
        };
        let before = sheet.scroll;
        sheet.scroll = (sheet.scroll - notches * NOTCH).clamp(0.0, sheet.limit).round();
        SettingsOutcome::redraw(sheet.scroll != before)
    }

    /// What activating `part` of the sheet does.
    pub(super) fn activate_ring_sheet(&mut self, part: RingPart) -> SettingsOutcome {
        match part {
            RingPart::Close => {
                self.close_ring_sheet();
                SettingsOutcome::redraw(true)
            }
            RingPart::Offer(at) => {
                let Some(add) = self.model.ring.offers.get(at).map(|offer| offer.add.clone()) else {
                    return SettingsOutcome::unchanged();
                };
                let add = self.at_sheet_spot(add);
                let asked = match self.ring_spot() {
                    RingSpot::Free => None,
                    RingSpot::Slot(slot) | RingSpot::Before(slot) => Some(usize::from(slot) - 1),
                };
                let slot = self.model.ring.next_free();
                let (held, most) = self.model.ring.count();
                self.close_ring_sheet();
                match asked {
                    Some(asked) => self.focus_ring(RingPart::Slot(asked.min(self.model.ring.places() - 1))),
                    None if held + 1 == most => self.focus_ring(RingPart::Slot(slot)),
                    None => {}
                }
                self.ring_change(add, None)
            }
            RingPart::Second if self.takes_second() => {
                if let Some(sheet) = self.model.ring.view.sheet.as_mut() {
                    sheet.naming = Some(String::new());
                }
                self.begin_field(Some(RowId::RingName))
            }
            RingPart::AddSecond => self.add_second_ring(),
            RingPart::Browse(kind) => {
                let parent = self.ring_shown().map(str::to_owned);
                let spot = self.ring_spot();
                SettingsOutcome::action(SettingsAction::Ring(RingAction::PickPath { parent, spot, kind }))
            }
            _ => SettingsOutcome::unchanged(),
        }
    }

    /// What the sheet adds to: the slot, the two items it goes between, or the
    /// slot whose item is chosen again.
    pub(super) fn ring_sheet_title(&self) -> String {
        let ring = &self.model.ring;
        let spot = ring.view.sheet.as_ref().map_or(RingSpot::Free, |sheet| sheet.spot);
        let slot = match spot {
            RingSpot::Free => ring.next_free() + 1,
            RingSpot::Slot(slot) => {
                if ring.line(usize::from(slot) - 1).is_some() {
                    return self.catalog.fill(copy::RING_SHEET_AGAIN, [&slot.to_string()]);
                }
                usize::from(slot)
            }
            RingSpot::Before(before) => {
                let (gap, count) = (usize::from(before) - 1, ring.shown().len().max(1));
                let named = |at: usize| ring.line(at).map(|line| line.face.name.as_str());
                let circular = ring.inside().is_none();
                let first = gap.checked_sub(1).or_else(|| circular.then(|| count - 1));
                let second = if circular { gap % count } else { gap };
                if let (Some(first), Some(second)) = (first.and_then(named), named(second)) {
                    return self.catalog.fill(copy::RING_SHEET_BETWEEN, [first, second]);
                }
                usize::from(before)
            }
        };
        match ring.inside() {
            Some((_, line)) => self.catalog.fill(copy::RING_SHEET_TITLE_SECOND, [&line.face.name, &slot.to_string()]),
            None => self.catalog.fill(copy::RING_SHEET_TITLE, [&slot.to_string()]),
        }
    }

    /// Where the open sheet's pick goes.
    fn ring_spot(&self) -> RingSpot {
        self.model.ring.view.sheet.as_ref().map_or(RingSpot::Free, |sheet| sheet.spot)
    }

    /// `add` at the place the sheet was opened for.
    fn at_sheet_spot(&self, add: RingEdit) -> RingEdit {
        match self.ring_spot() {
            RingSpot::Free => add,
            spot => RingEdit::At { spot, add: Box::new(add) },
        }
    }

    /// Whether the sheet offers a second ring: in the first ring, and not in
    /// place of an item chosen again.
    pub(super) fn takes_second(&self) -> bool {
        let again = matches!(self.ring_spot(), RingSpot::Slot(slot) if !self.ring_is_free(usize::from(slot) - 1));
        self.model.ring.inside().is_none() && !again
    }

    /// The name typed so far for a second ring.
    pub(in crate::ui) fn ring_name_text(&self) -> String {
        let editing = self.field.as_ref().filter(|field| field.row == Some(RowId::RingName));
        let left = || self.model.ring.view.sheet.as_ref().and_then(|sheet| sheet.naming.clone());
        editing.map(|field| field.edit.text().to_owned()).or_else(left).unwrap_or_default()
    }

    /// The name field lost the focus: it keeps what was typed, and adds
    /// nothing by that.
    pub(in crate::ui) fn keep_ring_name(&mut self, text: &str) -> Option<SettingsOutcome> {
        if let Some(sheet) = self.model.ring.view.sheet.as_mut() {
            sheet.naming = Some(text.to_owned());
        }
        None
    }

    /// Add the second ring under the name typed; a blank one asks again.
    fn add_second_ring(&mut self) -> SettingsOutcome {
        let name = self.ring_name_text().trim().to_owned();
        if name.is_empty() {
            return self.begin_field(Some(RowId::RingName));
        }
        let edit = self.at_sheet_spot(RingEdit::AddSecond { name });
        self.close_ring_sheet();
        self.ring_change(edit, None)
    }

    /// The keys the name field answers in its own way: Enter adds the second
    /// ring, Esc closes the field.
    pub(in crate::ui) fn ring_name_key(&mut self, event: StartKeyEvent) -> Option<SettingsOutcome> {
        let StartKeyEvent::Pressed { key, repeat, .. } = event else {
            return None;
        };
        if self.field.as_ref()?.row != Some(RowId::RingName) {
            return None;
        }
        match key {
            StartKey::Enter if repeat => Some(SettingsOutcome::unchanged()),
            StartKey::Enter => Some(self.add_second_ring()),
            StartKey::Escape => {
                self.close_ring_name();
                Some(SettingsOutcome::redraw(true))
            }
            _ => None,
        }
    }

    fn close_ring_name(&mut self) {
        self.field = None;
        if let Some(sheet) = self.model.ring.view.sheet.as_mut() {
            sheet.naming = None;
        }
        self.focus = Some(Target::Ring(RingPart::Second));
    }

    /// A key while the sheet is open; `None` leaves it to the window, which
    /// only moves or activates the focus with it, or undoes.
    pub(super) fn ring_sheet_key(&mut self, key: StartKey) -> Option<SettingsOutcome> {
        match key {
            StartKey::Tab | StartKey::Enter | StartKey::Undo | StartKey::Redo => None,
            StartKey::Left | StartKey::Right if matches!(self.focus, Some(Target::Segment(RowId::RingFilter, _))) => None,
            StartKey::Escape => {
                let naming = self.model.ring.view.sheet.as_ref().is_some_and(|sheet| sheet.naming.is_some());
                if naming {
                    self.close_ring_name();
                } else {
                    self.close_ring_sheet();
                }
                Some(SettingsOutcome::redraw(true))
            }
            StartKey::Up | StartKey::Down => Some(self.walk_ring_offers(key == StartKey::Down)),
            _ => Some(SettingsOutcome::unchanged()),
        }
    }

    /// Up or Down: from the filter through the offers to "A second ring
    /// here".
    fn walk_ring_offers(&mut self, down: bool) -> SettingsOutcome {
        let offered = self.model.ring.offered();
        let filter = Target::Segment(RowId::RingFilter, self.chosen(RowId::RingFilter).unwrap_or(0));
        let mut stops = vec![filter];
        stops.extend(offered.iter().map(|at| Target::Ring(RingPart::Offer(*at))));
        let naming = self.model.ring.view.sheet.as_ref().is_some_and(|sheet| sheet.naming.is_some());
        if self.takes_second() && !naming {
            stops.push(Target::Ring(RingPart::Second));
        }
        let at = self.focus.and_then(|focus| stops.iter().position(|stop| *stop == focus));
        let next = match (at, down) {
            (Some(at), true) => (at + 1).min(stops.len() - 1),
            (Some(at), false) => at.saturating_sub(1),
            (None, true) => 1.min(stops.len() - 1),
            (None, false) => stops.len() - 1,
        };
        self.focus = Some(stops[next]);
        if let Some(sheet) = self.model.ring.view.sheet.as_mut() {
            sheet.reveal = true;
        }
        SettingsOutcome::redraw(true)
    }

    /// The one offer Tab stops on: the one focused while it shows, else the
    /// first that does.
    pub(in crate::ui) fn ring_offer_stop(&self) -> Option<RingPart> {
        let shows = |part: RingPart| self.hits.iter().any(|(_, target)| *target == Target::Ring(part));
        match self.focus {
            Some(Target::Ring(part @ RingPart::Offer(_))) if shows(part) => Some(part),
            _ => self.hits.iter().find_map(|(_, target)| match target {
                Target::Ring(part @ RingPart::Offer(_)) => Some(*part),
                _ => None,
            }),
        }
    }
}
