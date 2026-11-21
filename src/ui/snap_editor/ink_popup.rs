//! The custom ink's popup, under the strip's eighth ink cell: a preview of
//! the colour, its HEX field, three tracks for its hue, saturation and
//! lightness (the seed tracks Settings draws), and Pick from screen while
//! Hexpick is installed with Hexway. A colour the popup settles on (a track
//! let go or stepped, a HEX that reads as a colour, a pick) becomes the
//! custom ink and is armed, or restyles the marks selected. The popup holds
//! the keyboard while it is open (`ink_popup_keys`). A press outside it
//! closes it and goes no further. It is drawn by `ink_popup_draw`.

// -- Crate Imports --
use super::EditorView;
use super::target::{EditorOutcome, EditorTarget};
use crate::config::{EditorState, HexColour};
use crate::render::theme::Rgb8;
use crate::render::{LogicalPoint, LogicalRect};
use crate::screen_tools::{Document, EditLabel, MarkId, Pixel};
use crate::ui::controls::{ChannelRange, SeedChannel, TextEdit, channel_values, colour_of, fraction_at};

/// The custom cell's place in the ink row.
pub(super) const CUSTOM_CELL: usize = 7;
/// The tracks: hue, saturation and lightness, each over its whole range.
pub(super) const CHANNELS: [ChannelRange; 3] = [
    ChannelRange { channel: SeedChannel::Hue, low: 0.0, high: 360.0 },
    ChannelRange { channel: SeedChannel::Saturation, low: 0.0, high: 1.0 },
    ChannelRange { channel: SeedChannel::Lightness, low: 0.0, high: 1.0 },
];
/// An arrow's step along each track: a degree of hue, a percent of the
/// others; Shift steps ten.
const STEPS: [f32; 3] = [1.0, 0.01, 0.01];
pub(super) const BIG_STEP: f32 = 10.0;
/// The field's room: `#` and six digits.
pub(super) const HEX_LENGTH: usize = 7;

/// The popup while it is open.
#[derive(Clone, Debug)]
pub(super) struct InkPopup {
    /// The tracks' values, kept rather than read back from the colour, so a
    /// grey keeps its hue.
    pub(super) values: [f32; 3],
    pub(super) field: TextEdit,
    /// The field's text reads as no colour, said once it was entered or left.
    pub(super) refused: bool,
    /// The track the pointer holds, and the values from before it did.
    held: Option<(usize, [f32; 3])>,
    /// The marks the popup last restyled: the next restyle of the same ones
    /// replaces that undo step.
    restyled: Option<Vec<MarkId>>,
}

impl InkPopup {
    /// The popup showing `colour`.
    fn at(colour: Rgb8) -> InkPopup {
        let mut popup = InkPopup { values: [0.0; 3], field: TextEdit::default(), refused: false, held: None, restyled: None };
        popup.show(channel_values(colour, &CHANNELS));
        popup
    }

    /// The colour the tracks make.
    pub(super) fn colour(&self) -> Rgb8 {
        colour_of(self.values, &CHANNELS)
    }

    /// Show `values`, the field's text following them, all of it selected.
    pub(super) fn show(&mut self, values: [f32; 3]) {
        self.values = values;
        self.field = TextEdit::with_text(&hex_of(self.colour()).canonical_text());
        self.field.select_all();
        self.refused = false;
    }
}

/// `colour` as the config writes it.
fn hex_of(colour: Rgb8) -> HexColour {
    HexColour { red: colour.red, green: colour.green, blue: colour.blue }
}

/// Whether `character` may be typed in the HEX field.
pub(super) fn hex_character(character: char) -> bool {
    character.is_ascii_hexdigit() || character == '#'
}

/// `values` with track `index` moved `steps` of its step, kept in range.
pub(super) fn stepped(values: [f32; 3], index: usize, steps: f32) -> [f32; 3] {
    let range = CHANNELS[index];
    let mut moved = values;
    moved[index] = (values[index] + STEPS[index] * steps).clamp(range.low, range.high);
    moved
}

/// The value track `index` takes at `x` along `track`.
fn value_at(track: LogicalRect, index: usize, x: f32) -> f32 {
    CHANNELS[index].value_at(fraction_at(track, x))
}

/// Whether `target` is one of the popup's.
pub(super) fn in_popup(target: EditorTarget) -> bool {
    matches!(target, EditorTarget::InkPopup | EditorTarget::InkHex | EditorTarget::InkTrack(_) | EditorTarget::PickInk)
}

impl EditorView {
    /// Whether Pick from screen is offered: Hexpick is installed with Hexway.
    pub fn offer_pick(&mut self, offered: bool) {
        self.offers_pick = offered;
    }

    /// Whether the popup is open, which then has the keyboard.
    pub fn holds_ink_popup(&self) -> bool {
        self.ink_popup.is_some()
    }

    /// Whether `target` is the cell whose popup is open, which draws hot.
    pub(super) fn opens_popup(&self, target: EditorTarget) -> bool {
        self.ink_popup.is_some() && target == EditorTarget::Ink(CUSTOM_CELL)
    }

