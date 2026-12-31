//! An item dragged on the card. A press on a slot lifts it past 8 DIP;
//! letting go on an item swaps the two, between two inserts, on a second ring
//! moves it in, on the strip removes it, and anywhere else puts it back. Held
//! over a second ring, or over the way back out of one, it opens it. What the
//! strip says of a drop and what the drop does are worked out in one place.

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::aim::RingOver;
use super::model::{RingKind, RingLine, RingPageView};
use super::{RingAction, RingPart};
use crate::config::{RingEdit, RingSpot};
use crate::render::LogicalPoint;
use crate::ui::copy::Phrase;
use crate::ui::settings::band_list::LIFT_DISTANCE;
use crate::ui::settings::outcome::{SettingsAction, SettingsOutcome};
use crate::ui::settings::target::Target;
use crate::ui::settings::{SettingsView, copy};
use crate::ui::RingFace;

/// How long an item rests on a second ring, or on the way back, to open it.
const HOLD: Duration = Duration::from_millis(600);

/// A slot pressed, and once it is lifted what it carries.
#[derive(Clone, Debug)]
pub(super) struct RingDrag {
    press: LogicalPoint,
    pub(super) at: LogicalPoint,
    pub(super) lifted: bool,
    /// The second ring it was taken from; none is the first ring.
    from: Option<String>,
    pub(super) slot: usize,
    /// No item: a free line.
    id: Option<String>,
    second: bool,
    pub(super) face: Option<RingFace>,
    /// What it is over, and since when.
    rest: (RingOver, Option<Instant>),
}

/// The change letting go would make.
struct Landing {
    parent: Option<String>,
    edit: RingEdit,
    said: Option<Phrase>,
    words: String,
}

impl SettingsView {
    /// A press on slot `at`: its item, or in the list its free line, may be
    /// dragged from here.
    pub(in crate::ui) fn ring_drag_press(&mut self, target: Option<Target>, position: LogicalPoint) {
        let Some(Target::Ring(RingPart::Slot(at))) = target else {
            return;
        };
        let line = self.model.ring.line(at);
        if line.is_none() && self.model.ring.places() > self.model.ring.shown().len() {
            return;
        }
        if line.is_none() && self.ring_view_index() == 0 {
            return;
        }
        self.ring_input.drag = Some(RingDrag {
            press: position,
            at: position,
            lifted: false,
            from: self.ring_shown().map(str::to_owned),
            slot: at,
            id: line.map(|line| line.id.clone()),
            second: line.is_some_and(|line| line.kind == RingKind::Second),
            face: line.map(|line| line.face.clone()),
            rest: (RingOver::Nothing, None),
        });
    }

    /// The pointer moved with a slot pressed; `None` when none is.
    pub(in crate::ui) fn ring_drag_move(&mut self, position: LogicalPoint, now: Instant) -> Option<SettingsOutcome> {
        let over = self.ring_aim(position);
        let drag = self.ring_input.drag.as_mut()?;
        drag.at = position;
        if !drag.lifted {
            if (position.x - drag.press.x).hypot(position.y - drag.press.y) < LIFT_DISTANCE {
                return Some(SettingsOutcome::unchanged());
            }
            drag.lifted = true;
            let slot = drag.slot;
            self.model.ring.view.chosen = Some(slot);
            self.model.ring.view.moving = false;
            self.hover = None;
            return Some(SettingsOutcome::redraw(true));
        }
        if drag.rest.0 != over {
            drag.rest = (over, Some(now));
        }
        Some(SettingsOutcome::redraw(true))
    }

    /// The press ended; `None` when nothing was lifted, which leaves it a
    /// click.
    pub(in crate::ui) fn ring_drag_release(&mut self, position: LogicalPoint) -> Option<SettingsOutcome> {
        let drag = self.ring_input.drag.take().filter(|drag| drag.lifted)?;
        self.pressed = None;
        let over = self.ring_aim(position);
        let Some(landing) = self.ring_landing(&drag, over) else {
            self.ring_drag_home(&drag);
            return Some(SettingsOutcome::redraw(true));
        };
        let slot = match over {
            RingOver::Slot(at) => Some(at),
            _ => None,
        };
        self.focus_ring(RingPart::Slot(slot.unwrap_or(drag.slot).min(self.model.ring.places() - 1)));
        Some(SettingsOutcome::action(SettingsAction::Ring(RingAction::Edit {
            parent: landing.parent,
            edit: landing.edit,
            said: landing.said,
        })))
    }

