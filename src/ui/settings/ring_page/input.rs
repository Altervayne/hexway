//! The items' card answering: Up and Down move an item one slot, its cross
//! takes it out, "Edit its ring" shows the second ring it opens. On the
//! keyboard the arrows walk the lines from any of their buttons, Alt and an
//! arrow move the line's item, Delete takes it out and Esc leaves a second
//! ring. The focus goes along with an item moved, and to a neighbour of one
//! taken out.

// -- Crate Imports --
use super::card_plan::CardPlan;
use super::follow::line_of;
use super::model::{RingPageView, RingSheet};
use super::{RingAction, RingPart, in_sheet};
use crate::config::RingEdit;
use crate::render::{LogicalRect, TextStyle};
use crate::ui::copy::Phrase;
use crate::ui::settings::outcome::{SettingsAction, SettingsOutcome};
use crate::ui::settings::pages::Page;
use crate::ui::settings::rows::RowId;
use crate::ui::settings::target::Target;
use crate::ui::settings::{SettingsView, copy};
use crate::ui::start::{StartKey, StartModifiers};

impl SettingsView {
    /// Open the page on its items, the focus on "Add an item".
    pub fn show_ring_items(&mut self) {
        let _ = self.navigate(Page::QuickRing, Some(Target::Ring(RingPart::Add)));
    }

    /// Show the second ring the item `id` opens, to fill it.
    pub fn show_second_ring(&mut self, id: &str) {
        self.close_ring_name_field();
        self.model.ring.view = RingPageView { inside: Some(id.to_owned()), sheet: None, reveal: false };
        self.focus_ring(RingPart::Add);
    }

    /// The item whose second ring the card shows.
    pub fn ring_shown(&self) -> Option<&str> {
        self.model.ring.inside().map(|(_, line)| line.id.as_str())
    }

    /// Close the sheet, what it was open for added.
    pub fn ring_item_added(&mut self) {
        if self.ring_sheet_open() {
            self.close_ring_sheet();
        }
    }

    /// Put the focus on `part`, scrolled into view.
    pub(super) fn focus_ring(&mut self, part: RingPart) {
        self.focus = Some(Target::Ring(part));
        self.model.ring.view.reveal = true;
    }

    /// What activating a part of the card or of the sheet does; `None` for a
    /// target of another page.
    pub(in crate::ui) fn ring_activate(&mut self, target: Target) -> Option<SettingsOutcome> {
        // Nothing of a sheet that is not there answers.
        if in_sheet(target) && !self.ring_sheet_open() {
            return Some(SettingsOutcome::unchanged());
        }
        let part = match target {
            Target::Segment(RowId::RingFilter, index) => return Some(self.filter_ring_offers(index)),
            Target::Ring(part) => part,
            _ => return None,
        };
        Some(match part {
            RingPart::Edit(at) => {
                let Some(id) = self.model.ring.line(at).map(|line| line.id.clone()) else {
                    return Some(SettingsOutcome::unchanged());
                };
                self.show_second_ring(&id);
                self.focus_ring(RingPart::Back);
                SettingsOutcome::redraw(true)
            }
            RingPart::Back => self.leave_second_ring(),
            RingPart::Up(at) => self.move_ring_item(at, false),
            RingPart::Down(at) => self.move_ring_item(at, true),
            RingPart::Remove(at) => self.remove_ring_item(at),
            RingPart::Add if self.model.ring.is_full() => SettingsOutcome::unchanged(),
            RingPart::Add => {
                self.model.ring.view.sheet = Some(RingSheet::default());
                // On its first offer once the list is handed over.
                self.focus = Some(Target::Ring(RingPart::Close));
                SettingsOutcome::action(SettingsAction::Ring(RingAction::Offer))
            }
            RingPart::Suggest => {
                self.focus_ring(RingPart::Add);
                SettingsOutcome::action(SettingsAction::Ring(RingAction::Suggest))
            }
            RingPart::Close
            | RingPart::Offer(_)
            | RingPart::Second
            | RingPart::AddSecond
            | RingPart::Browse(_)
            | RingPart::Sheet => self.activate_ring_sheet(part),
        })
    }

    /// The change `edit` makes to the ring shown.
    pub(super) fn ring_change(&self, edit: RingEdit, said: Option<Phrase>) -> SettingsOutcome {
        let parent = self.ring_shown().map(str::to_owned);
        SettingsOutcome::action(SettingsAction::Ring(RingAction::Edit { parent, edit, said }))
    }

    fn leave_second_ring(&mut self) -> SettingsOutcome {
        let Some((at, _)) = self.model.ring.inside() else {
            return SettingsOutcome::unchanged();
        };
        self.model.ring.view = RingPageView::default();
        self.focus_ring(RingPart::Edit(at));
        SettingsOutcome::redraw(true)
    }

