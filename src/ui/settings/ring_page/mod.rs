//! The Quick ring page: the card of the ring's items, the shortcut, the mouse
//! side button and the click with keys held that open it, its shape and its
//! size. The card shows the ring itself, or a line per slot with the ring
//! beside them; in either an item is dragged, added from a sheet over the
//! window, or removed, which leaves its slot free. A second ring is filled on
//! the same card. Every change applies at once.

// Submodules.
mod aim;
mod card_draw;
mod card_plan;
mod carried;
#[cfg(test)]
mod click_row_tests;
mod drag;
#[cfg(test)]
mod drag_tests;
mod editor_draw;
mod follow;
#[cfg(test)]
mod follow_tests;
#[cfg(test)]
mod kept_view_tests;
mod input;
mod keys;
mod list_draw;
mod model;
#[cfg(test)]
mod picture_tests;
#[cfg(test)]
mod view_tests;
#[cfg(test)]
mod ring_page_tests;
#[cfg(test)]
pub(in crate::ui) mod sample_tests;
#[cfg(test)]
mod sheet_tests;
#[cfg(test)]
mod side_button_row_tests;
mod sheet_draw;
mod sheet_input;
mod strip;

// -- Crate Imports --
use super::copy;
use super::model::SettingsModel;
use super::other_rows::RESET;
use super::pages::Page;
use super::rows::{Control, ON_OFF, RowId, RowSpec, row};
use super::target::Target;
use crate::config::{ChordButton, ChordKey, Edit, MouseChord, MouseClick, RingEdit, RingSize, RingSpot, SettingKey, SideButton};
use crate::ring::Shape;
use crate::ui::copy::Phrase;
use crate::ui::start::PathKind;

pub(in crate::ui) use card_draw::draw_choice;
pub(in crate::ui) use card_plan::lay_out_card;
pub(in crate::ui) use follow::RingInput;
pub use model::{RingKind, RingLine, RingOffer, RingPageModel};

pub(super) const QUICK_RING: &[RowSpec] = &[
    row(RowId::RingItems, copy::RING_ITEMS, None, Control::Ring),
    row(RowId::RingHotkey, copy::RING_PAGE_HOTKEY, Some(SettingKey::RingHotkey), Control::Hotkey),
    row(RowId::RingSideButton, copy::RING_SIDE_BUTTON, Some(SettingKey::RingSideButton), ON_OFF),
    row(RowId::RingSideChoice, copy::RING_SIDE_CHOICE, Some(SettingKey::RingSideButton), Control::Segmented(copy::RING_SIDE_CHOICES)),
    row(RowId::RingClick(ClickRow::Switch), copy::RING_CLICK, Some(SettingKey::RingMouseClick), ON_OFF),
    row(RowId::RingClick(ClickRow::Keys), copy::RING_CLICK_KEYS, Some(SettingKey::RingMouseClick), Control::Toggles(copy::RING_CLICK_KEY_CHOICES)),
    row(RowId::RingClick(ClickRow::Button), copy::RING_CLICK_BUTTON, Some(SettingKey::RingMouseClick), Control::Segmented(copy::RING_CLICK_BUTTONS)),
    row(RowId::RingShape, copy::RING_SHAPE, Some(SettingKey::RingShape), Control::Pictures(copy::RING_SHAPE_CHOICES)),
    row(RowId::RingSize, copy::RING_SIZE, Some(SettingKey::RingSize), Control::Segmented(copy::RING_SIZE_CHOICES)),
    row(RowId::ResetPage(Page::QuickRing), copy::RESET_QUICK_RING, None, RESET),
];

/// A row of the click with keys held: its switch, its keys, its button.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::ui) enum ClickRow {
    Switch,
    Keys,
    Button,
}

/// The side buttons, the shapes, the sizes and the click's buttons, in their
/// rows' order. The side button, switched
/// on, is the first one.
const SIDES: [SideButton; 2] = [SideButton::Back, SideButton::Forward];
const SHAPES: [Shape; 2] = [Shape::Comb, Shape::Signposts];
const SIZES: [RingSize; 3] = [RingSize::Small, RingSize::Medium, RingSize::Large];
const CLICKS: [ChordButton; 3] = [ChordButton::Left, ChordButton::Right, ChordButton::Middle];
const KEYS: [ChordKey; 3] = [ChordKey::Control, ChordKey::Alt, ChordKey::Shift];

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
    /// second ring `parent` opens, at `spot`.
    PickPath { parent: Option<String>, spot: RingSpot, kind: PathKind },
    /// Say that the ring is full.
    SayFull,
}

