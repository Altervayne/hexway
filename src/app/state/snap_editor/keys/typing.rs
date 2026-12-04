//! The keys an open text box in a Hexsnap editor takes, which then has the
//! whole keyboard but the zoom's chords: a typed character, an input
//! method's composition included; Shift+Enter for a new line; Enter to close
//! the box and Ctrl+Enter to close it and do Done; Esc to close a menu open
//! over the box, else the box; Backspace and Delete, by word with Ctrl; the
//! arrows, Home and End, with Shift to select; Ctrl+A; Ctrl+C, Ctrl+X and
//! Ctrl+V through the clipboard, as plain text; and Ctrl+Z, which brings back
//! the text the box opened with. An input method takes the keys it composes
//! with: Windows hands those over as the processing key, which decodes as no
//! command at all, so the Enter that confirms a composition types its text
//! and never closes the box, and only its coming up is heard, which acts on
//! nothing. The hidden system caret follows the box's caret so a candidate
//! window and the Magnifier stay with the typing; it goes when the box
//! closes or the window steps back, and comes back with the window. The
//! drawn caret blinks at the system's rate on a timer of the window's own,
//! which runs only while the box is open in front.

// -- Crate Imports --
use super::super::super::AppState;
use super::super::super::start_input::PasteTarget;
use super::super::super::timers::tool_timers::EDITOR_CARET_TIMER;
use crate::platform::{Key, KeyEvent, KeyModifiers, ScreenRectangle, TimerId, WindowHandle};
use crate::render::{DpiScale, MotionScale};
use crate::ui::{BoxKey, CaretTimer, ClipKey, EditorKey, TextClipboard};

/// What a key does to an open box.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Typing {
    Key(BoxKey),
    Clip(ClipKey),
    /// Close a menu over the box, else the box.
    Escape,
    /// Close the box, then do Done.
    Done,
}

/// What `event` does to an open box, if anything. A held Enter or Esc is one
/// press; the rest repeat.
fn typing(event: &KeyEvent) -> Option<Typing> {
    let KeyEvent::Pressed { key, modifiers: KeyModifiers { shift, control, alt }, repeat } = *event else {
        return match *event {
            KeyEvent::Character(character) => Some(Typing::Key(BoxKey::Type(character))),
            _ => None,
        };
    };
    if alt {
        return None;
    }
    let key = match key {
        Key::Enter if shift => BoxKey::NewLine,
        Key::Enter | Key::Escape if repeat => return None,
        Key::Enter if control => return Some(Typing::Done),
        Key::Enter => BoxKey::Commit,
        Key::Escape => return Some(Typing::Escape),
        Key::Backspace => BoxKey::Back { word: control },
        Key::Delete => BoxKey::Forward { word: control },
        Key::ArrowLeft => BoxKey::Left { word: control, extend: shift },
        Key::ArrowRight => BoxKey::Right { word: control, extend: shift },
        Key::ArrowUp => BoxKey::Up { extend: shift },
        Key::ArrowDown => BoxKey::Down { extend: shift },
        Key::Home => BoxKey::Home { extend: shift },
        Key::End => BoxKey::End { extend: shift },
        Key::Letter('A') if control => BoxKey::SelectAll,
        Key::Letter('Z') if control && !shift => BoxKey::Revert,
        Key::Letter('C') if control => return Some(Typing::Clip(ClipKey::Copy)),
        Key::Letter('X') if control => return Some(Typing::Clip(ClipKey::Cut)),
        Key::Letter('V') if control => return Some(Typing::Clip(ClipKey::Paste)),
        _ => return None,
    };
    Some(Typing::Key(key))
}

/// What a clipboard key asked of the clipboard, done once the editor is let
/// go: the text to put on it, and whether a paste wants its text.
#[derive(Default)]
pub(in crate::app::state::snap_editor) struct ClipboardAsks {
    pub(in crate::app::state::snap_editor) put: Option<String>,
    pub(in crate::app::state::snap_editor) paste: bool,
}

impl TextClipboard for ClipboardAsks {
    fn put(&mut self, text: String) {
        self.put = Some(text);
    }

    fn ask(&mut self) {
        self.paste = true;
    }
}

/// Start, stop or keep the caret timer of the editor `window` as `blink` asks.
fn run_caret_timer(window: WindowHandle, blink: CaretTimer) {
    match blink {
        CaretTimer::Start(half_period) => {
            if let Err(error) = window.start_interval_timer(EDITOR_CARET_TIMER, half_period) {
                eprintln!("hexway: the editor's caret stays solid: {error}");
            }
        }
        CaretTimer::Stop => window.stop_timer(EDITOR_CARET_TIMER),
        CaretTimer::Keep => {}
    }
}

