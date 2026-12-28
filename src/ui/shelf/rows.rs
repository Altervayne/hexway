//! How the files stand on the open card: side by side in rows, as many to a
//! row as the screen is wide for, and as many rows as it is high for. With
//! more, part of the next row shows under the last and the rows scroll.

// -- Std Imports --
use std::ops::Range;

// -- Crate Imports --
use super::card::{CardPart, ShelfCard, TOP};
use super::slots::{SLOT, SLOT_BYTES, remove_button};
use crate::render::{DpiScale, LogicalPoint, LogicalRect, LogicalSize};

/// Between two slots, across and down, and so from one to the next.
const GAP: f32 = 4.0;
pub(super) const PITCH: f32 = SLOT.0 + GAP;
pub(super) const ROW: f32 = SLOT.1 + GAP;
/// What a row keeps free at each end, and where the first one starts.
const INSET: f32 = 14.0;
const SIDES: f32 = 2.0 * INSET - GAP;
const SLOTS_TOP: f32 = 36.0;
/// What stays free under the last row.
const FOOT: f32 = 6.0;
/// The files in a row at least and at most, the share of the screen's width
/// that decides between, and how much of it always stays free.
const FEWEST: usize = 3;
const MOST: usize = 6;
const SHARE_ACROSS: f32 = 2.0 / 3.0;
pub(super) const SCREEN_SIDES: f32 = 40.0;
/// The whole rows it shows at most, and how far down the screen it may hang.
const MOST_ROWS: usize = 3;
const SHARE_DOWN: f32 = 0.7;
/// How much of the next row shows when there is one more, at least and at
/// most: the head of its pictures.
const PEEK: (f32, f32) = (40.0, 96.0);
/// How much of the row before shows over the first whole one, for the fade at
/// the head to lie on.
pub(super) const LEAD: f32 = 16.0;
/// The most the images of the files at hand hold on the device.
const MOST_BYTES: f32 = 20.0 * 1024.0 * 1024.0;

/// What of the rows a card shows.
#[derive(Clone, Copy, Debug)]
pub(super) struct Rows {
    /// How many files a full row has.
    pub(super) columns: usize,
    /// The rows that show whole, and how much shows of the one under them.
    whole: usize,
    peek: f32,
    width: f32,
}

impl Rows {
    /// The rows of `files` on `screen`.
    pub(super) fn new(files: usize, screen: LogicalSize) -> Rows {
        let widest = screen.width - SCREEN_SIDES;
        let across = |room: f32| ((room - SIDES) / PITCH) as usize;
        let columns = across(screen.width * SHARE_ACROSS).clamp(FEWEST, MOST).min(across(widest)).max(1);
        let wide = |columns: usize| SIDES + columns as f32 * PITCH;
        let width = wide(columns.min(files)).max(wide(FEWEST).min(widest));
        let all = files.div_ceil(columns);
        let room = screen.height * SHARE_DOWN - TOP - SLOTS_TOP;
        if all <= MOST_ROWS && all as f32 * ROW - GAP + FOOT <= room {
            return Rows { columns, whole: all, peek: 0.0, width };
        }
        let whole = (((room - PEEK.0) / ROW) as usize).clamp(1, MOST_ROWS).min(all);
        let peek = if whole < all { (room - whole as f32 * ROW).clamp(PEEK.0, PEEK.1) } else { 0.0 };
        Rows { columns, whole, peek, width }
    }

    /// How large the card is with them.
    pub(super) fn card_size(&self) -> LogicalSize {
        LogicalSize { width: self.width, height: SLOTS_TOP + self.high() }
    }

    fn high(&self) -> f32 {
        self.whole as f32 * ROW + if self.peek > 0.0 { self.peek } else { FOOT - GAP }
    }
}

impl ShelfCard {
    /// Where the rows show.
    pub(super) fn run(&self) -> LogicalRect {
        let (width, foot) = self.hangs();
        LogicalRect { left: self.left, top: TOP + SLOTS_TOP, right: self.left + width, bottom: foot }
    }

    fn row_count(&self) -> usize {
        self.slots.len().div_ceil(self.rows.columns)
    }

    pub(super) fn longest_scroll(&self) -> f32 {
        (self.row_count() as f32 * ROW - GAP + FOOT - self.rows.high()).max(0.0)
    }

