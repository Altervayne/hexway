//! What the Hexsnap editor remembers between sessions, under `[editor]` of
//! `state.ini`: the last tool, the ink and the custom ink, the thickness of
//! each family of marks, what Done does, and whether the one-time line naming
//! the "After a capture" setting was shown. It is state, not intent, and it is
//! written once, when an editor closes; nothing is written at load. Size and
//! position are not remembered. A value that does not read is its default
//! alone, and Crop and Hide never come back as the tool: Select does. The
//! tokens are English in every language, read ignoring ASCII case.

// -- Std Imports --
use std::path::Path;

// -- Crate Imports --
use super::tokens::{parse_token, token_of};
use crate::config::HexColour;
use crate::config::decode::decode;
use crate::config::ini::parse;
use crate::config::settings::{StoreOperation, read_settings_bytes};
use crate::config::values::parse_bool;

const SECTION_EDITOR: &str = "editor";
const KEY_TOOL: &str = "tool";
const KEY_INK: &str = "ink";
const KEY_INK_HIGHLIGHTER: &str = "ink_highlighter";
const KEY_CUSTOM_INK: &str = "custom_ink";
const KEY_STROKE: &str = "thickness_stroke";
const KEY_HIGHLIGHTER: &str = "thickness_highlighter";
const KEY_TEXT: &str = "thickness_text";
const KEY_STEP: &str = "thickness_step";
const KEY_DONE: &str = "done";
const KEY_INTRODUCED: &str = "introduced";

/// The tool armed when the editor last closed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EditorTool {
    Select,
    Pen,
    Highlighter,
    Arrow,
    Rectangle,
    Ellipse,
    Text,
    Step,
    Hide,
    Crop,
}

/// The ink of the next mark: one of the seven fixed inks, or the custom one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EditorInk {
    Orange,
    Red,
    Yellow,
    Green,
    Blue,
    White,
    Black,
    Custom,
}

/// The ink of the next highlighter mark: its own five, never a dark one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HighlighterInk {
    Yellow,
    Green,
    Pink,
    Orange,
    Blue,
}

/// One of the three widths of a family of marks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EditorThickness {
    Thin,
    Medium,
    Thick,
}

/// What the Done button does with the edited image.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EditorDone {
    /// The edited image is written over the capture's file.
    Replace,
    /// The edited image is saved in addition to the original.
    Both,
}

const TOOLS: [(EditorTool, &str); 10] = [
    (EditorTool::Select, "select"),
    (EditorTool::Pen, "pen"),
    (EditorTool::Highlighter, "highlighter"),
    (EditorTool::Arrow, "arrow"),
    (EditorTool::Rectangle, "rectangle"),
    (EditorTool::Ellipse, "ellipse"),
    (EditorTool::Text, "text"),
    (EditorTool::Step, "step"),
    (EditorTool::Hide, "hide"),
    (EditorTool::Crop, "crop"),
];
const INKS: [(EditorInk, &str); 8] = [
    (EditorInk::Orange, "orange"),
    (EditorInk::Red, "red"),
    (EditorInk::Yellow, "yellow"),
    (EditorInk::Green, "green"),
    (EditorInk::Blue, "blue"),
    (EditorInk::White, "white"),
    (EditorInk::Black, "black"),
    (EditorInk::Custom, "custom"),
];
const HIGHLIGHTER_INKS: [(HighlighterInk, &str); 5] = [
    (HighlighterInk::Yellow, "yellow"),
    (HighlighterInk::Green, "green"),
    (HighlighterInk::Pink, "pink"),
    (HighlighterInk::Orange, "orange"),
    (HighlighterInk::Blue, "blue"),
];
const THICKNESSES: [(EditorThickness, &str); 3] =
    [(EditorThickness::Thin, "thin"), (EditorThickness::Medium, "medium"), (EditorThickness::Thick, "thick")];
const DONES: [(EditorDone, &str); 2] = [(EditorDone::Replace, "replace"), (EditorDone::Both, "both")];

impl EditorTool {
    pub fn token(self) -> &'static str {
        token_of(&TOOLS, &self)
    }

    /// The tool that comes back at the next session: Crop and Hide act on
    /// the picture and are never armed on their own, so they give Select.
    pub fn restored(self) -> EditorTool {
        match self {
            EditorTool::Hide | EditorTool::Crop => EditorTool::Select,
            other => other,
        }
    }
}