    /// A restyle is about to be made while the popup is open: when the last
    /// undo step is the popup's own restyle of the same marks, it is taken
    /// back first, so a drag, the arrows or the typing are one step.
    pub(super) fn fold_popup_restyle(&mut self, document: &mut Document) {
        let selection = &self.selection;
        let Some(popup) = self.ink_popup.as_mut().filter(|_| !selection.is_empty()) else {
            return;
        };
        let last = document.undo_label() == Some(EditLabel::Restyled) && !document.can_redo();
        if last && popup.restyled.as_ref() == Some(selection) {
            document.undo();
        }
        popup.restyled = Some(selection.clone());
    }

    /// An ink cell was clicked and is chosen; the custom cell, chosen once it
    /// has a colour, also opens the popup, or closes it.
    pub(super) fn click_ink(&mut self, index: usize) -> EditorOutcome {
        let outcome = self.choose_ink(index);
        if index != CUSTOM_CELL || self.close_ink_popup() {
            return outcome;
        }
        let shown = self.custom_ink.map_or_else(|| self.drawing_ink(), |colour| Pixel { red: colour.red, green: colour.green, blue: colour.blue });
        self.ink_popup = Some(InkPopup::at(Rgb8::new(shown.red, shown.green, shown.blue)));
        self.focus = Some(EditorTarget::InkHex);
        outcome
    }

    /// Close the popup; the ring goes back to the custom cell when it rested
    /// in the popup. Whether it was open.
    pub(super) fn close_ink_popup(&mut self) -> bool {
        let open = self.ink_popup.take().is_some();
        if open && self.focus.is_some_and(in_popup) {
            self.focus = Some(EditorTarget::Ink(CUSTOM_CELL));
        }
        open
    }

    /// A press on `target`: one outside the popup and its cell closes it.
    /// Whether it did.
    pub(super) fn press_outside_popup(&mut self, target: Option<EditorTarget>) -> bool {
        let inside = target.is_some_and(|target| in_popup(target) || target == EditorTarget::Ink(CUSTOM_CELL));
        !inside && self.close_ink_popup()
    }

    /// Settle on `colour`: it becomes the custom ink and is armed, or with
    /// marks selected comes back as their ink; an open text box takes it.
    pub(super) fn settle(&mut self, colour: Rgb8) -> EditorOutcome {
        self.custom_ink = Some(hex_of(colour));
        let outcome = self.choose_ink(CUSTOM_CELL);
        self.restyle_box(EditorTarget::Ink(CUSTOM_CELL));
        outcome
    }

    /// Hexpick picked `colour` for the custom ink: the popup shows it and
    /// the editor settles on it.
    pub fn take_picked_ink(&mut self, colour: Pixel) -> EditorOutcome {
        let colour = Rgb8::new(colour.red, colour.green, colour.blue);
        if let Some(popup) = self.ink_popup.as_mut() {
            popup.show(channel_values(colour, &CHANNELS));
        }
        self.settle(colour)
    }

    /// After a press: a track pressed is held, its thumb at `at`. Whether
    /// the view changed.
    pub fn hold_track(&mut self, at: LogicalPoint) -> bool {
        let (Some(EditorTarget::InkTrack(index)), Some(popup)) = (self.pressed, self.ink_popup.as_mut()) else {
            return false;
        };
        popup.held = Some((index, popup.values));
        self.drag_track(at)
    }

    /// The pointer moved to `at`: the held track's thumb follows it, and the
    /// preview and the field show the colour it makes. Whether it moved.
    pub fn drag_track(&mut self, at: LogicalPoint) -> bool {
        let Some(index) = self.ink_popup.as_ref().and_then(|popup| popup.held).map(|(index, _)| index) else {
            return false;
        };
        let Some(track) = self.hits.iter().find(|(_, target)| *target == EditorTarget::InkTrack(index)).map(|(bounds, _)| *bounds) else {
            return false;
        };
        let Some(popup) = self.ink_popup.as_mut() else {
            return false;
        };
        let mut values = popup.values;
        values[index] = value_at(track, index, at.x);
        let moved = values != popup.values;
        if moved {
            popup.show(values);
        }
        moved
    }

    /// The button came up: a held track settles on its colour, wherever the
    /// pointer is.
    pub(super) fn end_track(&mut self) -> Option<EditorOutcome> {
        self.ink_popup.as_mut()?.held.take()?;
        let colour = self.ink_popup.as_ref()?.colour();
        Some(self.settle(colour))
    }

    /// The press was lost: a held track goes back to where it was.
    pub(super) fn drop_track(&mut self) -> bool {
        let Some((_, before)) = self.ink_popup.as_mut().and_then(|popup| popup.held.take()) else {
            return false;
        };
        self.ink_popup.as_mut().is_some_and(|popup| {
            popup.show(before);
            true
        })
    }

    /// What the editor remembers as it closes: the tool, the inks with the
    /// custom one, the thicknesses and what Done does.
    #[cfg_attr(not(test), expect(dead_code, reason = "the editor's close writes it"))]
    pub(super) fn remembered(&self) -> EditorState {
        EditorState {
            tool: self.tool,
            ink: self.ink,
            ink_highlighter: self.highlighter_ink,
            custom_ink: self.custom_ink,
            thickness: self.thickness,
            done: self.done,
            introduced: false,
        }
    }
}