    fn move_ring_item(&mut self, at: usize, down: bool) -> SettingsOutcome {
        let shown = self.model.ring.shown();
        let to = if down { at + 1 } else { at.wrapping_sub(1) };
        let (Some(line), true) = (self.model.ring.line(at), to < shown.len()) else {
            return SettingsOutcome::unchanged();
        };
        let edit = RingEdit::Move { id: line.id.clone(), slot: to as u8 + 1 };
        // An empty slot swapped to the end is no longer listed.
        let last = if to + 1 == at && at + 1 == shown.len() && shown[to].is_none() { to } else { shown.len() - 1 };
        let part = match (down, to) {
            (false, 0) if last == 0 => RingPart::Remove(to),
            (true, to) if to < last => RingPart::Down(to),
            (false, 0) => RingPart::Down(to),
            _ => RingPart::Up(to),
        };
        self.focus_ring(part);
        self.ring_change(edit, None)
    }

    fn remove_ring_item(&mut self, at: usize) -> SettingsOutcome {
        let Some(line) = self.model.ring.line(at) else {
            return SettingsOutcome::unchanged();
        };
        let said = Phrase::new(copy::RING_REMOVED).with("name", line.face.name.clone());
        let edit = RingEdit::Remove { id: line.id.clone() };
        let shown = self.model.ring.shown();
        let filled = |at: &usize| shown[*at].is_some();
        let next = (at + 1..shown.len()).find(filled).or_else(|| (0..at).rev().find(filled));
        self.focus_ring(next.map_or(RingPart::Add, RingPart::Remove));
        self.ring_change(edit, Some(said))
    }

    // ############
    // # Keyboard #
    // ############

    /// A key the page answers before the window does: every one but the
    /// focus's and the history's while the sheet is open.
    pub(in crate::ui) fn ring_key(&mut self, key: StartKey, modifiers: StartModifiers, repeat: bool) -> Option<SettingsOutcome> {
        if self.model.ring.view.sheet.is_some() {
            return self.ring_sheet_key(key);
        }
        if key == StartKey::Escape {
            let innermost = self.confirm.is_none()
                && self.sheet.is_none()
                && self.search.is_empty()
                && !self.status.as_ref().is_some_and(|status| status.guard.is_some());
            let leaves = innermost && self.page == Page::QuickRing && self.model.ring.inside().is_some();
            return leaves.then(|| self.leave_second_ring());
        }
        let Some(Target::Ring(part)) = self.focus else {
            return None;
        };
        let at = line_of(part)?;
        match key {
            StartKey::Up | StartKey::Down if modifiers.alt => Some(self.move_ring_item(at, key == StartKey::Down)),
            StartKey::Up | StartKey::Down => {
                let down = key == StartKey::Down;
                let count = self.model.ring.shown().len();
                let filled = |to: &usize| self.model.ring.line(*to).is_some();
                let next = if down { (at + 1..count).find(filled) } else { (0..at).rev().find(filled) };
                if let Some(to) = next {
                    self.focus_ring(self.ring_part_on(part, to, count));
                }
                Some(SettingsOutcome::redraw(next.is_some()))
            }
            StartKey::Delete if repeat => Some(SettingsOutcome::unchanged()),
            StartKey::Delete => Some(self.remove_ring_item(at)),
            _ => None,
        }
    }

    /// The button of line `to` under `part`, or its cross where that button
    /// is dimmed or absent.
    fn ring_part_on(&self, part: RingPart, to: usize, count: usize) -> RingPart {
        match part {
            RingPart::Up(_) if to > 0 => RingPart::Up(to),
            RingPart::Down(_) if to + 1 < count => RingPart::Down(to),
            RingPart::Edit(_) if self.model.ring.line(to).is_some_and(|line| line.kind == super::RingKind::Second) => {
                RingPart::Edit(to)
            }
            _ => RingPart::Remove(to),
        }
    }

    /// Scroll the part of the card the focus was just put on into view.
    pub(in crate::ui) fn reveal_ring_line(&mut self, measure: &dyn Fn(&str, TextStyle) -> f32) {
        if !self.model.ring.view.reveal {
            return;
        }
        let Some(card) = self.layout.row(RowId::RingItems).map(|row| row.control) else {
            return;
        };
        self.model.ring.view.reveal = false;
        let Some(Target::Ring(part)) = self.focus else {
            return;
        };
        let ring = &self.model.ring;
        if ring.is_first_use() || part == RingPart::Back {
            return self.scroll_into_view(LogicalRect { bottom: card.top + 48.0, ..card });
        }
        let plan = CardPlan::of(ring, card.width(), measure, self.catalog);
        let at = line_of(part).unwrap_or(plan.lines).min(plan.lines);
        let top = card.top + plan.line_top(at);
        let bottom = if at == plan.lines { card.bottom } else { top + plan.line };
        self.scroll_into_view(LogicalRect { top, bottom, ..card });
    }
}
