//! The notch opened: what the card shows, the pointer and the keyboard on it,
//! and what they ask of the application. A notch that is open stays so until
//! it is told to fold.

// -- Std Imports --
use std::ops::Range;
use std::time::Instant;

// -- Crate Imports --
use super::card::{CardAct, CardNotice, CardPart, ShelfCard};
use super::notch::{ShelfNotch, Stage};
use super::slots::ShelfSlot;
use crate::locale::Catalog;
use crate::render::{DpiScale, LogicalPoint, MeasureContext};
use crate::ui::IconRequest;

/// What the card shows.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ShelfContent {
    pub slots: Vec<ShelfSlot>,
    pub notice: Option<CardNotice>,
}

/// The pointer on the open notch.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum CardPointer {
    Moved(LogicalPoint),
    Left,
    Pressed(LogicalPoint),
    Released(LogicalPoint),
    /// The wheel turned, in notches, towards the start for a positive count.
    Wheel(f32),
}

/// A key the card hears.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CardKey {
    Next,
    Back,
    Left,
    Right,
    Up,
    Down,
    First,
    Last,
    Press,
    Remove,
    Paste,
    Undo,
    Close,
}

/// What came of an input: whether the card draws otherwise, and what it asks.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CardOutcome {
    pub redraw: bool,
    pub act: Option<CardAct>,
}

impl CardOutcome {
    const NOTHING: CardOutcome = CardOutcome { redraw: false, act: None };
    const REDRAW: CardOutcome = CardOutcome { redraw: true, act: None };

    fn asks(act: Option<CardAct>) -> CardOutcome {
        CardOutcome { redraw: true, act }
    }
}

impl ShelfNotch {
    /// Whether it is open on its card, files dragged over that or not.
    pub fn is_open(&self) -> bool {
        matches!(self.stage, Stage::Open | Stage::Receives { on_card: true })
    }