/// A part of the items' card, by the slot it is on from 0, or of the sheet.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::ui) enum RingPart {
    /// A slot: its cell on the ring, or its line.
    Slot(usize),
    /// The cross of a free slot, which takes it out of the ring.
    Shut(usize),
    /// The plus just before the slot.
    Gap(usize),
    /// The cross on a line's item.
    Remove(usize),
    /// Show the second ring the slot's item opens; the first ring again, by
    /// the button or by the ring's own way back.
    Edit(usize),
    Back,
    BackCell,
    /// The ring itself, or the list.
    View(usize),
    /// What the strip does with the chosen item: open its ring, choose it
    /// again, move it out to the first ring, move it into the second ring on
    /// a slot (none lists them), remove it.
    Open,
    Again,
    Out,
    Into(Option<usize>),
    Drop,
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

/// Whether a side button opens the ring.
pub(super) fn side_button_on(model: &SettingsModel) -> bool {
    model.settings.ring.side_button != SideButton::Off
}

/// The keys and button that open the ring, when they do.
fn click_of(model: &SettingsModel) -> Option<MouseChord> {
    model.settings.ring.mouse_click.chord()
}

/// Whether a click with keys held opens the ring.
pub(super) fn click_on(model: &SettingsModel) -> bool {
    click_of(model).is_some()
}

/// Which of the click's keys are held, in their row's order.
pub(super) fn keys_held(model: &SettingsModel) -> [bool; 3] {
    KEYS.map(|key| click_of(model).is_some_and(|chord| chord.holds(key)))
}

/// The edit pressing the key at `index` makes, and what the history calls it;
/// `None` for the only one held, which stays.
pub(super) fn key_edit(model: &SettingsModel, index: usize) -> Option<(Vec<Edit>, Phrase)> {
    let (chord, key) = (click_of(model)?, *KEYS.get(index)?);
    let held = !chord.holds(key);
    let step = Phrase::new(if held { copy::STEP_ON } else { copy::STEP_OFF });
    let step = step.with_copy("setting", *copy::RING_CLICK_KEY_STEPS.get(index)?);
    Some((vec![Edit::RingMouseClick(MouseClick::On(chord.with(key, held)?))], step))
}

/// Whether `id`'s switch is on: the side button's or the click's.
pub(super) fn toggled(model: &SettingsModel, id: RowId) -> bool {
    match id {
        RowId::RingClick(_) => click_on(model),
        _ => side_button_on(model),
    }
}

/// The edit turning `id`'s switch `on` or off makes. The click comes on as Alt
/// with the right button.
pub(super) fn toggle_edit(id: RowId, on: bool) -> Option<Edit> {
    Some(match id {
        RowId::RingClick(_) if on => Edit::RingMouseClick(MouseClick::On(MouseChord::ALT_RIGHT)),
        RowId::RingClick(_) => Edit::RingMouseClick(MouseClick::Off),
        _ => Edit::RingSideButton(if on { SIDES[0] } else { SideButton::Off }),
    })
}

/// The warning on the click's button row, when programs use that click.
pub(super) fn click_warning(model: &SettingsModel) -> Option<crate::locale::TextKey> {
    click_of(model).filter(|chord| chord.selects_several()).map(|_| copy::RING_CLICK_SELECTS)
}

/// The option chosen in `id`'s segmented control.
pub(super) fn chosen(model: &SettingsModel, id: RowId) -> Option<usize> {
    match id {
        RowId::RingSideChoice => SIDES.iter().position(|side| *side == model.settings.ring.side_button),
        RowId::RingShape => SHAPES.iter().position(|shape| *shape == model.settings.ring.shape),
        RowId::RingSize => SIZES.iter().position(|size| *size == model.settings.ring.size),
        RowId::RingClick(ClickRow::Button) => click_of(model).and_then(|chord| CLICKS.iter().position(|button| *button == chord.button)),
        RowId::RingFilter => model.ring.view.sheet.as_ref().map(|sheet| sheet.filter),
        _ => None,
    }
}

/// The edit choosing option `index` of `id` makes.
pub(super) fn look_edit(model: &SettingsModel, id: RowId, index: usize) -> Option<Edit> {
    match id {
        RowId::RingSideChoice => SIDES.get(index).map(|side| Edit::RingSideButton(*side)),
        RowId::RingShape => SHAPES.get(index).map(|shape| Edit::RingShape(*shape)),
        RowId::RingSize => SIZES.get(index).map(|size| Edit::RingSize(*size)),
        RowId::RingClick(ClickRow::Button) => {
            let chord = MouseChord { button: *CLICKS.get(index)?, ..click_of(model)? };
            Some(Edit::RingMouseClick(MouseClick::On(chord)))
        }
        _ => None,
    }
}
