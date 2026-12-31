//! The items' card answering a press: a slot is chosen, a free one opens the
//! sheet for that place, a second ring opens on a double click, and the
//! strip's buttons act on the chosen item. The focus stays on the slot acted
//! on.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::card_plan::CardPlan;
use super::model::{RingKind, RingPageView, RingSheet};
use super::{RingAction, RingPart, in_sheet};
use crate::config::{Edit, RingEdit, RingEditor, RingSpot, SettingKey};
use crate::render::{LogicalPoint, LogicalRect, TextStyle};
use crate::ui::copy::Phrase;
use crate::ui::settings::outcome::{SettingsAction, SettingsOutcome};
use crate::ui::settings::pages::Page;
use crate::ui::settings::rows::RowId;
use crate::ui::settings::target::Target;
use crate::ui::settings::{SettingsView, copy};

/// The two views, in the order the card offers them.
const VIEWS: [RingEditor; 2] = [RingEditor::Ring, RingEditor::List];

impl SettingsView {
    /// Open the page on its items, the focus on "Add an item".
    pub fn show_ring_items(&mut self) {
        let _ = self.navigate(Page::QuickRing, Some(Target::Ring(RingPart::Add)));
    }

    /// Show the second ring the item `id` opens, to fill it.
    pub fn show_second_ring(&mut self, id: &str) {
        self.close_ring_name_field();
        self.model.ring.view = RingPageView { inside: Some(id.to_owned()), ..RingPageView::default() };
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

    /// Put the focus on `part`, scrolled into view. A slot so focused is the
    /// chosen one.
    pub(super) fn focus_ring(&mut self, part: RingPart) {
        if let RingPart::Slot(at) = part {
            self.model.ring.view.chosen = Some(at);
            self.model.ring.view.moving = false;
        }
        self.focus = Some(Target::Ring(part));
        self.model.ring.view.reveal = true;
    }

    /// The place of the view the card shows among its two.
    pub(in crate::ui) fn ring_view_index(&self) -> usize {
        usize::from(self.model.settings.ring.editor == RingEditor::List)
    }

    /// Whether `config.ini` sets the view.
    pub(super) fn ring_view_locked(&self) -> bool {
        self.model.settings.is_locked(SettingKey::RingEditor)
    }

    /// The one slot the focus stops on: the chosen one, else the first.
    pub(in crate::ui) fn ring_stop(&self) -> usize {
        self.model.ring.view.chosen.unwrap_or(0)
    }

    pub(super) fn ring_is_free(&self, at: usize) -> bool {
        at < self.model.ring.places() && self.model.ring.line(at).is_none()
    }

    /// The gaps a plus shows in: between two items, while the ring has room.
    /// In a second ring the way back counts as one.
    pub(super) fn ring_gaps(&self) -> Vec<usize> {
        let ring = &self.model.ring;
        let count = ring.shown().len();
        if count == 0 || ring.is_full() {
            return Vec::new();
        }
        let inside = ring.inside().is_some();
        let filled = |at: usize| ring.line(at).is_some();
        let open = |gap: usize| match inside {
            true => (gap == 0 || filled(gap - 1)) && (gap == count || filled(gap)),
            false => filled(gap - 1) && filled(gap % count),
        };
        (usize::from(!inside)..=count).filter(|gap| open(*gap)).collect()
    }

    /// A click on slot `at`: it is chosen; a free one opens the sheet for it,
    /// and in the ring a second click opens a second ring.
    fn ring_click(&mut self, at: usize, position: LogicalPoint, now: Instant) -> SettingsOutcome {
        let first = self.ring_input.slot_click.replace((at, now, position));
        let double = first.is_some_and(|(slot, when, from)| slot == at && self.text_pointer.is_double((when, from), (now, position)));
        self.focus_ring(RingPart::Slot(at));
        self.model.ring.view.reveal = false;
        match self.model.ring.line(at) {
            None => self.open_ring_sheet(RingSpot::Slot(at as u8 + 1)),
            Some(line) if double && line.kind == RingKind::Second && self.ring_view_index() == 0 => self.open_second_ring(at),
            Some(_) => SettingsOutcome::redraw(true),
        }
    }

    /// A press and release on `target`, noting a click that opened or closed
    /// the sheet.
    pub(in crate::ui) fn ring_release(&mut self, target: Target, position: LogicalPoint, now: Instant) -> SettingsOutcome {
        let sheet = self.ring_sheet_open();
        let outcome = match target {
            Target::Ring(RingPart::Slot(at)) => self.ring_click(at, position, now),
            other => self.activate(other, now),
        };
        self.note_ring_click(sheet, position, now);
        outcome
    }

    pub(super) fn open_ring_sheet(&mut self, spot: RingSpot) -> SettingsOutcome {
        self.model.ring.view.sheet = Some(RingSheet { spot, ..RingSheet::default() });
        // On its first offer once the list is handed over.
        self.focus = Some(Target::Ring(RingPart::Close));
        SettingsOutcome::action(SettingsAction::Ring(RingAction::Offer))
    }

    pub(super) fn open_second_ring(&mut self, at: usize) -> SettingsOutcome {
        let Some(id) = self.model.ring.line(at).map(|line| line.id.clone()) else {
            return SettingsOutcome::unchanged();
        };
        self.show_second_ring(&id);
        self.focus_ring(RingPart::Back);
        SettingsOutcome::redraw(true)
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
        let chosen = self.model.ring.chosen().map(|(at, line)| (at, line.id.clone(), line.face.name.clone()));
        Some(match part {
            RingPart::Slot(at) => {
                self.focus_ring(part);
                match self.model.ring.line(at) {
                    None => self.open_ring_sheet(RingSpot::Slot(at as u8 + 1)),
                    Some(line) if line.kind == RingKind::Second => self.open_second_ring(at),
                    Some(_) => SettingsOutcome::redraw(true),
                }
            }
            RingPart::Edit(at) => self.open_second_ring(at),
            RingPart::Open => match chosen {
                Some((at, _, _)) => self.open_second_ring(at),
                None => SettingsOutcome::unchanged(),
            },
            RingPart::Back | RingPart::BackCell => self.leave_second_ring(),
            RingPart::Shut(at) => self.close_ring_slot(at),
            RingPart::Remove(at) => self.remove_ring_item(at),
            RingPart::Drop => match chosen {
                Some((at, _, _)) => self.remove_ring_item(at),
                None => SettingsOutcome::unchanged(),
            },
            RingPart::Gap(gap) => self.open_ring_sheet(RingSpot::Before(gap as u8 + 1)),
            RingPart::View(index) => self.choose_ring_view(index),
            RingPart::Again => match chosen {
                Some((at, _, _)) => self.open_ring_sheet(RingSpot::Slot(at as u8 + 1)),
                None => SettingsOutcome::unchanged(),
            },
            RingPart::Out => match chosen {
                Some((at, id, name)) => {
                    let said = Phrase::new(copy::RING_WENT_OUT).with("name", name);
                    self.focus_ring(RingPart::Slot(at));
                    self.ring_change(RingEdit::Transfer { id, to: None, spot: RingSpot::Free }, Some(said))
                }
                None => SettingsOutcome::unchanged(),
            },
            RingPart::Into(None) => {
                self.model.ring.view.moving = true;
                let first = self.model.ring.seconds().next().map(|(slot, _)| slot);
                if let Some(first) = first {
                    self.focus_ring(RingPart::Into(Some(first)));
                }
                SettingsOutcome::redraw(true)
            }
            RingPart::Into(Some(slot)) => {
                let held = self.model.ring.line(slot).map(|held| (held.id.clone(), held.face.name.clone()));
                match (chosen, held) {
                    (Some((at, id, name)), Some((to, ring))) => {
                        let said = Phrase::new(copy::RING_WENT_INTO).with("name", name).with("ring", ring);
                        self.focus_ring(RingPart::Slot(at));
                        self.ring_change(RingEdit::Transfer { id, to: Some(to), spot: RingSpot::Free }, Some(said))
                    }
                    _ => SettingsOutcome::unchanged(),
                }
            }
            RingPart::Add if self.model.ring.is_full() => SettingsOutcome::unchanged(),
            RingPart::Add => self.open_ring_sheet(RingSpot::Free),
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

    /// Show the items the other way from now on, as one step.
    fn choose_ring_view(&mut self, index: usize) -> SettingsOutcome {
        let Some(view) = VIEWS.get(index).copied().filter(|view| *view != self.model.settings.ring.editor) else {
            return SettingsOutcome::unchanged();
        };
        SettingsOutcome::action(SettingsAction::Commit {
            label: Phrase::new(copy::STEP_RING_EDITOR),
            edits: vec![Edit::RingEditor(view)],
            coalesce: None,
            announce: false,
        })
    }

    /// The change `edit` makes to the ring shown.
    pub(super) fn ring_change(&self, edit: RingEdit, said: Option<Phrase>) -> SettingsOutcome {
        let parent = self.ring_shown().map(str::to_owned);
        SettingsOutcome::action(SettingsAction::Ring(RingAction::Edit { parent, edit, said }))
    }

    pub(super) fn leave_second_ring(&mut self) -> SettingsOutcome {
        let Some((at, _)) = self.model.ring.inside() else {
            return SettingsOutcome::unchanged();
        };
        self.model.ring.view = RingPageView::default();
        self.focus_ring(RingPart::Slot(at));
        SettingsOutcome::redraw(true)
    }

    /// Remove the item on slot `at`, which stays free.
    pub(super) fn remove_ring_item(&mut self, at: usize) -> SettingsOutcome {
        let Some(line) = self.model.ring.line(at) else {
            return SettingsOutcome::unchanged();
        };
        let said = Phrase::new(copy::RING_REMOVED).with("name", line.face.name.clone());
        let edit = RingEdit::Remove { id: line.id.clone() };
        self.focus_ring(RingPart::Slot(at));
        self.ring_change(edit, Some(said))
    }

    /// Take the free slot `at` out of the ring.
    pub(super) fn close_ring_slot(&mut self, at: usize) -> SettingsOutcome {
        let count = self.model.ring.shown().len();
        if at >= count || self.model.ring.line(at).is_some() {
            return SettingsOutcome::unchanged();
        }
        let said = Phrase::new(copy::RING_SHUT).with("slot", (at + 1).to_string());
        self.focus_ring(RingPart::Slot(at.min(count.saturating_sub(2))));
        self.ring_change(RingEdit::Close { slot: at as u8 + 1 }, Some(said))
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
        if self.model.ring.is_first_use() {
            return self.scroll_into_view(card);
        }
        let plan = CardPlan::of(&self.model, card.width(), measure, self.catalog);
        let (top, bottom) = plan.band_of(part);
        self.scroll_into_view(LogicalRect { top: card.top + top, bottom: card.top + bottom, ..card });
    }
}