    /// Drop the drag with nothing changed; says whether one was lifted.
    pub(in crate::ui) fn ring_drag_cancel(&mut self) -> bool {
        let Some(drag) = self.ring_input.drag.take().filter(|drag| drag.lifted) else {
            return false;
        };
        self.pressed = None;
        self.ring_drag_home(&drag);
        true
    }

    /// Show the ring the item was taken from again.
    fn ring_drag_home(&mut self, drag: &RingDrag) {
        if self.ring_shown().map(str::to_owned) != drag.from {
            self.model.ring.view = RingPageView { inside: drag.from.clone(), ..RingPageView::default() };
        }
        self.focus_ring(RingPart::Slot(drag.slot.min(self.model.ring.places() - 1)));
    }

    /// Whether an item is carried.
    pub(in crate::ui) fn ring_dragging(&self) -> bool {
        self.ring_input.drag.as_ref().is_some_and(|drag| drag.lifted)
    }

    pub(super) fn drag_over(&self) -> Option<RingOver> {
        self.ring_input.drag.as_ref().filter(|drag| drag.lifted).map(|drag| drag.rest.0)
    }

    /// The slot of the ring shown whose item is carried.
    pub(super) fn carried_slot(&self) -> Option<usize> {
        let drag = self.ring_input.drag.as_ref().filter(|drag| drag.lifted)?;
        (drag.from.as_deref() == self.ring_shown()).then_some(drag.slot)
    }

    /// What the strip says while an item is carried, and whether the pointer
    /// is on it.
    pub(super) fn drag_words(&self) -> Option<(String, bool)> {
        let drag = self.ring_input.drag.as_ref().filter(|drag| drag.lifted)?;
        let landing = self.ring_landing(drag, drag.rest.0);
        let words = landing.map_or_else(|| self.catalog.text(copy::RING_DROP_HOME).to_owned(), |landing| landing.words);
        Some((words, drag.rest.0 == RingOver::Strip))
    }

    /// The second ring, or the way out of one, the carried item rests on.
    fn ring_opens_under(&self, drag: &RingDrag) -> Option<Option<String>> {
        drag.id.as_ref()?;
        match drag.rest.0 {
            RingOver::Back => self.ring_shown().map(|_| None),
            RingOver::Slot(at) if !drag.second && self.ring_shown().is_none() => {
                let line = self.model.ring.line(at).filter(|line| line.kind == RingKind::Second)?;
                Some(Some(line.id.clone()))
            }
            _ => None,
        }
    }

    /// How long until the item's rest opens what it is over.
    pub(in crate::ui) fn ring_hold_wait(&self, now: Instant) -> Option<Duration> {
        let drag = self.ring_input.drag.as_ref().filter(|drag| drag.lifted)?;
        self.ring_opens_under(drag)?;
        let since = drag.rest.1?;
        Some(HOLD.saturating_sub(now.saturating_duration_since(since)).max(Duration::from_millis(1)))
    }

    /// Open what the carried item rested on long enough; says whether it did.
    pub fn ring_hold_due(&mut self, now: Instant) -> bool {
        let Some(drag) = self.ring_input.drag.as_ref().filter(|drag| drag.lifted) else {
            return false;
        };
        let rested = drag.rest.1.is_some_and(|since| now.saturating_duration_since(since) >= HOLD);
        let Some(inside) = self.ring_opens_under(drag).filter(|_| rested) else {
            return false;
        };
        self.model.ring.view = RingPageView { inside, ..RingPageView::default() };
        if let Some(drag) = self.ring_input.drag.as_mut() {
            drag.rest = (RingOver::Nothing, None);
        }
        true
    }

    // ########
    // # Drop #
    // ########

