//! The editor's tips: a rail cell's tip says the tool's name with its key as
//! a chip, and a line more for the tools with something to warn of or to
//! say; Done's tip names what a plain click does, with Ctrl+Enter as chips.
//! The view only says which control a tip is about, what it holds and where
//! the control sat in the last frame; the application owns when it shows and
//! the window it shows in.

// -- Crate Imports --
use super::EditorView;
use super::target::EditorTarget;
use crate::config::{EditorDone, EditorTool};
use crate::locale::{Catalog, TextKey};
use crate::render::LogicalRect;
use crate::ui::copy::{
    EDITOR_DONE, EDITOR_DONE_CLIPBOARD, EDITOR_KEEP_BOTH, EDITOR_REPLACE, EDITOR_TIP_CROP, EDITOR_TIP_HIDE,
    EDITOR_TIP_SELECT, EDITOR_TOOL_ARROW, EDITOR_TOOL_CROP, EDITOR_TOOL_ELLIPSE, EDITOR_TOOL_HIDE, EDITOR_TOOL_HIGHLIGHTER,
    EDITOR_TOOL_PEN, EDITOR_TOOL_RECTANGLE, EDITOR_TOOL_SELECT, EDITOR_TOOL_STEP, EDITOR_TOOL_TEXT, KEY_CTRL, KEY_ENTER,
    KeyPart,
};

/// Which control a tip is about.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EditorTipOwner {
    Tool(EditorTool),
    Done,
}

/// A tip: its owner, the lines it says, the keys it shows as chips and the
/// control's bounds in the window's DIPs.
#[derive(Clone, Debug, PartialEq)]
pub struct EditorTip {
    pub owner: EditorTipOwner,
    pub words: Vec<String>,
    pub chord: Vec<KeyPart>,
    pub anchor: LogicalRect,
}

/// The key that arms `tool`.
pub fn tool_key(tool: EditorTool) -> char {
    match tool {
        EditorTool::Select => 'V',
        EditorTool::Pen => 'P',
        EditorTool::Highlighter => 'H',
        EditorTool::Arrow => 'A',
        EditorTool::Rectangle => 'R',
        EditorTool::Ellipse => 'O',
        EditorTool::Text => 'T',
        EditorTool::Step => 'N',
        EditorTool::Hide => 'X',
        EditorTool::Crop => 'C',
    }
}

fn tool_name(tool: EditorTool) -> TextKey {
    match tool {
        EditorTool::Select => EDITOR_TOOL_SELECT,
        EditorTool::Pen => EDITOR_TOOL_PEN,
        EditorTool::Highlighter => EDITOR_TOOL_HIGHLIGHTER,
        EditorTool::Arrow => EDITOR_TOOL_ARROW,
        EditorTool::Rectangle => EDITOR_TOOL_RECTANGLE,
        EditorTool::Ellipse => EDITOR_TOOL_ELLIPSE,
        EditorTool::Text => EDITOR_TOOL_TEXT,
        EditorTool::Step => EDITOR_TOOL_STEP,
        EditorTool::Hide => EDITOR_TOOL_HIDE,
        EditorTool::Crop => EDITOR_TOOL_CROP,
    }
}

/// The line under a tool's name, for the tools that have one.
fn tool_note(tool: EditorTool) -> Option<TextKey> {
    match tool {
        EditorTool::Select => Some(EDITOR_TIP_SELECT),
        EditorTool::Hide => Some(EDITOR_TIP_HIDE),
        EditorTool::Crop => Some(EDITOR_TIP_CROP),
        _ => None,
    }
}

fn key_part(text: &str) -> KeyPart {
    KeyPart { text: text.to_owned(), pointer: None }
}

impl EditorView {
    /// The control the pointer rests on that carries a tip: a rail cell, or
    /// Done's label. None while a button is held or a menu is open.
    pub fn tip_owner(&self) -> Option<EditorTipOwner> {
        if self.pressed.is_some() || self.menu_open || self.zoom_menu_open {
            return None;
        }
        match self.hover? {
            EditorTarget::Tool(tool) => Some(EditorTipOwner::Tool(tool)),
            EditorTarget::Done => Some(EditorTipOwner::Done),
            _ => None,
        }
    }

