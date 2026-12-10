//! The editor's tips: a rail cell's tip says the tool's name with its key as
//! a chip (none for Hide over a recording, where X cuts), and a line more
//! for the tools with something to warn of or to say; Done's tip names
//! what a plain click does, with Ctrl+Enter as chips. The view only says
//! which control a tip is about, what it holds and where the control sat in
//! the last frame; the application owns when it shows and the window it
//! shows in.

// -- Crate Imports --
use super::EditorView;
use super::target::EditorTarget;
use super::video::{ChipEnd, TransportPart};
use crate::config::{EditorDone, EditorTool};
use crate::locale::{Catalog, TextKey};
use crate::render::LogicalRect;
use crate::shortcuts::KeyRef;
use crate::ui::copy::{
    EDITOR_DONE, EDITOR_DONE_CLIPBOARD, EDITOR_KEEP_BOTH, EDITOR_REPLACE, EDITOR_TIP_CROP, EDITOR_TIP_HIDE,
    EDITOR_TIP_SELECT, EDITOR_TOOL_ARROW, EDITOR_TOOL_CROP, EDITOR_TOOL_ELLIPSE, EDITOR_TOOL_HIDE, EDITOR_TOOL_HIGHLIGHTER,
    EDITOR_TOOL_PEN, EDITOR_TOOL_RECTANGLE, EDITOR_TOOL_SELECT, EDITOR_TOOL_STEP, EDITOR_TOOL_TEXT, KEY_CTRL, KEY_ENTER,
    KeyPart, VIDEO_CUT, VIDEO_HINT_SELECT, VIDEO_MARK_END, VIDEO_MARK_START, VIDEO_TIP_BACK, VIDEO_TIP_FORWARD, VIDEO_TIP_MUTE,
    VIDEO_TIP_PAUSE, VIDEO_TIP_PLAY, VIDEO_TIP_UNMUTE, key_text, layout_legend,
};

/// Which control a tip is about.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EditorTipOwner {
    Tool(EditorTool),
    Done,
    /// A control of a video's dock.
    Transport(TransportPart),
    /// The timeline's bar while no part is selected, and a handle of the
    /// range selected.
    Bar,
    RangeEnd(ChipEnd),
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