    /// Open at `now` on `content`.
    pub fn open(&mut self, content: &ShelfContent, (catalog, measure): (&Catalog, &MeasureContext<'_>), now: Instant) {
        self.card = Some(ShelfCard::new(content.slots.clone(), content.notice.as_ref(), self.screen(), (catalog, measure)));
        (self.pointed, self.turns, self.stage) = (false, None, Stage::Open);
        self.set_out(now);
    }

    /// Show `content` on the open card. Returns whether it is open.
    pub fn show(&mut self, content: &ShelfContent, (catalog, measure): (&Catalog, &MeasureContext<'_>), now: Instant) -> bool {
        let Some(before) = self.card.take().filter(|_| self.is_open()) else {
            return false;
        };
        let mut card = ShelfCard::new(content.slots.clone(), content.notice.as_ref(), self.screen(), (catalog, measure));
        card.follow(&before);
        self.card = Some(card);
        self.set_out(now);
        true
    }

    /// Take how far across and down the pointer goes with a file's slot
    /// pressed before that drags the file.
    pub fn follow_drag_distance(&mut self, distance: (f32, f32)) {
        self.drag_distance = distance;
    }

    /// Bring the first of its files into sight.
    pub fn show_first(&mut self) {
        if let Some(card) = &mut self.card {
            card.scroll_to(0.0);
        }
    }

    /// The files of the open card in sight or about to be, by their places.
    pub fn near(&self, scale: DpiScale) -> Option<Range<usize>> {
        self.card.as_ref().filter(|_| self.is_open()).map(|card| card.near(scale))
    }

    /// What the card needs of the workers to show the icons and thumbnails of
    /// the files near.
    pub fn icon_requests(&self, scale: DpiScale) -> Vec<IconRequest> {
        self.card.as_ref().filter(|_| self.is_open()).map(|card| card.icon_requests(scale)).unwrap_or_default()
    }

    /// Whether the card in sight draws an icon under any of `keys`.
    pub fn draws_any(&self, keys: &[u64], scale: DpiScale) -> bool {
        self.icon_requests(scale).iter().any(|request| keys.contains(&request.key))
    }

    /// The pointer did `event` on the open card.
    pub fn card_pointer(&mut self, event: CardPointer) -> CardOutcome {
        let (band, distance) = (self.band.height, self.drag_distance);
        let Some(card) = self.card.as_mut().filter(|_| self.stage == Stage::Open) else {
            return CardOutcome::NOTHING;
        };
        if let CardPointer::Moved(point) | CardPointer::Pressed(point) | CardPointer::Released(point) = event {
            card.point_at(point);
        }
        match event {
            CardPointer::Moved(point) => {
                if let Some(index) = card.drag_to(point, distance) {
                    return CardOutcome::asks(Some(CardAct::Drag(index)));
                }
                let on = card.part_at(point);
                let changed = std::mem::replace(&mut card.hovered, on) != on;
                CardOutcome { redraw: changed, act: None }
            }
            CardPointer::Left => {
                (card.pointer, card.pressed_at, card.dragged) = (None, None, false);
                CardOutcome { redraw: card.hovered.take().is_some() | card.pressed.take().is_some(), act: None }
            }
            CardPointer::Pressed(point) => {
                card.pressed = card.part_at(point);
                (card.hovered, card.focused) = (card.pressed, None);
                (card.pressed_at, card.dragged) = (Some(point), false);
                CardOutcome::REDRAW
            }
            CardPointer::Released(point) => {
                let (on, pressed) = (card.part_at(point), card.pressed.take());
                card.pressed_at = None;
                if std::mem::take(&mut card.dragged) {
                    return CardOutcome::NOTHING;
                }
                // On the bar's own row there is only the notch's cell.
                if pressed.is_none() && on.is_none() && point.y < band {
                    return CardOutcome::asks(Some(CardAct::Close));
                }
                CardOutcome::asks(pressed.filter(|pressed| on == Some(*pressed)).and_then(|part| card.act_of(part)))
            }
            CardPointer::Wheel(notches) => {
                let moved = card.turn(-notches);
                if moved {
                    card.hovered = None;
                }
                CardOutcome { redraw: moved, act: None }
            }
        }
    }

    /// `key` went down with the keyboard on the open card.
    pub fn card_key(&mut self, key: CardKey) -> CardOutcome {
        let Some(card) = self.card.as_mut().filter(|_| self.stage == Stage::Open) else {
            return CardOutcome::NOTHING;
        };
        let to = match key {
            CardKey::Close => return CardOutcome::asks(Some(CardAct::Close)),
            CardKey::Paste => return CardOutcome::asks(Some(CardAct::Paste)),
            CardKey::Undo => return CardOutcome::asks(card.head_parts().any(|part| part == CardPart::Undo).then_some(CardAct::Undo)),
            CardKey::Press => return CardOutcome::asks(card.focused.and_then(|part| card.act_of(part))),
            CardKey::Remove => {
                let Some(CardPart::Slot(index)) = card.focused else {
                    return CardOutcome::NOTHING;
                };
                return CardOutcome::asks(Some(CardAct::Remove(index)));
            }
            key => card.beside(key),
        };
        card.focused = Some(to);
        if let CardPart::Slot(index) = to {
            card.show_slot(index);
        }
        CardOutcome::REDRAW
    }
}

impl ShelfCard {
    /// Where the keyboard goes from where it is with `key`. The first key
    /// goes to the first file, or to the first button with none.
    fn beside(&self, key: CardKey) -> CardPart {
        let heads: Vec<CardPart> = self.head_parts().collect();
        let first = if self.slots.is_empty() { heads[0] } else { CardPart::Slot(0) };
        let Some(from) = self.focused else {
            return first;
        };
        let last = self.slots.len().saturating_sub(1);
        let head = heads.iter().position(|part| *part == from);
        let all = heads.len() + self.slots.len();
        let at = |place: usize| heads.get(place).copied().unwrap_or_else(|| CardPart::Slot(place.saturating_sub(heads.len())));
        match (from, key) {
            (CardPart::Slot(index), CardKey::Left) => CardPart::Slot(index.saturating_sub(1)),
            (CardPart::Slot(index), CardKey::Right) => CardPart::Slot((index + 1).min(last)),
            (CardPart::Slot(_), CardKey::First) => CardPart::Slot(0),
            (CardPart::Slot(_), CardKey::Last) => CardPart::Slot(last),
            (CardPart::Slot(index), CardKey::Up) => self.across_rows(index, false).map_or(heads[0], CardPart::Slot),
            (CardPart::Slot(index), CardKey::Down) => CardPart::Slot(self.across_rows(index, true).unwrap_or(index)),
            (_, CardKey::Down) if head.is_some() => first,
            (_, CardKey::Next | CardKey::Back) => {
                let place = head.unwrap_or_else(|| heads.len() + if let CardPart::Slot(index) = from { index } else { 0 });
                at(if key == CardKey::Next { place + 1 } else { place + all - 1 } % all)
            }
            (_, CardKey::Left | CardKey::First) => head.map_or(from, |head| if key == CardKey::First { heads[0] } else { heads[head.saturating_sub(1)] }),
            (_, CardKey::Right | CardKey::Last) => {
                let end = heads.len() - 1;
                head.map_or(from, |head| heads[if key == CardKey::Last { end } else { (head + 1).min(end) }])
            }
            _ => from,
        }
    }
}