impl EditorInk {
    pub fn token(self) -> &'static str {
        token_of(&INKS, &self)
    }
}

impl HighlighterInk {
    pub fn token(self) -> &'static str {
        token_of(&HIGHLIGHTER_INKS, &self)
    }
}

impl EditorThickness {
    pub fn token(self) -> &'static str {
        token_of(&THICKNESSES, &self)
    }
}

impl EditorDone {
    pub fn token(self) -> &'static str {
        token_of(&DONES, &self)
    }
}

/// The thickness of each family of marks: pen, arrow, rectangle and ellipse
/// share one; the highlighter, the text and the step badge each have their own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FamilyThickness {
    pub stroke: EditorThickness,
    pub highlighter: EditorThickness,
    pub text: EditorThickness,
    pub step: EditorThickness,
}

/// What the editor remembers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EditorState {
    pub tool: EditorTool,
    pub ink: EditorInk,
    /// The highlighter's own ink, remembered apart from `ink`.
    pub ink_highlighter: HighlighterInk,
    /// The picked ink; `None` until one was picked.
    pub custom_ink: Option<HexColour>,
    pub thickness: FamilyThickness,
    pub done: EditorDone,
    /// Whether the one-time line naming the setting was shown.
    pub introduced: bool,
}

impl Default for EditorState {
    fn default() -> EditorState {
        let medium = EditorThickness::Medium;
        EditorState {
            tool: EditorTool::Select,
            ink: EditorInk::Orange,
            ink_highlighter: HighlighterInk::Yellow,
            custom_ink: None,
            thickness: FamilyThickness { stroke: medium, highlighter: medium, text: medium, step: medium },
            done: EditorDone::Replace,
            introduced: false,
        }
    }
}

/// One change to the editor's state, applied to the file as it reads at the
/// save: the state an editor closes with, or that the one-time line was shown.
/// A close keeps a stored custom ink it has none for and a line already shown.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EditorChange {
    Remember(EditorState),
    #[cfg_attr(not(test), expect(dead_code, reason = "nothing shows the one-time line yet; its save is in place for it"))]
    Introduced,
}

impl EditorState {
    /// This state with `change` applied.
    pub fn changed(self, change: EditorChange) -> EditorState {
        match change {
            EditorChange::Remember(new) => {
                let custom_ink = new.custom_ink.or(self.custom_ink);
                EditorState {
                    tool: new.tool.restored(),
                    ink: if new.ink == EditorInk::Custom && custom_ink.is_none() { EditorInk::Orange } else { new.ink },
                    custom_ink,
                    introduced: self.introduced || new.introduced,
                    ..new
                }
            }
            EditorChange::Introduced => EditorState { introduced: true, ..self },
        }
    }

    /// The state a file's bytes hold; `None` when the bytes do not decode.
    pub(super) fn from_bytes(bytes: &[u8]) -> Option<EditorState> {
        let text = decode(bytes).ok()?;
        let document = parse(&text, &mut Vec::new());
        let value = |key: &str| {
            document
                .section(SECTION_EDITOR)
                .and_then(|section| section.entry(key))
                .map(|entry| entry.value.as_str())
                .unwrap_or_default()
        };
        let defaults = EditorState::default();
        let thickness = |key: &str, default: EditorThickness| parse_token(&THICKNESSES, "")(value(key)).unwrap_or(default);
        let custom_ink = HexColour::parse(value(KEY_CUSTOM_INK));
        let ink = parse_token(&INKS, "")(value(KEY_INK)).unwrap_or(defaults.ink);
        Some(EditorState {
            tool: parse_token(&TOOLS, "")(value(KEY_TOOL)).map_or(defaults.tool, EditorTool::restored),
            ink: if ink == EditorInk::Custom && custom_ink.is_none() { defaults.ink } else { ink },
            ink_highlighter: parse_token(&HIGHLIGHTER_INKS, "")(value(KEY_INK_HIGHLIGHTER)).unwrap_or(defaults.ink_highlighter),
            custom_ink,
            thickness: FamilyThickness {
                stroke: thickness(KEY_STROKE, defaults.thickness.stroke),
                highlighter: thickness(KEY_HIGHLIGHTER, defaults.thickness.highlighter),
                text: thickness(KEY_TEXT, defaults.thickness.text),
                step: thickness(KEY_STEP, defaults.thickness.step),
            },
            done: parse_token(&DONES, "")(value(KEY_DONE)).unwrap_or(defaults.done),
            introduced: parse_bool(value(KEY_INTRODUCED)).unwrap_or(defaults.introduced),
        })
    }