    fn ring_landing(&self, drag: &RingDrag, over: RingOver) -> Option<Landing> {
        let ring = &self.model.ring;
        let here = self.ring_shown().map(str::to_owned);
        let same = here == drag.from;
        let name = drag.face.as_ref().map(|face| face.name.clone()).unwrap_or_default();
        let landing = |edit, said, words| Some(Landing { parent: drag.from.clone(), edit, said, words });
        let fill = |key| self.catalog.fill(key, [name.as_str()]);
        let text = |key| self.catalog.text(key).to_owned();
        let moved = |name: &str, slot: usize| {
            Some(Phrase::new(copy::RING_MOVED).with("name", name.to_owned()).with("slot", (slot + 1).to_string()))
        };
        // Where an item from another ring says it went.
        let arrived = || match ring.inside() {
            Some((_, held)) => {
                Some(Phrase::new(copy::RING_WENT_INTO).with("name", name.clone()).with("ring", held.face.name.clone()))
            }
            None => Some(Phrase::new(copy::RING_WENT_OUT).with("name", name.clone())),
        };
        match over {
            RingOver::Nothing => None,
            RingOver::Strip => match &drag.id {
                Some(id) => {
                    let said = Phrase::new(copy::RING_REMOVED).with("name", name.clone());
                    landing(RingEdit::Remove { id: id.clone() }, Some(said), fill(copy::RING_DROP_REMOVE))
                }
                None => {
                    let said = Phrase::new(copy::RING_SHUT).with("slot", (drag.slot + 1).to_string());
                    landing(RingEdit::Close { slot: drag.slot as u8 + 1 }, Some(said), text(copy::RING_DROP_CLOSE))
                }
            },
            RingOver::Back => {
                let id = drag.id.clone().filter(|_| same && drag.from.is_some())?;
                let edit = RingEdit::Transfer { id, to: None, spot: RingSpot::Free };
                let said = Phrase::new(copy::RING_WENT_OUT).with("name", name.clone());
                landing(edit, Some(said), text(copy::RING_DROP_OUT))
            }
            RingOver::Slot(at) => {
                if same && at == drag.slot {
                    return None;
                }
                let target: Option<&RingLine> = ring.line(at);
                let Some(id) = drag.id.clone() else {
                    let other = target.filter(|_| same)?;
                    let edit = RingEdit::Move { id: other.id.clone(), slot: drag.slot as u8 + 1 };
                    let words = self.catalog.fill(copy::RING_DROP_SWAP, [other.face.name.as_str()]);
                    return landing(edit, moved(&other.face.name, drag.slot), words);
                };
                let opens = target.filter(|held| held.kind == RingKind::Second && !drag.second);
                if let Some(held) = opens {
                    let edit = RingEdit::Transfer { id, to: Some(held.id.clone()), spot: RingSpot::Free };
                    let said = Phrase::new(copy::RING_WENT_INTO).with("name", name.clone()).with("ring", held.face.name.clone());
                    return landing(edit, Some(said), self.catalog.fill(copy::RING_DROP_INTO, [held.face.name.as_str()]));
                }
                let slot_words = || self.catalog.fill(copy::RING_DROP_SLOT, [(at + 1).to_string().as_str()]);
                if !same {
                    let edit = RingEdit::Transfer { id, to: here.clone(), spot: RingSpot::Slot(at as u8 + 1) };
                    return landing(edit, arrived(), slot_words());
                }
                let edit = RingEdit::Move { id, slot: at as u8 + 1 };
                match target {
                    Some(other) => {
                        let said = Phrase::new(copy::RING_SWAPPED).with("first", name.clone()).with("second", other.face.name.clone());
                        landing(edit, Some(said), self.catalog.fill(copy::RING_DROP_SWAP, [other.face.name.as_str()]))
                    }
                    None => landing(edit, moved(&name, at), slot_words()),
                }
            }
            RingOver::Gap(gap) => {
                if same && (gap == drag.slot || gap == drag.slot + 1) {
                    return None;
                }
                let count = ring.shown().len();
                let before = gap.checked_sub(1).or_else(|| ring.inside().is_none().then(|| count.wrapping_sub(1)));
                let after = if ring.inside().is_none() && count > 0 { gap % count } else { gap };
                let named = |at: usize| ring.line(at).map(|line| line.face.name.as_str());
                let words = match (before.and_then(named), named(after)) {
                    (Some(first), Some(second)) => self.catalog.fill(copy::RING_DROP_GAP, [first, second]),
                    _ => text(copy::RING_DROP_EDGE),
                };
                if same {
                    let edit = RingEdit::Shift { from: drag.slot as u8 + 1, before: gap as u8 + 1 };
                    let lands = if gap > drag.slot { gap - 1 } else { gap };
                    return landing(edit, drag.id.as_ref().and_then(|_| moved(&name, lands)), words);
                }
                let edit = RingEdit::Transfer { id: drag.id.clone()?, to: here.clone(), spot: RingSpot::Before(gap as u8 + 1) };
                landing(edit, arrived(), words)
            }
        }
    }
}
