//! The numbers of each account layout that sits in the side panel's head,
//! from the panel's left edge: the plate, the avatar's side and corner, the
//! name's room and look, the rename field, the menu's top and the items'
//! top. The notch's picture comes in three sizes; the head under it moves
//! down or up by half the difference from the medium one.

// -- Crate Imports --
use super::NameFace;
use crate::config::{AccountLayout, NotchSize};
use crate::ui::start::geometry::SIDE_WIDTH;
use crate::ui::start::side_panel::{AXIS, HEAD_BOTTOM, HEAD_TOP, INNER_LEFT, INNER_RIGHT, NAME_LEFT, NAME_RIGHT};
use crate::ui::widgets::AVATAR_SIDE;

/// The avatar's side where the panel gives it room.
const ROW_AVATAR: f32 = 40.0;
const STACKED_AVATAR: f32 = 56.0;
/// The notch's avatar side for each size; the medium one is the stacked
/// layout's.
const NOTCH_SMALL: f32 = 44.0;
const NOTCH_LARGE: f32 = 72.0;
/// The gap between the plate and the menu under it.
const MENU_GAP: f32 = 4.0;

/// One panel layout's numbers; each rect is `[left, top, right, bottom]`.
pub(super) struct Seat {
    pub(super) plate: [f32; 4],
    /// The avatar's side, left and top.
    pub(super) avatar: (f32, f32, f32),
    pub(super) name: [f32; 4],
    pub(super) face: NameFace,
    pub(super) lines: u8,
    pub(super) centred: bool,
    pub(super) sub_line: bool,
    pub(super) field: [f32; 4],
    pub(super) menu_top: f32,
    pub(super) items_top: f32,
    pub(super) overhang: f32,
}

impl Seat {
    /// The numbers of a layout that sits in the side panel's head, the notch's
    /// picture `notch_size`; none for the layouts that leave it empty.
    pub(super) fn of(layout: AccountLayout, notch_size: NotchSize) -> Option<Seat> {
        let compact_top = (HEAD_TOP + HEAD_BOTTOM) / 2.0 - AVATAR_SIDE / 2.0;
        Some(match layout {
            AccountLayout::Compact => Seat {
                plate: [INNER_LEFT, HEAD_TOP, INNER_RIGHT, HEAD_BOTTOM],
                avatar: (AVATAR_SIDE, AXIS - AVATAR_SIDE / 2.0, compact_top),
                name: [NAME_LEFT, HEAD_TOP, NAME_RIGHT, HEAD_BOTTOM],
                face: NameFace::Compact,
                lines: 1,
                centred: false,
                sub_line: false,
                field: [52.0, 14.0, 236.0, 42.0],
                menu_top: HEAD_BOTTOM + MENU_GAP,
                items_top: 64.0,
                overhang: 0.0,
            },
            AccountLayout::Row => Seat {
                plate: [4.0, 8.0, 244.0, 64.0],
                avatar: (ROW_AVATAR, AXIS - ROW_AVATAR / 2.0, 16.0),
                name: [64.0, 8.0, 236.0, 64.0],
                face: NameFace::Row,
                lines: 2,
                centred: false,
                sub_line: false,
                field: [64.0, 20.0, 236.0, 52.0],
                menu_top: 68.0,
                items_top: 80.0,
                overhang: 0.0,
            },
            AccountLayout::TwoLines => Seat {
                plate: [4.0, 8.0, 244.0, 60.0],
                avatar: (ROW_AVATAR, AXIS - ROW_AVATAR / 2.0, 14.0),
                name: [64.0, 8.0, 236.0, 60.0],
                face: NameFace::TwoLines,
                lines: 1,
                centred: false,
                sub_line: true,
                field: [64.0, 18.0, 236.0, 50.0],
                menu_top: 64.0,
                items_top: 76.0,
                overhang: 0.0,
            },
            AccountLayout::Stacked => Seat {
                plate: [INNER_LEFT, 8.0, INNER_RIGHT, 116.0],
                avatar: (STACKED_AVATAR, (SIDE_WIDTH - STACKED_AVATAR) / 2.0, 16.0),
                name: [20.0, 80.0, 236.0, 104.0],
                face: NameFace::Stacked,
                lines: 1,
                centred: true,
                sub_line: false,
                field: [16.0, 76.0, 240.0, 108.0],
                menu_top: 120.0,
                items_top: 132.0,
                overhang: 0.0,
            },
            AccountLayout::Notch => Self::notch(notch_side(notch_size)),
            AccountLayout::InSearch | AccountLayout::Footer => return None,
        })
    }

    /// The notch's numbers for an avatar `side` wide: half of it above the
    /// frame, and the plate, the name, the field, the menu and the items
    /// moved by how much more than the medium avatar hangs below the edge.
    fn notch(side: f32) -> Seat {
        let shift = side / 2.0 - STACKED_AVATAR / 2.0;
        Seat {
            plate: [INNER_LEFT, 34.0 + shift, INNER_RIGHT, 64.0 + shift],
            avatar: (side, (SIDE_WIDTH - side) / 2.0, -side / 2.0),
            name: [20.0, 36.0 + shift, 236.0, 60.0 + shift],
            face: NameFace::Stacked,
            lines: 1,
            centred: true,
            sub_line: false,
            field: [16.0, 32.0 + shift, 240.0, 64.0 + shift],
            menu_top: 68.0 + shift,
            items_top: 76.0 + shift,
            overhang: side / 2.0,
        }
    }
}

/// The notch's avatar side at `size`.
pub(super) fn notch_side(size: NotchSize) -> f32 {
    match size {
        NotchSize::Small => NOTCH_SMALL,
        NotchSize::Medium => STACKED_AVATAR,
        NotchSize::Large => NOTCH_LARGE,
    }
}