    /// Where the slot at `index` stands.
    pub(super) fn slot_bounds(&self, index: usize) -> LogicalRect {
        let left = self.left + INSET + (index % self.rows.columns) as f32 * PITCH;
        let top = TOP + SLOTS_TOP - self.scroll + (index / self.rows.columns) as f32 * ROW;
        LogicalRect { left, top, right: left + SLOT.0, bottom: top + SLOT.1 }
    }

    /// The rows any part of which shows.
    fn rows_in_sight(&self) -> Range<usize> {
        let last = ((self.scroll + self.rows.high()) / ROW).ceil() as usize;
        (self.scroll / ROW) as usize..last.min(self.row_count())
    }

    fn files_of(&self, rows: Range<usize>) -> Range<usize> {
        rows.start * self.rows.columns..(rows.end * self.rows.columns).min(self.slots.len())
    }

    /// The slots any part of which shows.
    pub(super) fn in_sight(&self) -> Range<usize> {
        self.files_of(self.rows_in_sight())
    }

    /// The slots whose images are kept at hand at `scale`: those in sight, and
    /// a row before and after them where the device has room for as much.
    pub(super) fn near(&self, scale: DpiScale) -> Range<usize> {
        let sight = self.rows_in_sight();
        let files = (sight.len() + 2) * self.rows.columns;
        let pixel = scale.device_pixel();
        let beside = usize::from(files as f32 * SLOT_BYTES / (pixel * pixel) <= MOST_BYTES);
        self.files_of(sight.start.saturating_sub(beside)..(sight.end + beside).min(self.row_count()))
    }

    /// Move the rows by `notches` of the wheel, a row each, down for a
    /// positive count: whole ones end with a whole row at the head. Returns whether
    /// they moved.
    pub(super) fn turn(&mut self, notches: f32) -> bool {
        let at = (self.scroll + LEAD) / ROW;
        let from = match notches {
            part if part.fract() != 0.0 => at,
            down if down > 0.0 => at.floor(),
            _ => at.ceil(),
        };
        self.scroll_to((from + notches) * ROW - LEAD)
    }

    /// Scroll to `scroll`, or as far as the rows go. Returns whether they
    /// moved.
    pub(super) fn scroll_to(&mut self, scroll: f32) -> bool {
        let to = scroll.clamp(0.0, self.longest_scroll());
        let before = std::mem::replace(&mut self.scroll, to);
        self.scroll != before
    }

    /// Bring the slot at `index` whole into sight, clear of the fades.
    pub(super) fn show_slot(&mut self, index: usize) {
        let row = index / self.rows.columns;
        let first_at = |row: usize| row as f32 * ROW - LEAD;
        self.scroll_to(self.scroll.clamp(first_at((row + 1).saturating_sub(self.rows.whole)), first_at(row)));
    }

    /// The file a row over the one at `index`, or under it `below`: the last
    /// one where the next row has none there.
    pub(super) fn across_rows(&self, index: usize, below: bool) -> Option<usize> {
        let columns = self.rows.columns;
        if !below {
            return index.checked_sub(columns);
        }
        (index / columns + 1 < self.row_count()).then(|| (index + columns).min(self.slots.len() - 1))
    }

    /// What stands at `point`.
    pub(super) fn part_at(&self, point: LogicalPoint) -> Option<CardPart> {
        if let Some(button) = self.buttons.iter().find(|button| button.bounds.contains(point)) {
            return Some(button.part);
        }
        let index = self.in_sight().find(|index| self.run().contains(point) && self.slot_bounds(*index).contains(point))?;
        if !remove_button(self.slot_bounds(index)).contains(point) {
            return Some(CardPart::Slot(index));
        }
        self.came_under.is_none().then_some(CardPart::Remove(index))
    }

    /// The pointer is at `point`.
    pub(super) fn point_at(&mut self, point: LogicalPoint) {
        self.pointer = Some(point);
        self.came_under.take_if(|button| !button.contains(point));
    }

    /// The remove button that lies under the pointer now and was no button of
    /// its file on `before`.
    pub(super) fn button_come_under(&self, before: &ShelfCard) -> Option<LogicalRect> {
        let point = self.pointer?;
        let under = |card: &ShelfCard| card.in_sight().find(|index| card.run().contains(point) && remove_button(card.slot_bounds(*index)).contains(point));
        let index = under(self)?;
        let same = before.came_under.is_none()
            && before.slots.len() == self.slots.len()
            && under(before).is_some_and(|was| before.slots[was].shown.name == self.slots[index].shown.name);
        (!same).then(|| remove_button(self.slot_bounds(index)))
    }
}
