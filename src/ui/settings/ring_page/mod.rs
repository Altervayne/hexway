//! The Quick ring page: the ring as it opens with a line per slot under it,
//! the shortcut that opens it, its shape and its size. An item is added from a sheet
//! over the window, moves with Up and Down and leaves with its cross; a
//! second ring is filled on the same card. Every change applies at once.

// Submodules.
mod card_draw;
mod card_plan;
mod follow;
#[cfg(test)]
mod follow_tests;
#[cfg(test)]
mod kept_view_tests;
mod input;
mod model;
#[cfg(test)]
mod picture_tests;
#[cfg(test)]
mod ring_page_tests;
#[cfg(test)]
pub(in crate::ui) mod sample_tests;
#[cfg(test)]
mod sheet_tests;
mod sheet_draw;
mod sheet_input;

// -- Crate Imports --
use super::copy;
use super::model::SettingsModel;
use super::other_rows::RESET;
use super::pages::Page;
use super::rows::{Control, RowId, RowSpec, row};
use super::target::Target;
use crate::config::{Edit, RingEdit, RingSize, SettingKey};
use crate::ring::Shape;
use crate::ui::copy::Phrase;
use crate::ui::start::PathKind;

pub(in crate::ui) use card_plan::lay_out_card;
pub(in crate::ui) use follow::RingInput;
pub use model::{RingKind, RingLine, RingOffer, RingPageModel};

pub(super) const QUICK_RING: &[RowSpec] = &[
    row(RowId::RingItems, copy::RING_ITEMS, None, Control::Ring),
    row(RowId::RingHotkey, copy::RING_PAGE_HOTKEY, Some(SettingKey::RingHotkey), Control::Hotkey),
    row(RowId::RingShape, copy::RING_SHAPE, Some(SettingKey::RingShape), Control::Segmented(copy::RING_SHAPE_CHOICES)),
    row(RowId::RingSize, copy::RING_SIZE, Some(SettingKey::RingSize), Control::Segmented(copy::RING_SIZE_CHOICES)),
    row(RowId::ResetPage(Page::QuickRing), copy::RESET_QUICK_RING, None, RESET),
];

/// The keys resetting the page takes out with the size: the ring's key that no
/// row shows.
pub(super) const RESET_KEYS: [SettingKey; 2] = [SettingKey::RingSize, SettingKey::RingSideButton];

/// The shapes and the sizes, in their rows' order.
const SHAPES: [Shape; 2] = [Shape::Comb, Shape::Signposts];
const SIZES: [RingSize; 3] = [RingSize::Small, RingSize::Medium, RingSize::Large];

/// What the page asks of the application.
#[derive(Clone, Debug, PartialEq)]
pub enum RingAction {
    /// Make a change to the first ring, or to the second ring `parent`
    /// opens, as one step; `said` goes on the status line with Undo.
    Edit { parent: Option<String>, edit: RingEdit, said: Option<Phrase> },
    /// Write the suggested set into an empty ring, as one step.
    Suggest,
    /// The sheet opened: hand it what an item can be made of.
    Offer,
    /// Pick an app, file or folder and add it to the first ring, or to the
    /// second ring `parent` opens.
    PickPath { parent: Option<String>, kind: PathKind },
}

/// A part of the items' card, by the line it is on, or of the sheet.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::ui) enum RingPart {
    /// Show the second ring the line's item opens; the first ring again.
    Edit(usize),
    Back,
    Up(usize),
    Down(usize),
    Remove(usize),
    /// Open the sheet.
    Add,
    Suggest,
    Close,
    /// Something to add, by its place in the offers.
    Offer(usize),
    /// Name a second ring; add it under the name typed.
    Second,
    AddSecond,
    Browse(PathKind),
    /// The sheet itself, which keeps a press from what is under it.
    Sheet,
}

/// Whether `target` is a part of the sheet, which answers over the whole
/// window.
pub(in crate::ui) fn in_sheet(target: Target) -> bool {
    match target {
        Target::Ring(part) => matches!(
            part,
            RingPart::Close | RingPart::Offer(_) | RingPart::Second | RingPart::AddSecond | RingPart::Browse(_) | RingPart::Sheet
        ),
        Target::Segment(row, _) => row == RowId::RingFilter,
        Target::Field(row) => row == RowId::RingName,
        _ => false,
    }
}

/// The option chosen in `id`'s segmented control.
pub(super) fn chosen(model: &SettingsModel, id: RowId) -> Option<usize> {
    match id {
        RowId::RingShape => SHAPES.iter().position(|shape| *shape == model.settings.ring.shape),
        RowId::RingSize => SIZES.iter().position(|size| *size == model.settings.ring.size),
        RowId::RingFilter => model.ring.view.sheet.as_ref().map(|sheet| sheet.filter),
        _ => None,
    }
}

/// The edit choosing option `index` of `id` makes.
pub(super) fn look_edit(id: RowId, index: usize) -> Option<Edit> {
    match id {
        RowId::RingShape => SHAPES.get(index).map(|shape| Edit::RingShape(*shape)),
        RowId::RingSize => SIZES.get(index).map(|size| Edit::RingSize(*size)),
        _ => None,
    }
}
