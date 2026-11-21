//! The keys the custom ink's popup takes while it is open: Tab walks its
//! parts, Left and Right step the track the ring rests on, Enter acts, Esc
//! closes it, and the HEX field takes hex digits, the keys every field
//! answers and the clipboard's text.

// -- Crate Imports --
use super::EditorView;
use super::ink_popup::{BIG_STEP, CHANNELS, HEX_LENGTH, hex_character, in_popup, stepped};
use super::keys::KeyEffect;
use super::target::{EditorOutcome, EditorTarget};
use super::text_clip::TextClipboard;
use crate::config::HexColour;
use crate::render::theme::Rgb8;
use crate::ui::controls::{ClipboardWish, channel_values, text_command};
use crate::ui::start::{StartKey, StartKeyEvent, StartModifiers};

impl EditorView {
    /// A key while the popup is open, the field's clipboard work asked of
    /// `clipboard`.
    pub fn ink_popup_key(&mut self, event: StartKeyEvent, clipboard: &mut impl TextClipboard) -> KeyEffect {
        let in_field = self.focus == Some(EditorTarget::InkHex);
        let Some(popup) = self.ink_popup.as_mut() else {
            return KeyEffect::default();
        };
        match event {
            StartKeyEvent::Character(character) if in_field && hex_character(character) => {
                let typed = popup.field.insert_within(&character.to_string(), HEX_LENGTH);
                if typed { self.field_changed() } else { KeyEffect::default() }
            }
            StartKeyEvent::Pressed { key, modifiers, repeat } => self.popup_pressed(key, modifiers, repeat, clipboard),
            _ => KeyEffect::default(),
        }
    }

    fn popup_pressed(&mut self, key: StartKey, modifiers: StartModifiers, repeat: bool, clipboard: &mut impl TextClipboard) -> KeyEffect {
        let mut effect = KeyEffect { redraw: true, ..KeyEffect::default() };
        match (key, self.focus) {
            (StartKey::Escape | StartKey::Enter, _) if repeat => effect.redraw = false,
            (StartKey::Escape, _) => effect.redraw = self.close_ink_popup(),
            (StartKey::Tab, _) => {
                self.leave_field();
                self.cycle_popup_focus(modifiers.shift);
            }
            (StartKey::Enter, Some(EditorTarget::PickInk)) => effect.outcome = EditorOutcome::PickInk,
            (StartKey::Enter, Some(EditorTarget::InkHex)) if !self.leave_field() => {}
            (StartKey::Enter, _) => {
                self.close_ink_popup();
            }
            (StartKey::Left | StartKey::Right, Some(EditorTarget::InkTrack(index))) => {
                let steps = if key == StartKey::Left { -1.0 } else { 1.0 } * if modifiers.shift { BIG_STEP } else { 1.0 };
                // A track already at its end changes nothing.
                let Some(popup) = self.ink_popup.as_mut().filter(|popup| stepped(popup.values, index, steps) != popup.values) else {
                    return KeyEffect::default();
                };
                popup.show(stepped(popup.values, index, steps));
                let colour = popup.colour();
                effect.outcome = self.settle(colour);
            }
            (_, Some(EditorTarget::InkHex)) => return self.field_key(key, modifiers, clipboard),
            _ => effect.redraw = false,
        }
        effect
    }

    /// A field key on the HEX field: an edit, a move, or the clipboard.
    fn field_key(&mut self, key: StartKey, modifiers: StartModifiers, clipboard: &mut impl TextClipboard) -> KeyEffect {
        let Some(applied) = text_command(key, modifiers).zip(self.ink_popup.as_mut()).map(|(command, popup)| popup.field.apply(command)) else {
            return KeyEffect::default();
        };
        match applied.clipboard {
            ClipboardWish::Put(text) => clipboard.put(text),
            ClipboardWish::Fetch => clipboard.ask(),
            ClipboardWish::None => {}
        }
        match applied.text_changed {
            true => self.field_changed(),
            false => KeyEffect { redraw: applied.changed, ..KeyEffect::default() },
        }
    }

    /// The field's text changed: a colour it reads as is settled on at once,
    /// and its refusal goes until it is entered or left again.
    fn field_changed(&mut self) -> KeyEffect {
        let Some(popup) = self.ink_popup.as_mut() else {
            return KeyEffect::default();
        };
        popup.refused = false;
        let mut effect = KeyEffect { redraw: true, ..KeyEffect::default() };
        if let Some(colour) = HexColour::parse(popup.field.text()) {
            let colour = Rgb8::new(colour.red, colour.green, colour.blue);
            popup.values = channel_values(colour, &CHANNELS);
            effect.outcome = self.settle(colour);
        }
        effect
    }

    /// The clipboard's text came back while the HEX field has the ring. The
    /// whole of it, trimmed, is a colour as Settings reads one, which the
    /// field shows and the editor settles on; anything else, an alpha
    /// included, is refused and the field keeps its text. What it settled
    /// on; none when the field does not have the ring.
    pub fn paste_in_ink_popup(&mut self, text: &str) -> Option<EditorOutcome> {
        if self.focus != Some(EditorTarget::InkHex) {
            return None;
        }
        let popup = self.ink_popup.as_mut()?;
        let Some(colour) = HexColour::parse(text.trim()) else {
            popup.refused = true;
            return Some(EditorOutcome::Nothing);
        };
        let colour = Rgb8::new(colour.red, colour.green, colour.blue);
        popup.show(channel_values(colour, &CHANNELS));
        Some(self.settle(colour))
    }

    /// The ring leaves the field: a text that reads as no colour is refused.
    /// Whether the text was a colour.
    fn leave_field(&mut self) -> bool {
        let in_field = self.focus == Some(EditorTarget::InkHex);
        let Some(popup) = self.ink_popup.as_mut().filter(|_| in_field) else {
            return true;
        };
        let colour = HexColour::parse(popup.field.text()).is_some();
        popup.refused = !colour;
        colour
    }

    /// Tab walks the popup's parts as the last frame drew them.
    fn cycle_popup_focus(&mut self, back: bool) {
        let parts: Vec<EditorTarget> = self.hits.iter().map(|(_, target)| *target).filter(|target| in_popup(*target) && *target != EditorTarget::InkPopup).collect();
        let Some(last) = parts.len().checked_sub(1) else {
            return;
        };
        let at = self.focus.and_then(|focus| parts.iter().position(|part| *part == focus));
        let next = match (at, back) {
            (None, false) => 0,
            (None, true) => last,
            (Some(place), false) => (place + 1) % parts.len(),
            (Some(place), true) => (place + last) % parts.len(),
        };
        self.focus = Some(parts[next]);
        if let (EditorTarget::InkHex, Some(popup)) = (parts[next], self.ink_popup.as_mut()) {
            popup.field.select_all();
        }
    }
}
