//! Start's text fields under the keys and the pointer. The query and the name
//! field take the keys every field shares (`text_command`); a press on a
//! field's text puts the caret where it lands, a drag selects, a double press
//! selects a word; Copy and Cut hand their text to the application and Paste
//! asks it for the clipboard's. The pointer takes the text cursor over the
//! text a field can take.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::{
    Start, StartAction, StartButton, StartKey, StartModifiers, StartOutcome, StartPointerEvent, Target,
};
use crate::render::LogicalPoint;
use crate::ui::controls::{ClipboardWish, FieldLayout, TextCommand, TextPointer, text_command};

/// Where Start's fields drew their text last frame, and the press selecting
/// in one of them.
#[derive(Clone, Debug, Default)]
pub(super) struct FieldPointers {
    pub(super) pointer: TextPointer,
    pub(super) query: Option<FieldLayout>,
    pub(super) name: Option<FieldLayout>,
    /// The press under way is in the name field, not the query.
    on_name: bool,
}

/// What a field's clipboard wish asks of the application.
fn clipboard_action(wish: ClipboardWish) -> StartAction {
    match wish {
        ClipboardWish::None => StartAction::None,
        ClipboardWish::Put(text) => StartAction::CopyText(text),
        ClipboardWish::Fetch => StartAction::Paste,
    }
}

impl Start {
    /// Whether results show: a query or Win+T's view, and not while the
    /// account's name is typed in the search row, where the query waits.
    pub(super) fn in_results(&self) -> bool {
        (!self.query.is_empty() || self.windows_view) && !self.renaming_in_search()
    }

    /// Do `command` to the query; results are found again when its text
    /// changed.
    pub(super) fn query_command(&mut self, command: TextCommand) -> StartOutcome {
        let applied = self.query.apply(command);
        let mut outcome = match applied.text_changed {
            true => self.after_query_edit(applied.changed),
            false => {
                self.motion.key_pressed();
                StartOutcome::redraw(applied.changed)
            }
        };
        outcome.action = clipboard_action(applied.clipboard);
        outcome
    }

    /// A key for the open name field, other than those that close it.
    pub(super) fn name_command(&mut self, key: StartKey, modifiers: StartModifiers) -> StartOutcome {
        if key == StartKey::ContextMenu {
            return self.open_name_menu();
        }
        match text_command(key, modifiers) {
            Some(command) => self.name_text_command(command),
            None => StartOutcome::unchanged(),
        }
    }

    /// Do `command` to the open name field.
    pub(super) fn name_text_command(&mut self, command: TextCommand) -> StartOutcome {
        let Some(field) = self.arrange.name.as_mut() else {
            return StartOutcome::unchanged();
        };
        let applied = field.text.apply(command);
        self.motion.menu_repaint();
        StartOutcome {
            redraw: applied.changed,
            action: clipboard_action(applied.clipboard),
            deadline: None,
        }
    }

    /// Whether `point` rests on text that can be typed in: the search
    /// field's text, empty or not, or an open name field's. Never while
    /// something is dragged, or where a menu, a dialog or a panel is drawn
    /// over the field.
    pub fn takes_text_at(&self, point: LogicalPoint) -> bool {
        if self.arrange.dragging() {
            return false;
        }
        match self.hit_test(point) {
            Some(Target::NameField) => true,
            Some(Target::Query) | None => {
                self.arrange.name.is_none() && self.fields.query.as_ref().is_some_and(|query| query.bounds.contains(point))
            }
            Some(_) => false,
        }
    }

    /// The pointer on a field's text: `Some` when the field took the event.
    pub(super) fn field_pointer(&mut self, event: &StartPointerEvent, now: Instant) -> Option<StartOutcome> {
        match *event {
            StartPointerEvent::Pressed {
                position,
                button: StartButton::Primary,
                modifiers,
                ..
            } => {
                if self.arrange.menu.is_some() || self.power_menu_open {
                    return None;
                }
                let shift = modifiers.shift;
                let changed = match self.hit_test(position) {
                    Some(Target::NameField) => {
                        let field = self.arrange.name.as_mut()?;
                        let layout = self.fields.name.as_ref();
                        self.fields.on_name = true;
                        self.motion.menu_repaint();
                        self.fields.pointer.press(&mut field.text, layout, position, shift, now)
                    }
                    Some(Target::Query) if self.arrange.name.is_none() => {
                        let layout = self.fields.query.as_ref();
                        self.fields.on_name = false;
                        self.motion.key_pressed();
                        self.fields.pointer.press(&mut self.query, layout, position, shift, now)
                    }
                    _ => return None,
                };
                Some(StartOutcome::redraw(changed))
            }
            StartPointerEvent::Moved { position } if self.fields.pointer.is_dragging() => {
                let changed = match self.fields.on_name {
                    true => match self.arrange.name.as_mut() {
                        Some(field) => self.fields.pointer.drag(&mut field.text, self.fields.name.as_ref(), position),
                        None => false,
                    },
                    false => self.fields.pointer.drag(&mut self.query, self.fields.query.as_ref(), position),
                };
                if changed {
                    self.motion.menu_repaint();
                    self.motion.key_pressed();
                }
                Some(StartOutcome::redraw(changed))
            }
            StartPointerEvent::Released {
                button: StartButton::Primary,
                ..
            } if self.fields.pointer.release() => Some(StartOutcome::unchanged()),
            StartPointerEvent::CaptureLost => {
                self.fields.pointer.release();
                None
            }
            _ => None,
        }
    }
}
