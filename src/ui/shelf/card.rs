//! The card the notch opens into: a head row with the shelf's name or what
//! just happened, and what can be done; under it a slot per file. With
//! nothing on the shelf it is one line. Pure of the application: it says what
//! was pressed (`CardAct`) and draws what it is given.

// -- Std Imports --
use std::ops::Range;

// -- Crate Imports --
use super::slots::{PITCH, RUN_INSET, SLOT, ShelfSlot, Slot, remove_button};
use crate::locale::Catalog;
use crate::render::{DpiScale, LogicalPoint, LogicalRect, LogicalSize, MeasureContext, TextStyle};
use crate::ui::IconRequest;
use crate::ui::copy::{SHELF_ADD, SHELF_CLEAR, SHELF_EMPTY, SHELF_NAME, SHELF_PASTE, SHELF_UNDO};

/// Where the card starts under the screen's top, its content under the line.
pub(super) const TOP: f32 = 43.0;
/// How high it is with files on the shelf, and with none.
const HIGH: f32 = 172.0;
const LINE_HIGH: f32 = 52.0;
const LINE_WIDE: f32 = 380.0;
/// The slots it shows at least and at most, and the room beside it that
/// decides between.
const FEWEST: usize = 4;
const MOST: usize = 7;
const BESIDE: f32 = 120.0;
const SIDES: f32 = 24.0;
const SCREEN_SIDES: f32 = 40.0;
/// The head row and what stands in it.
const HEAD: f32 = 32.0;
const HEAD_SIDES: f32 = 20.0;
const HEAD_GAP: f32 = 12.0;
const BUTTON_HIGH: f32 = 26.0;
const BUTTON_SIDES: f32 = 10.0;
pub(super) const BUTTON_ROUND: f32 = 6.0;
const SLOTS_TOP: f32 = 36.0;

const TITLE: TextStyle = TextStyle::BarValue;
pub(super) const SAYS: TextStyle = TextStyle::Body;

/// How far down the open card hangs with files on it.
pub(super) const CARD_FOOT: f32 = TOP + HIGH;

/// What just happened, in the place of the shelf's name.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CardNotice {
    pub text: String,
    /// It can be undone.
    pub undo: bool,
}

/// A part of the card that can be pressed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum CardPart {
    Undo,
    Add,
    Paste,
    Clear,
    Slot(usize),
    /// The button that takes a slot's file off the shelf.
    Remove(usize),
}

/// What the card asks of the application. A number is a file's place on the
/// shelf.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CardAct {
    Undo,
    Add,
    Paste,
    Clear,
    Open(usize),
    Remove(usize),
    /// The file is dragged off the shelf.
    Drag(usize),
    Close,
}

#[derive(Debug)]
pub(super) struct Button {
    pub(super) part: CardPart,
    pub(super) label: String,
    pub(super) bounds: LogicalRect,
}

/// The card laid out about the middle of its screen.
#[derive(Debug)]
pub(super) struct ShelfCard {
    pub(super) slots: Vec<Slot>,
    pub(super) says: (String, TextStyle, LogicalRect),
    pub(super) buttons: Vec<Button>,
    size: LogicalSize,
    left: f32,
    pub(super) scroll: f32,
    pub(super) hovered: Option<CardPart>,
    pub(super) pressed: Option<CardPart>,
    /// Where the button went down, until it comes up or a drag begins.
    pub(super) pressed_at: Option<LogicalPoint>,
    /// A drag began since the button went down: its release is no click.
    pub(super) dragged: bool,
    /// Where the keyboard is, once a key was used.
    pub(super) focused: Option<CardPart>,
}

