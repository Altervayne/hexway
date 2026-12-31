//! The card and the sheet following what changes around them. A sheet that
//! goes takes its name field and its focus along, a second ring that goes
//! takes the focus back to the first, and what the pointer or the focus is
//! on in the sheet's list stays on the same offer when the list changes, or
//! on none, and the rows seen stay where they are. A press right after the one that opened or closed the sheet is
//! the second of a double click, and reaches nothing.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::aim::RingMap;
use super::drag::RingDrag;
use super::model::{RingOffer, RingPageModel};
use super::sheet_draw::ROW;
use super::{RingPart, in_sheet};
use crate::render::LogicalPoint;
use crate::ui::settings::SettingsView;
use crate::ui::settings::rows::RowId;
use crate::ui::settings::target::Target;

/// What the page remembers of the keys, the clicks and the drag, and of what
/// its card last drew.
#[derive(Clone, Debug, Default)]
pub(in crate::ui) struct RingInput {
    /// The character key last heard is still held, as far as is known.
    typing_held: bool,
    /// The click that opened or closed the sheet.
    sheet_click: Option<(Instant, LogicalPoint)>,
    /// The last click on a slot, which a second one may double.
    pub(super) slot_click: Option<(usize, Instant, LogicalPoint)>,
    pub(super) drag: Option<RingDrag>,
    pub(super) map: RingMap,
}

impl SettingsView {
    // ###############
    // # Fresh model #
    // ###############

    /// The model just replaced `old`, its view kept: put right what the
    /// sheet, the ring shown or the lines took along.
    pub(in crate::ui) fn follow_ring(&mut self, old: &RingPageModel) {
        let ring = &self.model.ring;
        let moved = old.inside().map(|(_, line)| &line.id) != ring.inside().map(|(_, line)| &line.id);
        let on_a_line = matches!(self.pressed, Some(Target::Ring(part)) if line_of(part).is_some());
        let same_lines = || old.lines.iter().map(id_of).eq(ring.lines.iter().map(id_of));
        // A press let go of on a line that changed under it does nothing.
        if moved || on_a_line && !same_lines() {
            self.pressed = self.pressed.filter(|target| !matches!(target, Target::Ring(_)));
        }
        // A drag of what changed under it is dropped, nothing made of it.
        if moved || !same_lines() {
            self.ring_drag_cancel();
            self.ring_input.drag = None;
        }
        self.follow_offers(&old.offers);
        self.settle_ring_focus(moved);
    }

    /// Hand the open sheet what it offers now.
    pub fn set_ring_offers(&mut self, offers: Vec<RingOffer>) {
        let old = std::mem::replace(&mut self.model.ring.offers, offers);
        self.follow_offers(&old);
    }

    /// The offers were `old`: each target on one follows it to where it now
    /// is, and an offer gone leaves the pointer on nothing and the focus on
    /// Close. The rows seen stay in place, above all the one under the
    /// pointer.
    fn follow_offers(&mut self, old: &[RingOffer]) {
        let offers = &self.model.ring.offers;
        let follow = |target: Target| match target {
            Target::Ring(RingPart::Offer(at)) => {
                let add = &old.get(at)?.add;
                offers.iter().position(|offer| offer.add == *add).map(|now| Target::Ring(RingPart::Offer(now)))
            }
            other => Some(other),
        };
        let kept = self.keep_offers_in_place(old);
        self.pressed = self.pressed.and_then(follow);
        self.hover = self.hover.and_then(follow);
        self.focus = self.focus.map(|target| follow(target).unwrap_or(Target::Ring(RingPart::Close)));
        self.hits = std::mem::take(&mut self.hits).into_iter().filter_map(|(bounds, target)| Some((bounds, follow(target)?))).collect();
        let first = self.model.ring.offered().first().copied();
        let Some(sheet) = self.model.ring.view.sheet.as_mut() else {
            return;
        };
        // The sheet just opened: its focus was waiting for the list.
        if let (false, Some(first)) = (sheet.filled, first) {
            sheet.filled = true;
            self.focus = Some(Target::Ring(RingPart::Offer(first)));
        }
        if let Some((scroll, reveal)) = kept {
            (sheet.scroll, sheet.reveal) = (scroll, sheet.reveal || reveal);
        }
    }

    /// How far down the list goes so that the offer under the pointer, else
    /// the first one seen, keeps its place on screen now the offers were
    /// `old`; and whether the focused offer, seen before, has to be scrolled
    /// back into view, which never moves the row under the pointer. `None`
    /// when nothing moved.
    fn keep_offers_in_place(&self, old: &[RingOffer]) -> Option<(f32, bool)> {
        let ring = &self.model.ring;
        let sheet = ring.view.sheet.as_ref().filter(|sheet| sheet.shown > 0.0)?;
        if old == ring.offers.as_slice() {
            return None;
        }
        let (before, after) = (ring.offered_of(old), ring.offered());
        let top_of = |row: usize| row as f32 * ROW - sheet.scroll;
        let row_of = |target: Option<Target>| {
            before.iter().position(|at| target == Some(Target::Ring(RingPart::Offer(*at))))
        };
        let now_at = |row: usize| after.iter().position(|at| ring.offers[*at].add == old[before[row]].add);
        let pointed = row_of(self.hover).or(row_of(self.pressed)).and_then(|row| Some((row, now_at(row)?)));
        let seen = (0..before.len()).filter(|row| top_of(*row) > -ROW && top_of(*row) < sheet.shown);
        let anchor = pointed.or_else(|| seen.into_iter().find_map(|row| Some((row, now_at(row)?))));
        let scroll = anchor.map_or(sheet.scroll, |(row, now)| (now as f32 * ROW - top_of(row)).max(0.0));
        let focused = row_of(self.focus).filter(|row| top_of(*row) >= 0.0 && top_of(*row) + ROW <= sheet.shown);
        let moved = focused.is_some_and(|row| now_at(row).is_some_and(|now| now != row));
        Some((scroll, moved && pointed.is_none()))
    }