/// The name and key of a transport control's tip: the key of the one that
/// plays or mutes names what it will do now.
fn transport_words(part: TransportPart, (playing, muted): (bool, bool), catalog: &Catalog) -> (TextKey, String) {
    let named = |key| key_text(key, false, catalog, &layout_legend);
    match part {
        TransportPart::FrameBack => (VIDEO_TIP_BACK, named(KeyRef::Left)),
        TransportPart::FrameForward => (VIDEO_TIP_FORWARD, named(KeyRef::Right)),
        TransportPart::PlayPause => (if playing { VIDEO_TIP_PAUSE } else { VIDEO_TIP_PLAY }, named(KeyRef::Space)),
        TransportPart::Mute => (if muted { VIDEO_TIP_UNMUTE } else { VIDEO_TIP_MUTE }, named(KeyRef::Letter(b'M'))),
        TransportPart::MarkStart => (VIDEO_MARK_START, named(KeyRef::Letter(b'I'))),
        TransportPart::MarkEnd => (VIDEO_MARK_END, named(KeyRef::Letter(b'O'))),
        TransportPart::Cut => (VIDEO_CUT, named(KeyRef::Letter(b'X'))),
    }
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
            EditorTarget::Transport(part) => Some(EditorTipOwner::Transport(part)),
            EditorTarget::Bar => self.hint_at().map(|_| EditorTipOwner::Bar),
            EditorTarget::RangeEnd(end) => Some(EditorTipOwner::RangeEnd(end)),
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
                // Over a recording X cuts, so Hide shows no key.
                let keyed = self.video.is_none() || tool != EditorTool::Hide;
                let chord = if keyed { vec![key_part(&key)] } else { Vec::new() };
                (EditorTarget::Tool(tool), words.map(|line| catalog.text(line).to_owned()).collect(), chord)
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
            EditorTipOwner::Transport(part) => {
                let (name, key) = transport_words(part, self.playback()?, catalog);
                (EditorTarget::Transport(part), vec![catalog.text(name).to_owned()], vec![key_part(&key)])
            }
            EditorTipOwner::Bar => (EditorTarget::Bar, vec![catalog.text(VIDEO_HINT_SELECT).to_owned()], Vec::new()),
            EditorTipOwner::RangeEnd(end) => {
                let (name, key) = if end == ChipEnd::Start { (VIDEO_MARK_START, 'I') } else { (VIDEO_MARK_END, 'O') };
                (EditorTarget::RangeEnd(end), vec![catalog.text(name).to_owned()], vec![key_part(&key.to_string())])
            }
        };
        let anchor = self.hits.iter().find(|(_, drawn)| *drawn == target).map(|(bounds, _)| *bounds)?;
        // The bar's hint stands at the pointer, not at the bar's middle.
        let anchor = match self.hint_at().filter(|_| owner == EditorTipOwner::Bar) {
            Some(x) => LogicalRect { left: x, right: x + 1.0, ..anchor },
            None => anchor,
        };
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
    fn the_dock_s_controls_name_themselves_with_their_keys_and_say_what_they_will_do_now() {
        use crate::ui::snap_editor::VideoView;
        use crate::ui::snap_editor::video::TransportPart;
        let mut view = EditorView::restored_video(&EditorState::default(), (1920, 1080), 96, VideoView::editing((960, 540), false, true));
        let at = LogicalRect { left: 400.0, top: 500.0, right: 428.0, bottom: 528.0 };
        let parts = [
            TransportPart::FrameBack,
            TransportPart::PlayPause,
            TransportPart::FrameForward,
            TransportPart::Mute,
            TransportPart::MarkStart,
            TransportPart::MarkEnd,
            TransportPart::Cut,
        ];
        view.hits.extend(parts.map(|part| (at, EditorTarget::Transport(part))));
        let tip = |view: &EditorView, part| {
            let tip = view.tip(EditorTipOwner::Transport(part), Catalog::english()).expect("a drawn control has a tip");
            (tip.words, tip.chord.into_iter().map(|key| key.text).collect::<Vec<_>>())
        };
        let said = |words: &str, key: &str| (vec![words.to_owned()], vec![key.to_owned()]);
        assert_eq!(tip(&view, TransportPart::FrameBack), said("Previous frame", "Left"));
        assert_eq!(tip(&view, TransportPart::FrameForward), said("Next frame", "Right"));
        assert_eq!(tip(&view, TransportPart::PlayPause), said("Play", "Space"));
        assert_eq!(tip(&view, TransportPart::Mute), said("Mute", "M"));
        assert_eq!(tip(&view, TransportPart::Cut), said("Cut", "X"), "Cut's key is X, the ruling for the video editor");
        assert_eq!(tip(&view, TransportPart::MarkStart), said("Mark start", "I"));
        assert_eq!(tip(&view, TransportPart::MarkEnd), said("Mark end", "O"));
        view.hits.push((at, EditorTarget::Tool(EditorTool::Hide)));
        let hide = view.tip(EditorTipOwner::Tool(EditorTool::Hide), Catalog::english()).expect("a drawn cell has a tip");
        assert!(hide.chord.is_empty() && hide.words[0] == "Hide", "over a recording X cuts, so Hide shows no key");
        view.set_playback((0, true, true), None);
        assert_eq!(tip(&view, TransportPart::PlayPause).0, ["Pause"]);
        assert_eq!(tip(&view, TransportPart::Mute).0, ["Unmute"]);
        view.hover(Some(EditorTarget::Transport(TransportPart::Mute)));
        assert_eq!(view.tip_owner(), Some(EditorTipOwner::Transport(TransportPart::Mute)));
        let french = view.tip(EditorTipOwner::Transport(TransportPart::Mute), Catalog::bundled("fr").expect("bundled")).expect("tip");
        assert_eq!(french.words, ["R\u{e9}tablir le son"]);
    }

    #[test]
    fn the_bar_hints_how_to_select_while_no_range_is_selected_and_a_handle_names_its_mark_and_key() {
        use crate::ui::snap_editor::VideoView;
        use crate::ui::snap_editor::video::{ChipEnd, TransportPart};
        let mut view = EditorView::restored_video(&EditorState::default(), (1920, 1080), 96, VideoView::editing((960, 540), false, true));
        let bar = LogicalRect { left: 69.0, top: 456.0, right: 1200.0, bottom: 482.0 };
        view.hits.push((bar, EditorTarget::Bar));
        view.hover(Some(EditorTarget::Bar));
        assert_eq!(view.tip_owner(), Some(EditorTipOwner::Bar));
        let hint = view.tip(EditorTipOwner::Bar, Catalog::english()).expect("a drawn bar has a hint");
        assert_eq!(hint.words, ["Drag across the timeline to select a part"]);
        assert!(hint.chord.is_empty());
        assert_eq!((hint.anchor.top, hint.anchor.bottom), (456.0, 482.0), "at the bar's height, a DIP wide at the pointer");
        let french = view.tip(EditorTipOwner::Bar, Catalog::bundled("fr").expect("bundled")).expect("tip");
        assert_eq!(french.words, ["Faites glisser sur la chronologie pour s\u{e9}lectionner une partie"]);
        let mut document = crate::screen_tools::Document::new_video(1920, 1080, 10_000).expect("a video");
        view.set_playback((1_000, false, false), None);
        view.transport(TransportPart::MarkStart, &mut document);
        view.set_playback((2_000, false, false), None);
        view.transport(TransportPart::MarkEnd, &mut document);
        assert_eq!(view.tip_owner(), None, "a range is selected: no hint");
        let handle = LogicalRect { left: 100.0, top: 468.0, right: 108.0, bottom: 502.0 };
        view.hits.push((handle, EditorTarget::RangeEnd(ChipEnd::Start)));
        view.hover(Some(EditorTarget::RangeEnd(ChipEnd::Start)));
        assert_eq!(view.tip_owner(), Some(EditorTipOwner::RangeEnd(ChipEnd::Start)));
        let tip = view.tip(EditorTipOwner::RangeEnd(ChipEnd::Start), Catalog::english()).expect("tip");
        assert_eq!((tip.words, tip.anchor), (vec!["Mark start".to_owned()], handle));
        assert_eq!(tip.chord.iter().map(|part| part.text.as_str()).collect::<Vec<_>>(), ["I"]);
        let end = view.tip(EditorTipOwner::RangeEnd(ChipEnd::End), Catalog::english());
        assert!(end.is_none(), "a handle not drawn has no tip");
        view.hits.push((handle, EditorTarget::RangeEnd(ChipEnd::End)));
        let end = view.tip(EditorTipOwner::RangeEnd(ChipEnd::End), Catalog::english()).expect("tip");
        assert_eq!(end.words, ["Mark end"]);
        assert_eq!(end.chord.iter().map(|part| part.text.as_str()).collect::<Vec<_>>(), ["O"]);
    }

    #[test]
    fn a_control_the_last_frame_did_not_draw_has_no_tip() {
        let view = EditorView::restored(&EditorState::default(), (800, 450), 96, true);
        assert_eq!(view.tip(EditorTipOwner::Done, Catalog::english()), None);
    }
}