impl ShelfCard {
    /// The card of `slots` and `notice` on a screen `across` wide.
    pub(super) fn new(slots: Vec<ShelfSlot>, notice: Option<&CardNotice>, across: f32, (catalog, measure): (&Catalog, &MeasureContext<'_>)) -> ShelfCard {
        let slots: Vec<Slot> = slots.into_iter().map(|slot| Slot::of(slot, measure)).collect();
        let wide = |text: &str, style| measure.measure_text(text, style).width.ceil();
        let button = |part, key| (part, catalog.text(key).to_owned(), wide(catalog.text(key), SAYS) + 2.0 * BUTTON_SIDES);
        let adds = [button(CardPart::Add, SHELF_ADD), button(CardPart::Paste, SHELF_PASTE)];
        let undo = notice.filter(|notice| notice.undo).map(|_| button(CardPart::Undo, SHELF_UNDO));
        let line = |parts: &[(CardPart, String, f32)]| parts.iter().map(|(.., wide)| wide + HEAD_GAP).sum::<f32>();
        let text = notice.map_or_else(|| catalog.text(if slots.is_empty() { SHELF_EMPTY } else { SHELF_NAME }).to_owned(), |notice| notice.text.clone());
        let style = if notice.is_none() && !slots.is_empty() { TITLE } else { SAYS };
        let says = wide(&text, style);
        let mut card = ShelfCard {
            slots,
            says: (text, style, LogicalRect { left: 0.0, top: 0.0, right: 0.0, bottom: 0.0 }),
            buttons: Vec::new(),
            size: LogicalSize { width: LINE_WIDE, height: LINE_HIGH },
            left: 0.0,
            scroll: 0.0,
            hovered: None,
            pressed: None,
            pressed_at: None,
            dragged: false,
            focused: None,
        };
        let widest = across - SCREEN_SIDES;
        if card.slots.is_empty() {
            let row: Vec<_> = undo.into_iter().chain(adds).collect();
            let length = says + line(&row);
            card.size.width = LINE_WIDE.max(length + 2.0 * HEAD_SIDES).min(widest);
            card.left = (across - card.size.width) / 2.0;
            // The row stands a little over the middle, as the foot is round.
            let at = (across - length) / 2.0;
            card.lay_row((TOP, LINE_HIGH - 6.0), (at, at + says), row, at + says + HEAD_GAP);
            return card;
        }
        let shown = (((across - BESIDE) / PITCH) as usize).min(card.slots.len()).clamp(FEWEST, MOST);
        card.size = LogicalSize { width: (SIDES + shown as f32 * PITCH).min(widest), height: HIGH };
        card.left = (across - card.size.width) / 2.0;
        let (start, end) = (card.left + HEAD_SIDES, card.left + card.size.width - HEAD_SIDES);
        let mut row = adds.to_vec();
        row.push(button(CardPart::Clear, SHELF_CLEAR));
        let undo: Vec<_> = undo.into_iter().collect();
        // Clearing waits for what is said here to go before the two that add
        // lose any room.
        if says + HEAD_GAP + line(&undo) + line(&row) - HEAD_GAP > end - start {
            row.pop();
        }
        let first = end - line(&row) + HEAD_GAP;
        let room = (first - HEAD_GAP - line(&undo)).max(start);
        let foot = (start + says).min(room);
        card.lay_row((TOP, HEAD), (start, foot), undo, foot + HEAD_GAP);
        card.lay_buttons((TOP, HEAD), row, first);
        card
    }

    /// Put what the card says from `start` to `end`, and `buttons` from `at`.
    fn lay_row(&mut self, (top, high): (f32, f32), (start, end): (f32, f32), buttons: Vec<(CardPart, String, f32)>, at: f32) {
        self.says.2 = LogicalRect { left: start, top, right: end, bottom: top + high };
        self.lay_buttons((top, high), buttons, at);
    }

    fn lay_buttons(&mut self, (top, high): (f32, f32), buttons: Vec<(CardPart, String, f32)>, mut at: f32) {
        let top = top + (high - BUTTON_HIGH) / 2.0;
        for (part, label, wide) in buttons {
            self.buttons.push(Button { part, label, bounds: LogicalRect { left: at, top, right: at + wide, bottom: top + BUTTON_HIGH } });
            at += wide + HEAD_GAP;
        }
    }

    /// How wide the notch is with it open, and how far down it hangs.
    pub(super) fn hangs(&self) -> (f32, f32) {
        (self.size.width, TOP + self.size.height)
    }

    /// Keep where the pointer, the keyboard and the run were on `before`.
    pub(super) fn follow(&mut self, before: &ShelfCard) {
        self.scroll = before.scroll.min(self.longest_scroll());
        (self.hovered, self.focused) = (None, before.focused.and_then(|part| self.nearest(part)));
        self.dragged = before.dragged;
    }

    /// `part`, or what stands in its place once it is gone.
    fn nearest(&self, part: CardPart) -> Option<CardPart> {
        let last = self.slots.len().checked_sub(1);
        match part {
            CardPart::Slot(index) | CardPart::Remove(index) => Some(last.map_or(CardPart::Add, |last| CardPart::Slot(index.min(last)))),
            part => self.buttons.iter().any(|button| button.part == part).then_some(part).or(Some(CardPart::Add)),
        }
    }

    pub(super) fn head_parts(&self) -> impl DoubleEndedIterator<Item = CardPart> + '_ {
        self.buttons.iter().map(|button| button.part)
    }

