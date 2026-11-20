//! What an open text box shares with the rest of the editor: its text with
//! the clipboard, and its look with the strip. Ctrl+C and Ctrl+X put the
//! selected text on the clipboard, Ctrl+X taking it out of the box, and
//! Ctrl+V asks the clipboard for its plain text, which comes back to
//! `paste_text` once it is read: the window reads it outside its handler, a
//! test from a clipboard of its own. While a box edits a mark, the strip
//! shows that mark's ink, size and plate. Esc closes a menu over the box
//! before the box, and the system caret moves only when the box or the zoom
//! did.

// -- Crate Imports --
use super::EditorView;
use super::select::{Look, look_of};
use crate::render::MeasureContext;

/// A clipboard key an open box takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClipKey {
    Copy,
    Cut,
    Paste,
}

/// Where a box's text goes and where a paste comes from.
pub trait TextClipboard {
    /// Hold `text`.
    fn put(&mut self, text: String);
    /// Read the text held, for `paste_text`.
    fn ask(&mut self);
}

impl EditorView {
    /// A clipboard key for the open box: a copy or a cut of nothing selected
    /// does nothing. Whether the box changed.
    pub fn clip_key(&mut self, measure: &MeasureContext<'_>, key: ClipKey, clipboard: &mut impl TextClipboard) -> bool {
        let Some(open) = self.text_box.as_mut() else {
            return false;
        };
        let changed = match key {
            ClipKey::Paste => {
                clipboard.ask();
                return false;
            }
            ClipKey::Copy | ClipKey::Cut => {
                let selected = open.text.selected_text();
                if selected.is_empty() {
                    return false;
                }
                clipboard.put(selected);
                key == ClipKey::Cut && open.text.remove_selected()
            }
        };
        self.fit_text(measure) | changed
    }

    /// The clipboard's text came back: it goes over the open box's
    /// selection, as plain text. Whether the box changed.
    pub fn paste_text(&mut self, measure: &MeasureContext<'_>, text: &str) -> bool {
        let pasted = self.text_box.as_mut().is_some_and(|open| open.text.paste(text));
        self.fit_text(measure) | pasted
    }

    /// Esc while the box is open: a menu open over it closes first. Whether
    /// one closed.
    pub fn close_menus(&mut self) -> bool {
        std::mem::take(&mut self.menu_open) | std::mem::take(&mut self.zoom_menu_open)
    }

    /// Whether the box or the zoom changed since the last ask, so the system
    /// caret is placed again only when it could have moved.
    pub fn caret_moved(&mut self) -> bool {
        let same = self.caret_key.as_ref().is_some_and(|(open, zoom)| *open == self.text_box && *zoom == self.zoom);
        if !same {
            self.caret_key = Some((self.text_box.clone(), self.zoom.clone()));
        }
        !same
    }

    /// The look of the mark open in the box, for the strip to show.
    pub(super) fn box_look(&self) -> Option<Look> {
        let open = self.text_box.as_ref().filter(|open| open.editing.is_some())?;
        look_of(&self.box_mark()?, open.scale)
    }

    /// The plate the strip shows: that of a mark open in the box, else the
    /// armed one.
    pub(super) fn shown_plate(&self) -> bool {
        match self.text_box.as_ref() {
            Some(open) if open.editing.is_some() => open.plate,
            _ => self.plate,
        }
    }
}
