//! A group tile's one layout rule, for any footprint from 1 x 1 to 12 x 8:
//! a header (the name, and from four cells wide by two high its count) when
//! there is room, then a mosaic of its tiles' icons, "+N" in the last slot
//! when they outnumber the slots. It gives today's look at 2 x 2, 4 x 2 and
//! 4 x 4. Offsets are from the tile's top-left, in DIPs.

// -- Crate Imports --
use super::flow::{CELL, PITCH};

/// One icon slot.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct GroupSlot {
    pub(super) x: f32,
    pub(super) y: f32,
    pub(super) side: f32,
}

/// The name's box, and whether it is the larger header style or the small
/// centred caption of a two-wide group.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct GroupName {
    pub(super) x: f32,
    pub(super) y: f32,
    pub(super) width: f32,
    pub(super) height: f32,
    pub(super) header: bool,
}

/// The shape a footprint takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum GroupShape {
    /// 1 x 1: four small icons, no name.
    Mini,
    /// One row, two or three wide: icons only.
    Row,
    /// One row, four wide or more: the name, then icons to its right.
    Shelf,
    /// One wide, two high or more: icons only, down.
    Column,
    /// Two wide: today's medium look, grown down.
    Medium,
    /// Three wide or more, under four by four: the header, small icons.
    Fine,
    /// Four by four or more: the header, larger icons.
    Coarse,
}

/// Where a group's parts go.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct GroupLayout {
    pub(super) width: f32,
    pub(super) height: f32,
    pub(super) shape: GroupShape,
    /// The icon slots; a shelf's come from `shelf_slots` once its name is
    /// measured.
    pub(super) slots: Vec<GroupSlot>,
    pub(super) name: Option<GroupName>,
    /// Whether the count shows on the header line, its right edge 16 in.
    pub(super) count: bool,
}

/// The count's line: its top and height, and its right inset.
pub(super) const COUNT_TOP: f32 = 14.0;
pub(super) const COUNT_HEIGHT: f32 = 16.0;
pub(super) const COUNT_INSET: f32 = 16.0;

fn side(cells: u32) -> f32 {
    cells as f32 * PITCH - (PITCH - CELL)
}

/// Slots in `columns` by `rows`, each `side` across, `gap` apart, from the
/// origin `(x, y)`.
fn grid(columns: u32, rows: u32, side: f32, gap: f32, x: f32, y: f32) -> Vec<GroupSlot> {
    (0..rows)
        .flat_map(|row| {
            (0..columns).map(move |column| GroupSlot {
                x: x + column as f32 * (side + gap),
                y: y + row as f32 * (side + gap),
                side,
            })
        })
        .collect()
}

/// How many of `pitch` fit `room`, never fewer than none.
fn fitting(room: f32, pitch: f32) -> u32 {
    (room / pitch).floor().max(0.0) as u32
}

/// The layout of a group `columns` by `rows` cells.
pub(super) fn group_layout(columns: u32, rows: u32) -> GroupLayout {
    let (width, height) = (side(columns), side(rows));
    let header = GroupName {
        x: 16.0,
        y: 12.0,
        width: width - 32.0,
        height: 20.0,
        header: true,
    };
    let (shape, slots, name) = match (columns, rows) {
        (1, 1) => (GroupShape::Mini, grid(2, 2, 14.0, 4.0, 4.0, 4.0), None),
        (columns, 1) if columns <= 3 => {
            let slots = grid(fitting(width - 8.0, 32.0), 1, 24.0, 8.0, 8.0, 8.0);
            (GroupShape::Row, slots, None)
        }
        (_, 1) => {
            let name = GroupName {
                x: 12.0,
                y: 10.0,
                width: (width / 2.0).floor(),
                height: 20.0,
                header: true,
            };
            (GroupShape::Shelf, Vec::new(), Some(name))
        }
        (1, _) => {
            let slots = grid(1, fitting(height - 8.0, 32.0), 24.0, 8.0, 8.0, 8.0);
            (GroupShape::Column, slots, None)
        }
        (2, _) => {
            let slots = grid(2, fitting(height - 32.0, 24.0), 20.0, 4.0, 22.0, 12.0);
            let name = GroupName {
                x: 6.0,
                y: height - 24.0,
                width: width - 12.0,
                height: 16.0,
                header: false,
            };
            (GroupShape::Medium, slots, Some(name))
        }
        (columns, rows) if columns >= 4 && rows >= 4 => {
            let slots = grid(fitting(width - 20.0, 44.0), fitting(height - 48.0, 44.0), 32.0, 12.0, 16.0, 44.0);
            (GroupShape::Coarse, slots, Some(header))
        }
        _ => {
            let slots = grid(fitting(width - 24.0, 32.0), fitting(height - 52.0, 32.0), 24.0, 8.0, 16.0, 44.0);
            (GroupShape::Fine, slots, Some(header))
        }
    };
    GroupLayout {
        width,
        height,
        shape,
        slots,
        name,
        count: columns >= 4 && rows >= 2,
    }
}