impl AppState {
    /// A key on the editor `window` while its text box is open.
    pub(in crate::app::state::snap_editor) fn type_in_snap_editor(&mut self, window: WindowHandle, event: &KeyEvent) {
        let Some(editor) = self.snap_editors.find_mut(window) else {
            return;
        };
        let measure = self.render_device.text_core().measure_context();
        let mut asks = ClipboardAsks::default();
        let (view, document) = (&mut editor.view, &mut editor.document);
        let changed = match typing(event) {
            None => false,
            Some(Typing::Key(key)) => view.text_key(document, &measure, key),
            Some(Typing::Clip(key)) => view.clip_key(&measure, key, &mut asks),
            Some(Typing::Escape) => view.close_menus() || view.text_key(document, &measure, BoxKey::Commit),
            Some(Typing::Done) => view.text_key(document, &measure, BoxKey::Commit) | view.press_key(document, &measure, EditorKey::Done),
        };
        let serial = editor.serial;
        if changed {
            window.invalidate_all();
        }
        if let Some(text) = asks.put {
            self.copy_to_clipboard(window, text);
        }
        if asks.paste {
            self.paste_from_clipboard(window, PasteTarget::Editor(serial));
        }
        self.follow_text_caret(window, false);
        self.carry_video_asks(window);
    }

    /// The clipboard's text came back for the box of editor `serial`: it goes
    /// over the box's selection, if the box is still open.
    pub(in crate::app::state) fn paste_in_snap_editor(&mut self, serial: u32, text: &str) {
        let Some(window) = self.snap_editors.handle_of(serial) else {
            return;
        };
        let Some(editor) = self.snap_editors.find_mut(window) else {
            return;
        };
        let measure = self.render_device.text_core().measure_context();
        // The custom ink's HEX field, when it has the ring, takes it first.
        let pasted = match editor.view.paste_in_ink_popup(text) {
            Some(outcome) => {
                editor.view.act(&mut editor.document, &measure, outcome);
                true
            }
            None => editor.view.paste_text(&measure, text),
        };
        if pasted {
            window.invalidate_all();
        }
        self.follow_text_caret(window, false);
    }

    /// Fit the open box of the editor `window` to its text, and keep the
    /// system caret at its caret while the window is in front; take it away
    /// when no box is open or the window is behind. Unless `force`d, the
    /// caret is placed again only when the box or the zoom changed.
    pub(in crate::app::state::snap_editor) fn follow_text_caret(&mut self, window: WindowHandle, force: bool) {
        let Some(editor) = self.snap_editors.find_mut(window) else {
            return;
        };
        if !(editor.view.caret_moved() || force) {
            return;
        }
        let measure = self.render_device.text_core().measure_context();
        if editor.view.fit_text(&measure) {
            window.invalidate_all();
            editor.view.caret_moved();
        }
        let scale = DpiScale::from_dots_per_inch(editor.surface.scale_and_size().0);
        let caret = editor.view.text_caret(&measure).filter(|_| window.is_foreground()).map(|caret| ScreenRectangle {
            left: scale.logical_to_physical(caret.left),
            top: scale.logical_to_physical(caret.top),
            right: scale.logical_to_physical(caret.right),
            bottom: scale.logical_to_physical(caret.bottom),
        });
        window.place_system_caret(caret);
        // The caret shows solid again, and blinks from now while the box is open in front.
        let half_period = self.caret_blink.filter(|_| self.motion_scale == MotionScale::Full);
        let blink = editor.view.wake_caret(editor.view.is_typing() && window.is_foreground(), half_period);
        run_caret_timer(window, blink);
    }

    /// The caret timer on the editor `window`, when `timer` is it: the
    /// caret flips, or rests and the timer stops.
    pub(in crate::app::state) fn on_editor_caret_timer(&mut self, window: WindowHandle, timer: TimerId) -> bool {
        let Some(editor) = self.snap_editors.find_mut(window).filter(|_| timer == EDITOR_CARET_TIMER) else {
            return false;
        };
        let (blink, flipped) = editor.view.tick_caret(editor.view.is_typing() && window.is_foreground());
        run_caret_timer(window, blink);
        if flipped {
            window.invalidate_all();
        }
        true
    }