    /// The operations that write every key; the custom ink only once picked.
    pub(super) fn operations(self) -> Vec<StoreOperation> {
        let set = |key: &str, value: &str| StoreOperation::SetKey {
            section: SECTION_EDITOR.to_owned(),
            key: key.to_owned(),
            value: value.to_owned(),
        };
        let mut operations = vec![set(KEY_TOOL, self.tool.restored().token()), set(KEY_INK, self.ink.token()), set(KEY_INK_HIGHLIGHTER, self.ink_highlighter.token())];
        if let Some(colour) = self.custom_ink {
            operations.push(set(KEY_CUSTOM_INK, &colour.canonical_text()));
        }
        let family = self.thickness;
        operations.extend([
            set(KEY_STROKE, family.stroke.token()),
            set(KEY_HIGHLIGHTER, family.highlighter.token()),
            set(KEY_TEXT, family.text.token()),
            set(KEY_STEP, family.step.token()),
            set(KEY_DONE, self.done.token()),
            set(KEY_INTRODUCED, if self.introduced { "true" } else { "false" }),
        ]);
        operations
    }
}

/// Read the editor's state at `path`. A missing file holds nothing; one that
/// cannot be read or decoded holds nothing too, said once. Nothing is written.
pub fn load_editor_state(path: Option<&Path>) -> EditorState {
    let read = match path.map(read_settings_bytes) {
        Some(Ok(Some(bytes))) => EditorState::from_bytes(&bytes),
        Some(Err(_)) => None,
        Some(Ok(None)) | None => return EditorState::default(),
    };
    read.unwrap_or_else(|| {
        eprintln!("hexway: Hexsnap's state.ini could not be read; the editor starts as new");
        EditorState::default()
    })
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{
        EditorChange, EditorDone, EditorInk, EditorState, EditorThickness, EditorTool, FamilyThickness, HIGHLIGHTER_INKS, HighlighterInk,
        INKS, THICKNESSES, TOOLS, load_editor_state,
    };
    use crate::config::HexColour;
    use crate::config::hexsnap::state::{StateChange, StateNotSaved, load_state, save_editor_state, save_state};
    use crate::config::hexsnap::tokens::{CaptureKind, CaptureMode};
    use crate::config::scratch::ScratchDirectory;
    use std::fs::OpenOptions;
    use std::os::windows::fs::OpenOptionsExt;

    fn busy() -> EditorState {
        EditorState {
            tool: EditorTool::Arrow,
            ink: EditorInk::Custom,
            ink_highlighter: HighlighterInk::Pink,
            custom_ink: HexColour::parse("#12ab9F"),
            thickness: FamilyThickness {
                stroke: EditorThickness::Thick,
                highlighter: EditorThickness::Thin,
                text: EditorThickness::Thick,
                step: EditorThickness::Thin,
            },
            done: EditorDone::Both,
            introduced: true,
        }
    }

    #[test]
    fn a_new_editor_state_is_select_orange_medium_replace_and_not_introduced() {
        let state = EditorState::default();
        assert_eq!((state.tool, state.ink, state.custom_ink, state.done, state.introduced), (EditorTool::Select, EditorInk::Orange, None, EditorDone::Replace, false));
        let medium = EditorThickness::Medium;
        assert_eq!(state.thickness, FamilyThickness { stroke: medium, highlighter: medium, text: medium, step: medium });
        assert_eq!(state.ink_highlighter, HighlighterInk::Yellow);
    }

    #[test]
    fn the_token_lists_are_the_decided_words_in_order() {
        let words = |tokens: Vec<&'static str>| tokens.join(" ");
        assert_eq!(
            words(TOOLS.iter().map(|row| row.1).collect()),
            "select pen highlighter arrow rectangle ellipse text step hide crop"
        );
        assert_eq!(words(INKS.iter().map(|row| row.1).collect()), "orange red yellow green blue white black custom");
        assert_eq!(words(HIGHLIGHTER_INKS.iter().map(|row| row.1).collect()), "yellow green pink orange blue");
        assert_eq!(words(THICKNESSES.iter().map(|row| row.1).collect()), "thin medium thick");
        for (tool, token) in TOOLS {
            assert_eq!(tool.token(), token);
        }
        for (ink, token) in INKS {
            assert_eq!(ink.token(), token);
        }
        for (ink, token) in HIGHLIGHTER_INKS {
            assert_eq!(ink.token(), token);
        }
    }

    #[test]
    fn the_highlighter_ink_is_its_own_key_and_a_bad_value_is_yellow_alone() {
        let scratch = ScratchDirectory::new("hexsnap_editor_highlighter_ink");
        let path = scratch.path.join("state.ini");
        save_editor_state(&path, EditorChange::Remember(busy())).expect("saved");
        assert!(std::fs::read_to_string(&path).unwrap().contains("ink_highlighter = pink\r\n"));
        let blue = scratch.write("blue.ini", b"[editor]\nink = red\nink_highlighter = BLUE\n");
        let read = load_editor_state(Some(&blue));
        assert_eq!((read.ink, read.ink_highlighter), (EditorInk::Red, HighlighterInk::Blue));
        for bad in ["black", "custom", "red", "mauve", ""] {
            let file = scratch.write("bad.ini", format!("[editor]\nink = red\nink_highlighter = {bad}\n").as_bytes());
            let read = load_editor_state(Some(&file));
            assert_eq!((read.ink, read.ink_highlighter), (EditorInk::Red, HighlighterInk::Yellow), "{bad}");
        }
    }

    #[test]
    fn a_close_with_the_custom_ink_unresolved_writes_orange() {
        let scratch = ScratchDirectory::new("hexsnap_editor_unresolved_custom");
        let path = scratch.path.join("state.ini");
        let closing = EditorState { custom_ink: None, ..busy() };
        let saved = save_editor_state(&path, EditorChange::Remember(closing)).expect("saved");
        assert_eq!((saved.ink, saved.custom_ink), (EditorInk::Orange, None));
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains("ink = orange\r\n") && !text.contains("ink = custom"), "{text:?}");
        assert_eq!(load_editor_state(Some(&path)).ink, EditorInk::Orange);
    }

    #[test]
    fn a_saved_state_reads_back_and_keeps_the_state_section_and_the_person_s_lines() {
        let scratch = ScratchDirectory::new("hexsnap_editor_round_trip");
        let path = scratch.path.join("Hexsnap").join("state.ini");
        let saved = save_editor_state(&path, EditorChange::Remember(busy())).expect("saved");
        assert_eq!(saved, busy());
        assert_eq!(load_editor_state(Some(&path)), busy());
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains("[editor]\r\ntool = arrow\r\nink = custom\r\nink_highlighter = pink\r\ncustom_ink = #12AB9F\r\nthickness_stroke = thick\r\n"), "{text:?}");
        assert!(text.ends_with("done = both\r\nintroduced = true\r\n"), "{text:?}");

        let mine = scratch.write("mine.ini", b"; mine\r\n[state]\r\nmode = window\r\nnote = x\r\n[editor]\r\nsize = big\r\n[other]\r\na = 1\r\n");
        save_editor_state(&mine, EditorChange::Remember(busy())).expect("saved");
        let kept = std::fs::read_to_string(&mine).unwrap();
        for line in ["; mine\r\n", "mode = window\r\n", "note = x\r\n", "size = big\r\n", "[other]\r\na = 1\r\n"] {
            assert!(kept.contains(line), "{line:?} in {kept:?}");
        }
        assert_eq!(load_editor_state(Some(&mine)), busy());
        assert_eq!(load_state(Some(&mine)).mode, CaptureMode::Window);
    }

    #[test]
    fn each_value_that_does_not_read_is_its_default_alone() {
        let scratch = ScratchDirectory::new("hexsnap_editor_bad_values");
        let text = b"[editor]\ntool = lasso\nink = BLUE\ncustom_ink = nope\nthickness_stroke = huge\nthickness_highlighter = THICK\n\
                     thickness_text =\nthickness_step = thin\ndone = Both\nintroduced = maybe\n";
        let odd = scratch.write("odd.ini", text);
        let read = load_editor_state(Some(&odd));
        let defaults = EditorState::default();
        assert_eq!((read.tool, read.ink, read.custom_ink, read.done, read.introduced), (defaults.tool, EditorInk::Blue, None, EditorDone::Both, false));
        assert_eq!(read.thickness, FamilyThickness { stroke: EditorThickness::Medium, highlighter: EditorThickness::Thick, text: EditorThickness::Medium, step: EditorThickness::Thin });
        let lone = scratch.write("lone.ini", b"[editor]\nink = custom\ndone = Both\n");
        let lone = load_editor_state(Some(&lone));
        assert_eq!((lone.ink, lone.done), (EditorInk::Orange, EditorDone::Both), "custom without a colour reads orange");
    }

    #[test]
    fn crop_and_hide_load_and_save_as_select() {
        let scratch = ScratchDirectory::new("hexsnap_editor_tools");
        for token in ["crop", "HIDE"] {
            let file = scratch.write("tool.ini", format!("[editor]\ntool = {token}\n").as_bytes());
            assert_eq!(load_editor_state(Some(&file)).tool, EditorTool::Select, "{token}");
        }
        let path = scratch.path.join("saved.ini");
        for tool in [EditorTool::Crop, EditorTool::Hide] {
            let saved = save_editor_state(&path, EditorChange::Remember(EditorState { tool, ..busy() })).expect("saved");
            assert_eq!(saved.tool, EditorTool::Select);
            assert!(std::fs::read_to_string(&path).unwrap().contains("tool = select\r\n"));
        }
        for (tool, token) in TOOLS {
            let file = scratch.write("each.ini", format!("[editor]\ntool = {token}\n").as_bytes());
            assert_eq!((tool.token(), load_editor_state(Some(&file)).tool), (token, tool.restored()));
        }
    }

    #[test]
    fn nothing_is_written_at_load_and_a_1_1_file_loads_defaults_and_keeps_its_sections() {
        let scratch = ScratchDirectory::new("hexsnap_editor_old_file");
        let old = b"; mine\r\n[state]\r\nkind = video\r\nmode = text\r\nloupe = true\r\nnote = x\r\n";
        let path = scratch.write("state.ini", old);
        assert_eq!(load_editor_state(Some(&path)), EditorState::default());
        assert_eq!(std::fs::read(&path).unwrap(), old, "load writes nothing");
        let absent = scratch.path.join("absent.ini");
        assert_eq!(load_editor_state(Some(&absent)), EditorState::default());
        assert!(!absent.exists());
        assert_eq!(load_editor_state(None), EditorState::default());

        save_editor_state(&path, EditorChange::Introduced).expect("saved");
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.starts_with("; mine\r\n[state]\r\nkind = video\r\nmode = text\r\nloupe = true\r\nnote = x\r\n"), "{text:?}");
        assert!(load_editor_state(Some(&path)).introduced);
    }

    #[test]
    fn the_capture_state_saves_keep_the_editor_section() {
        let scratch = ScratchDirectory::new("hexsnap_editor_kept_by_state");
        let path = scratch.path.join("state.ini");
        save_editor_state(&path, EditorChange::Remember(busy())).expect("saved");
        let state = save_state(&path, StateChange::Kind(CaptureKind::Video)).expect("saved");
        assert_eq!(state.kind, CaptureKind::Video);
        assert_eq!(load_editor_state(Some(&path)), busy());
    }

    #[test]
    fn a_close_keeps_a_stored_custom_ink_and_a_shown_line() {
        let scratch = ScratchDirectory::new("hexsnap_editor_remember");
        let path = scratch.path.join("state.ini");
        save_editor_state(&path, EditorChange::Remember(busy())).expect("saved");
        let closing = EditorState { ink: EditorInk::Red, custom_ink: None, introduced: false, ..busy() };
        let saved = save_editor_state(&path, EditorChange::Remember(closing)).expect("saved");
        assert_eq!((saved.ink, saved.custom_ink, saved.introduced), (EditorInk::Red, busy().custom_ink, true));
        assert_eq!(load_editor_state(Some(&path)), saved);
    }

    #[test]
    fn an_unreadable_file_is_read_as_new_and_never_saved_over() {
        let scratch = ScratchDirectory::new("hexsnap_editor_unreadable");
        let old = b"[editor]\r\nink = red\r\n";
        let path = scratch.write("state.ini", old);
        let holder = OpenOptions::new().read(true).share_mode(0).open(&path).expect("the file opens");
        assert_eq!(load_editor_state(Some(&path)), EditorState::default());
        let refused = save_editor_state(&path, EditorChange::Remember(busy()));
        assert!(matches!(refused, Err(StateNotSaved::Unreadable(_))), "{refused:?}");
        drop(holder);
        assert_eq!(std::fs::read(&path).unwrap(), old);
        assert_eq!(load_editor_state(Some(&path)).ink, EditorInk::Red);
    }
}