/// A shelf's slots once its name is `name_width` wide: icons of 24 to the
/// right, 8 in from the end on a 32 pitch, clear of the name by 8.
pub(super) fn shelf_slots(layout: &GroupLayout, name_width: f32) -> Vec<GroupSlot> {
    let Some(name) = layout.name else {
        return Vec::new();
    };
    let start = name.x + name_width.min(name.width) + 8.0;
    let count = fitting(layout.width - start, 32.0);
    (0..count)
        .map(|index| GroupSlot {
            x: layout.width - 8.0 - 24.0 - (count - 1 - index) as f32 * 32.0,
            y: 8.0,
            side: 24.0,
        })
        .collect()
}

/// What each slot holds for `tiles` tiles: the tile's index, or the "+N"
/// count in the last slot when they outnumber the slots.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum SlotHolds {
    Tile(usize),
    More(usize),
    Empty,
}

pub(super) fn slot_holds(slots: usize, tiles: usize, slot: usize) -> SlotHolds {
    if slot >= tiles {
        return SlotHolds::Empty;
    }
    if tiles > slots && slot + 1 == slots {
        return SlotHolds::More(tiles - (slots - 1));
    }
    SlotHolds::Tile(slot)
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{GroupShape, GroupSlot, SlotHolds, group_layout, shelf_slots, slot_holds};

    fn origin(slot: &GroupSlot) -> (f32, f32, f32) {
        (slot.x, slot.y, slot.side)
    }

    #[test]
    fn the_three_old_sizes_keep_their_looks() {
        let medium = group_layout(2, 2);
        let slots: Vec<_> = medium.slots.iter().map(origin).collect();
        assert_eq!(slots, [(22.0, 12.0, 20.0), (46.0, 12.0, 20.0), (22.0, 36.0, 20.0), (46.0, 36.0, 20.0)]);
        assert_eq!(medium.name.map(|name| (name.y, name.header)), Some((64.0, false)));
        assert!(!medium.count);
        let wide = group_layout(4, 2);
        assert_eq!(wide.slots.len(), 5);
        assert_eq!(origin(&wide.slots[0]), (16.0, 44.0, 24.0));
        assert!(wide.count);
        let large = group_layout(4, 4);
        assert_eq!(large.shape, GroupShape::Coarse);
        assert_eq!(large.slots.len(), 9);
        assert_eq!(origin(&large.slots[4]), (60.0, 88.0, 32.0));
    }

    #[test]
    fn every_footprint_takes_its_shape() {
        assert_eq!(group_layout(1, 1).shape, GroupShape::Mini);
        assert_eq!(group_layout(1, 1).slots.len(), 4);
        assert_eq!(group_layout(2, 1).shape, GroupShape::Row);
        assert_eq!(group_layout(2, 1).slots.len(), 2);
        assert_eq!(group_layout(3, 1).slots.len(), 4);
        assert_eq!(group_layout(4, 1).shape, GroupShape::Shelf);
        assert_eq!(group_layout(1, 3).shape, GroupShape::Column);
        assert_eq!(group_layout(1, 3).slots.len(), 4);
        assert_eq!(group_layout(3, 3).shape, GroupShape::Fine);
        assert_eq!(group_layout(3, 3).slots.len(), 6);
        assert_eq!(group_layout(12, 8).slots.len(), 12 * 7);
    }

    #[test]
    fn full_width_two_high_holds_seventeen_icons_and_its_count() {
        let work = group_layout(12, 2);
        assert_eq!((work.width, work.height), (568.0, 88.0));
        assert_eq!(work.slots.len(), 17);
        assert!(work.count);
        assert_eq!(slot_holds(17, 21, 16), SlotHolds::More(5));
        assert_eq!(slot_holds(17, 21, 15), SlotHolds::Tile(15));
        assert_eq!(slot_holds(17, 3, 5), SlotHolds::Empty);
    }

    #[test]
    fn a_shelf_puts_its_icons_after_its_name_against_the_end() {
        let shelf = group_layout(6, 1);
        let slots = shelf_slots(&shelf, 60.0);
        let last = slots.last().expect("room for icons");
        assert_eq!(last.x + last.side, shelf.width - 8.0);
        assert!(slots[0].x >= 12.0 + 60.0 + 8.0);
        let crowded = shelf_slots(&shelf, 500.0);
        assert!(crowded[0].x >= 12.0 + shelf.name.expect("named").width + 8.0);
    }
}
