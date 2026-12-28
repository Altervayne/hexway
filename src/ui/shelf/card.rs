//! The card the notch opens into: a head row with the shelf's name or what
//! just happened, and what can be done; under it a slot per file (`rows`). With
//! nothing on the shelf it is one line. Pure of the application: it says what
//! was pressed (`CardAct`) and draws what it is given.

// -- Crate Imports --
use super::rows::{Rows, SCREEN_SIDES};
use super::slots::{ShelfSlot, Slot};
use crate::locale::Catalog;
use crate::render::{DpiScale, LogicalPoint, LogicalRect, LogicalSize, MeasureContext, TextStyle};
use crate::ui::IconRequest;
use crate::ui::copy::{SHELF_ADD, SHELF_CLEAR, SHELF_EMPTY, SHELF_NAME, SHELF_PASTE, SHELF_UNDO};

/// Where the card starts under the screen's top, its content under the line.
pub(super) const TOP: f32 = 43.0;
/// How high and wide it is with no files.
const LINE_HIGH: f32 = 52.0;
const LINE_WIDE: f32 = 380.0;
/// The head row and what stands in it.
const HEAD: f32 = 32.0;
const HEAD_SIDES: f32 = 20.0;
const HEAD_GAP: f32 = 12.0;
const BUTTON_HIGH: f32 = 26.0;
const BUTTON_SIDES: f32 = 10.0;
pub(super) const BUTTON_ROUND: f32 = 6.0;

const TITLE: TextStyle = TextStyle::BarValue;
pub(super) const SAYS: TextStyle = TextStyle::Body;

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
    pub(super) left: f32,
    pub(super) rows: Rows,
    /// How far the rows went up.
    pub(super) scroll: f32,
    pub(super) hovered: Option<CardPart>,
    pub(super) pressed: Option<CardPart>,
    /// Where the pointer is, while it is on the card.
    pub(super) pointer: Option<LogicalPoint>,
    /// A remove button that came under the pointer as the files moved up: it
    /// does nothing until the pointer has left it.
    pub(super) came_under: Option<LogicalRect>,
    /// Where the button went down, until it comes up or a drag begins.
    pub(super) pressed_at: Option<LogicalPoint>,
    /// A drag began since the button went down: its release is no click.
    pub(super) dragged: bool,
    /// Where the keyboard is, once a key was used.
    pub(super) focused: Option<CardPart>,
}

impl ShelfCard {
    /// The card of `slots` and `notice` on `screen`.
    pub(super) fn new(slots: Vec<ShelfSlot>, notice: Option<&CardNotice>, screen: LogicalSize, (catalog, measure): (&Catalog, &MeasureContext<'_>)) -> ShelfCard {
        let slots: Vec<Slot> = slots.into_iter().map(|slot| Slot::of(slot, measure)).collect();
        let wide = |text: &str, style| measure.measure_text(text, style).width.ceil();
        let button = |part, key| (part, catalog.text(key).to_owned(), wide(catalog.text(key), SAYS) + 2.0 * BUTTON_SIDES);
        let adds = [button(CardPart::Add, SHELF_ADD), button(CardPart::Paste, SHELF_PASTE)];
        let undo = notice.filter(|notice| notice.undo).map(|_| button(CardPart::Undo, SHELF_UNDO));
        let line = |parts: &[(CardPart, String, f32)]| parts.iter().map(|(.., wide)| wide + HEAD_GAP).sum::<f32>();
        let text = notice.map_or_else(|| catalog.text(if slots.is_empty() { SHELF_EMPTY } else { SHELF_NAME }).to_owned(), |notice| notice.text.clone());
        let style = if notice.is_none() && !slots.is_empty() { TITLE } else { SAYS };
        let says = wide(&text, style);
        let across = screen.width;
        let mut card = ShelfCard {
            rows: Rows::new(slots.len(), screen),
            slots,
            says: (text, style, LogicalRect { left: 0.0, top: 0.0, right: 0.0, bottom: 0.0 }),
            buttons: Vec::new(),
            size: LogicalSize { width: LINE_WIDE, height: LINE_HIGH },
            left: 0.0,
            scroll: 0.0,
            hovered: None,
            pressed: None,
            pointer: None,
            came_under: None,
            pressed_at: None,
            dragged: false,
            focused: None,
        };
        if card.slots.is_empty() {
            let row: Vec<_> = undo.into_iter().chain(adds).collect();
            let length = says + line(&row);
            card.size.width = LINE_WIDE.max(length + 2.0 * HEAD_SIDES).min(across - SCREEN_SIDES);
            card.left = (across - card.size.width) / 2.0;
            // The row stands a little over the middle, as the foot is round.
            let at = (across - length) / 2.0;
            card.lay_row((TOP, LINE_HIGH - 6.0), (at, at + says), row, at + says + HEAD_GAP);
            return card;
        }
        card.size = card.rows.card_size();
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

    /// Keep where the pointer, the keyboard and the rows were on `before`.
    pub(super) fn follow(&mut self, before: &ShelfCard) {
        self.scroll_to(before.scroll);
        self.focused = before.focused.and_then(|part| self.nearest(part));
        // Only files that moved bring the keyboard's into sight: the wheel may
        // have left it.
        if let Some(CardPart::Slot(index)) = self.focused.filter(|_| self.slots.len() != before.slots.len()) {
            self.show_slot(index);
        }
        (self.dragged, self.pointer) = (before.dragged, before.pointer);
        self.came_under = self.button_come_under(before);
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
        self.slots[self.near(scale)].iter().flat_map(|slot| [slot.icon_request(scale), slot.thumbnail_request(scale)]).flatten().collect()
    }
}