    // #########
    // # Focus #
    // #########

    /// Keep the focus, and the name field, on a part that still answers.
    /// `moved` says the card shows another ring than the focus was put on.
    pub(in crate::ui) fn settle_ring_focus(&mut self, moved: bool) {
        let open = self.ring_sheet_open();
        if !open {
            self.model.ring.offers.clear();
            self.close_ring_name_field();
            self.pressed = self.pressed.filter(|target| !in_sheet(*target));
            self.hover = self.hover.filter(|target| !in_sheet(*target));
            self.hits.retain(|(_, target)| !in_sheet(*target));
        }
        let line = match self.focus {
            Some(target) if in_sheet(target) => {
                if open {
                    return;
                }
                None
            }
            Some(Target::Ring(part)) => {
                if !moved && self.ring_part_answers(part) {
                    return;
                }
                line_of(part).filter(|_| !moved)
            }
            _ => return,
        };
        self.focus_ring(self.ring_rest(line));
    }

    /// The focus as Back finds it: one inside a second ring, which a step
    /// does not hold, is put on the way out of that ring, so it is never taken
    /// for the same line of the first.
    pub(in crate::ui) fn focus_to_keep(&self) -> Option<Target> {
        let inside = self.model.ring.inside().is_some();
        self.focus.map(|focus| match focus {
            Target::Ring(_) if inside => Target::Ring(RingPart::Back),
            other => other,
        })
    }

    /// Leave the field that names a second ring, dropping what it holds.
    pub(super) fn close_ring_name_field(&mut self) {
        if self.field.as_ref().is_some_and(|field| field.row == Some(RowId::RingName)) {
            self.field = None;
            self.text_menu = None;
        }
    }

    /// Where the focus rests on the card: the slot `line` while the ring still
    /// has it, else "Add an item", or the last slot of a full ring.
    pub(super) fn ring_rest(&self, line: Option<usize>) -> RingPart {
        let ring = &self.model.ring;
        match line.filter(|at| *at < ring.shown().len()) {
            Some(at) => RingPart::Slot(at),
            None if ring.is_full() => RingPart::Slot(ring.shown().len().saturating_sub(1)),
            None => RingPart::Add,
        }
    }

    /// Whether `part` of the card is there and not dimmed.
    fn ring_part_answers(&self, part: RingPart) -> bool {
        let ring = &self.model.ring;
        let chosen = ring.chosen().map(|(_, line)| line);
        let second = |line: &super::RingLine| line.kind == super::RingKind::Second;
        match part {
            RingPart::Slot(at) => at < ring.places(),
            RingPart::Edit(at) => ring.line(at).is_some_and(second),
            RingPart::Back | RingPart::BackCell => ring.inside().is_some(),
            RingPart::Shut(at) => self.ring_is_free(at) && at < ring.shown().len(),
            RingPart::Gap(_) => false,
            RingPart::Remove(at) => ring.line(at).is_some(),
            RingPart::Open => chosen.is_some_and(second),
            RingPart::Again => chosen.is_some_and(|line| line.face.why.is_some()),
            RingPart::Out => chosen.is_some() && ring.inside().is_some(),
            RingPart::Into(slot) => {
                chosen.is_some_and(|line| !second(line))
                    && ring.inside().is_none()
                    && slot.is_none_or(|slot| ring.line(slot).is_some_and(second))
            }
            RingPart::Drop => chosen.is_some(),
            RingPart::Add => !ring.is_full(),
            RingPart::Suggest => ring.is_first_use(),
            _ => true,
        }
    }

    // #########
    // # Input #
    // #########

    /// A character key went down, not by auto-repeat.
    pub fn typed_fresh(&mut self) {
        self.ring_input.typing_held = false;
    }

    /// Note a character heard, and tell whether its key was held already.
    pub(in crate::ui) fn typing_held(&mut self) -> bool {
        std::mem::replace(&mut self.ring_input.typing_held, true)
    }

    /// Whether the press at `at` is the second of the double click whose
    /// first opened or closed the sheet.
    pub(in crate::ui) fn ring_second_click(&mut self, at: LogicalPoint, now: Instant) -> bool {
        self.ring_input.sheet_click.take().is_some_and(|first| self.text_pointer.is_double(first, (now, at)))
    }

    /// The click at `at` ended, the sheet `was_open` before it.
    pub(in crate::ui) fn note_ring_click(&mut self, was_open: bool, at: LogicalPoint, now: Instant) {
        if was_open != self.ring_sheet_open() {
            self.ring_input.sheet_click = Some((now, at));
        }
    }
}

/// The slot `part` is on.
pub(super) fn line_of(part: RingPart) -> Option<usize> {
    match part {
        RingPart::Slot(at) | RingPart::Shut(at) | RingPart::Edit(at) | RingPart::Remove(at) => Some(at),
        _ => None,
    }
}

fn id_of(line: &Option<super::RingLine>) -> Option<(&str, Vec<Option<&str>>)> {
    let line = line.as_ref()?;
    Some((line.id.as_str(), line.inner.iter().map(|held| held.as_ref().map(|held| held.id.as_str())).collect()))
}