    /// Where the run of slots shows.
    pub(super) fn run(&self) -> LogicalRect {
        let top = TOP + SLOTS_TOP;
        LogicalRect { left: self.left, top, right: self.left + self.size.width, bottom: top + SLOT.1 }
    }

    pub(super) fn longest_scroll(&self) -> f32 {
        (self.slots.len() as f32 * PITCH - (PITCH - SLOT.0) + 2.0 * RUN_INSET - self.size.width).max(0.0)
    }

    /// Where the slot at `index` stands.
    pub(super) fn slot_bounds(&self, index: usize) -> LogicalRect {
        let left = self.left + RUN_INSET - self.scroll + index as f32 * PITCH;
        let top = TOP + SLOTS_TOP;
        LogicalRect { left, top, right: left + SLOT.0, bottom: top + SLOT.1 }
    }

    /// The slots any part of which shows.
    pub(super) fn in_sight(&self) -> Range<usize> {
        let first = ((self.scroll - RUN_INSET) / PITCH).max(0.0) as usize;
        let last = ((self.scroll + self.size.width - RUN_INSET) / PITCH).ceil().max(0.0) as usize;
        first.min(self.slots.len())..last.min(self.slots.len())
    }

    /// Move the run by `by`. Returns whether it moved.
    pub(super) fn scroll_by(&mut self, by: f32) -> bool {
        let before = std::mem::replace(&mut self.scroll, 0.0);
        self.scroll = (before + by).clamp(0.0, self.longest_scroll());
        self.scroll != before
    }

    /// Bring the slot at `index` whole into sight, clear of the fades.
    pub(super) fn show_slot(&mut self, index: usize) {
        let bounds = self.slot_bounds(index);
        let clear = PITCH / 2.0;
        let (start, end) = (self.left + clear, self.left + self.size.width - clear);
        if bounds.left < start {
            self.scroll_by(bounds.left - start);
        } else if bounds.right > end {
            self.scroll_by(bounds.right - end);
        }
    }

    /// What stands at `point`.
    pub(super) fn part_at(&self, point: LogicalPoint) -> Option<CardPart> {
        if let Some(button) = self.buttons.iter().find(|button| button.bounds.contains(point)) {
            return Some(button.part);
        }
        let index = self.in_sight().find(|index| self.run().contains(point) && self.slot_bounds(*index).contains(point))?;
        Some(if remove_button(self.slot_bounds(index)).contains(point) { CardPart::Remove(index) } else { CardPart::Slot(index) })
    }

    /// The file a move of the pointer to `point` begins to drag: its slot was
    /// pressed, and the pointer went farther than `distance` across or down. A
    /// file that is gone is not dragged.
    pub(super) fn drag_to(&mut self, point: LogicalPoint, distance: (f32, f32)) -> Option<usize> {
        let (Some(CardPart::Slot(index)), Some(from)) = (self.pressed, self.pressed_at) else {
            return None;
        };
        let went = (point.x - from.x).abs() > distance.0 || (point.y - from.y).abs() > distance.1;
        if !went || self.slots.get(index).is_none_or(|slot| slot.shown.gone) {
            return None;
        }
        (self.hovered, self.pressed, self.pressed_at, self.dragged) = (None, None, None, true);
        Some(index)
    }

    pub(super) fn act_of(&self, part: CardPart) -> Option<CardAct> {
        Some(match part {
            CardPart::Undo => CardAct::Undo,
            CardPart::Add => CardAct::Add,
            CardPart::Paste => CardAct::Paste,
            CardPart::Clear => CardAct::Clear,
            CardPart::Remove(index) => CardAct::Remove(index),
            CardPart::Slot(index) => return self.slots.get(index).is_some_and(|slot| !slot.shown.gone).then_some(CardAct::Open(index)),
        })
    }

    pub(super) fn icon_requests(&self, scale: DpiScale) -> Vec<IconRequest> {
        self.slots.iter().flat_map(|slot| [slot.icon_request(scale), slot.thumbnail_request(scale)]).flatten().collect()
    }
}