    /// The tip of `owner` as the last frame drew its control, or none when
    /// the control was not drawn.
    pub fn tip(&self, owner: EditorTipOwner, catalog: &Catalog) -> Option<EditorTip> {
        let (target, words, chord): (EditorTarget, Vec<String>, Vec<KeyPart>) = match owner {
            EditorTipOwner::Tool(tool) => {
                let words = [Some(tool_name(tool)), tool_note(tool)].into_iter().flatten();
                let key = tool_key(tool).to_string();
                (EditorTarget::Tool(tool), words.map(|line| catalog.text(line).to_owned()).collect(), vec![key_part(&key)])
            }
            EditorTipOwner::Done => {
                let line = match (self.is_split(), self.done_choice()) {
                    (false, _) => EDITOR_DONE_CLIPBOARD,
                    (true, EditorDone::Replace) => EDITOR_REPLACE,
                    (true, EditorDone::Both) => EDITOR_KEEP_BOTH,
                };
                let words = [EDITOR_DONE, line].map(|line| catalog.text(line).to_owned()).to_vec();
                (EditorTarget::Done, words, vec![key_part(catalog.text(KEY_CTRL)), key_part(catalog.text(KEY_ENTER))])
            }
        };
        let anchor = self.hits.iter().find(|(_, drawn)| *drawn == target).map(|(bounds, _)| *bounds)?;
        Some(EditorTip { owner, words, chord, anchor })
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{EditorTipOwner, tool_key};
    use crate::config::{EditorDone, EditorState, EditorTool};
    use crate::locale::Catalog;
    use crate::render::LogicalRect;
    use crate::ui::snap_editor::{EditorTarget, EditorView};

    const TOOLS: [(EditorTool, &str, char); 10] = [
        (EditorTool::Select, "Select", 'V'),
        (EditorTool::Pen, "Pen", 'P'),
        (EditorTool::Highlighter, "Highlighter", 'H'),
        (EditorTool::Arrow, "Arrow", 'A'),
        (EditorTool::Rectangle, "Rectangle", 'R'),
        (EditorTool::Ellipse, "Ellipse", 'O'),
        (EditorTool::Text, "Text", 'T'),
        (EditorTool::Step, "Step", 'N'),
        (EditorTool::Hide, "Hide", 'X'),
        (EditorTool::Crop, "Crop", 'C'),
    ];

    /// A view that drew its rail and Done, as a frame leaves it.
    fn drawn(saving: bool) -> EditorView {
        let mut view = EditorView::restored(&EditorState::default(), (800, 450), 96, saving);
        let cell = |top: f32| LogicalRect { left: 8.0, top, right: 44.0, bottom: top + 36.0 };
        for (index, (tool, _, _)) in TOOLS.iter().enumerate() {
            view.hits.push((cell(93.0 + index as f32 * 36.0), EditorTarget::Tool(*tool)));
        }
        view.hits.push((LogicalRect { left: 600.0, top: 48.0, right: 660.0, bottom: 76.0 }, EditorTarget::Done));
        view
    }

    #[test]
    fn every_tool_s_tip_says_its_name_and_its_letter_and_only_three_say_more() {
        let view = drawn(true);
        for (tool, name, letter) in TOOLS {
            let tip = view.tip(EditorTipOwner::Tool(tool), Catalog::english()).expect("a drawn cell has a tip");
            assert_eq!(tip.words[0], name);
            assert_eq!(tip.chord.iter().map(|part| part.text.as_str()).collect::<Vec<_>>(), [letter.to_string()]);
            assert_eq!(tool_key(tool), letter);
            let more = matches!(tool, EditorTool::Select | EditorTool::Hide | EditorTool::Crop);
            assert_eq!(tip.words.len(), if more { 2 } else { 1 }, "{name}");
        }
        let hide = view.tip(EditorTipOwner::Tool(EditorTool::Hide), Catalog::english()).expect("tip");
        assert_eq!(hide.words[1], "Solid covers the pixels for good. Mosaic can sometimes be undone.");
    }

    #[test]
    fn a_tip_stands_at_its_cell_and_every_tool_names_itself_in_french_too() {
        let view = drawn(true);
        let french = Catalog::bundled("fr").expect("bundled");
        let select = view.tip(EditorTipOwner::Tool(EditorTool::Select), french).expect("tip");
        assert_eq!(select.anchor, LogicalRect { left: 8.0, top: 93.0, right: 44.0, bottom: 129.0 });
        for (tool, name, _) in TOOLS {
            let tip = view.tip(EditorTipOwner::Tool(tool), french).expect("tip");
            assert!(!tip.words[0].is_empty() && !tip.words[0].contains("editor_"), "{name}: {:?}", tip.words);
        }
        assert_eq!(select.words[0], "S\u{e9}lection");
    }

    #[test]
    fn done_s_tip_names_what_a_plain_click_does_and_shows_ctrl_enter() {
        let mut view = drawn(true);
        let words = |view: &EditorView| view.tip(EditorTipOwner::Done, Catalog::english()).expect("tip").words;
        assert_eq!(words(&view), ["Done", "Replace the capture"]);
        view.done = EditorDone::Both;
        assert_eq!(words(&view), ["Done", "Keep both"]);
        let tip = view.tip(EditorTipOwner::Done, Catalog::english()).expect("tip");
        let chord: Vec<&str> = tip.chord.iter().map(|part| part.text.as_str()).collect();
        assert_eq!(chord, ["Ctrl", "Enter"]);
        assert_eq!(words(&drawn(false)), ["Done", "Updates the clipboard"], "saving off: no file to replace");
    }

    #[test]
    fn a_tip_is_called_for_by_a_rail_cell_or_done_and_by_nothing_while_pressed_or_a_menu_is_open() {
        let mut view = drawn(true);
        assert_eq!(view.tip_owner(), None);
        view.hover(Some(EditorTarget::Tool(EditorTool::Arrow)));
        assert_eq!(view.tip_owner(), Some(EditorTipOwner::Tool(EditorTool::Arrow)));
        view.hover(Some(EditorTarget::Copy));
        assert_eq!(view.tip_owner(), None, "Copy has no tip");
        view.hover(Some(EditorTarget::Done));
        assert_eq!(view.tip_owner(), Some(EditorTipOwner::Done));
        view.press(Some(EditorTarget::Done));
        assert_eq!(view.tip_owner(), None, "a press hides it");
        view.release(None);
        view.menu_open = true;
        assert_eq!(view.tip_owner(), None, "an open menu stands where the tip would");
    }

    #[test]
    fn a_control_the_last_frame_did_not_draw_has_no_tip() {
        let view = EditorView::restored(&EditorState::default(), (800, 450), 96, true);
        assert_eq!(view.tip(EditorTipOwner::Done, Catalog::english()), None);
    }
}