    /// Place or take away every editor's system caret, as the foreground
    /// moved among them.
    pub(in crate::app::state::snap_editor) fn follow_text_carets(&mut self) {
        let windows: Vec<WindowHandle> = self.snap_editors.open.iter().map(|editor| editor.handle).collect();
        windows.into_iter().for_each(|window| self.follow_text_caret(window, true));
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{Typing, typing};
    use crate::platform::{Key, KeyEvent, KeyModifiers};
    use crate::ui::{BoxKey, ClipKey};

    const PLAIN: KeyModifiers = KeyModifiers { shift: false, control: false, alt: false };
    const SHIFT: KeyModifiers = KeyModifiers { shift: true, ..PLAIN };
    const CONTROL: KeyModifiers = KeyModifiers { control: true, ..PLAIN };

    fn press(key: Key, modifiers: KeyModifiers) -> Option<Typing> {
        typing(&KeyEvent::Pressed { key, modifiers, repeat: false })
    }

    fn box_key(key: BoxKey) -> Option<Typing> {
        Some(Typing::Key(key))
    }

    #[test]
    fn enter_closes_the_box_ctrl_enter_also_does_done_shift_enter_breaks_the_line_and_a_held_enter_or_esc_is_one_press() {
        assert_eq!(press(Key::Enter, PLAIN), box_key(BoxKey::Commit));
        assert_eq!(press(Key::Enter, CONTROL), Some(Typing::Done));
        assert_eq!(press(Key::Escape, PLAIN), Some(Typing::Escape), "a menu first, then the box, keeping what was typed");
        assert_eq!(press(Key::Enter, SHIFT), box_key(BoxKey::NewLine));
        let held = |key, modifiers| typing(&KeyEvent::Pressed { key, modifiers, repeat: true });
        assert_eq!((held(Key::Enter, PLAIN), held(Key::Escape, PLAIN), held(Key::Enter, CONTROL)), (None, None, None));
    }

    #[test]
    fn an_input_method_s_enter_types_its_composition_and_never_closes_the_box() {
        // While composing, the keys reach the window as the processing key,
        // which decodes as no command: what arrives is the result's characters
        // and the Enter coming up.
        let composed = [KeyEvent::Character('\u{65E5}'), KeyEvent::Character('\u{672C}'), KeyEvent::Released { key: Key::Enter }];
        let keys: Vec<Option<Typing>> = composed.iter().map(typing).collect();
        assert_eq!(keys, [box_key(BoxKey::Type('\u{65E5}')), box_key(BoxKey::Type('\u{672C}')), None]);
        assert!(!keys.contains(&box_key(BoxKey::Commit)));
        assert_eq!(typing(&KeyEvent::Pressed { key: Key::Typing, modifiers: PLAIN, repeat: false }), None);
    }

    #[test]
    fn the_editing_keys_read_with_ctrl_by_word_and_shift_to_select_and_alt_and_letters_as_chords_do_nothing() {
        assert_eq!(press(Key::Backspace, CONTROL), box_key(BoxKey::Back { word: true }));
        assert_eq!(press(Key::Delete, PLAIN), box_key(BoxKey::Forward { word: false }));
        assert_eq!(press(Key::ArrowLeft, KeyModifiers { shift: true, ..CONTROL }), box_key(BoxKey::Left { word: true, extend: true }));
        assert_eq!(press(Key::ArrowDown, SHIFT), box_key(BoxKey::Down { extend: true }));
        assert_eq!(press(Key::End, PLAIN), box_key(BoxKey::End { extend: false }));
        assert_eq!(press(Key::Letter('A'), CONTROL), box_key(BoxKey::SelectAll));
        assert_eq!(press(Key::ArrowLeft, KeyModifiers { alt: true, ..PLAIN }), None);
        assert_eq!(press(Key::Letter('B'), CONTROL), None);
        assert_eq!(typing(&KeyEvent::Character('t')), box_key(BoxKey::Type('t')), "a letter types, it arms no tool");
    }

    #[test]
    fn ctrl_c_x_and_v_go_to_the_clipboard_and_ctrl_z_reverts_the_box_but_ctrl_shift_z_does_nothing() {
        assert_eq!(press(Key::Letter('C'), CONTROL), Some(Typing::Clip(ClipKey::Copy)));
        assert_eq!(press(Key::Letter('X'), CONTROL), Some(Typing::Clip(ClipKey::Cut)));
        assert_eq!(press(Key::Letter('V'), CONTROL), Some(Typing::Clip(ClipKey::Paste)));
        assert_eq!(press(Key::Letter('Z'), CONTROL), box_key(BoxKey::Revert));
        assert_eq!(press(Key::Letter('Z'), KeyModifiers { shift: true, ..CONTROL }), None, "no redo inside the box");
        assert_eq!(press(Key::Letter('C'), PLAIN), None, "a bare letter types as a character");
    }
}
