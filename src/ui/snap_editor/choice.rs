//! What a press and release on a target does to the chrome: arming a tool,
//! choosing an ink or a thickness, flipping a toggle, picking Solid or
//! Mosaic, opening Done's menu and choosing in it. What reaches past the
//! chrome (a caption button, Copy, Save as..., Done, Apply, Cancel, Undo and
//! Redo, Pick from screen, the close band's answers) comes back as an
//! outcome for the window to act on.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::select::Look;
use super::target::{EditorOutcome, EditorTarget};
use super::view::ZoomStop;
use super::EditorView;
use crate::config::{EditorDone, EditorInk, EditorThickness, EditorTool, HighlighterInk};
use crate::render::theme::Rgb8;
use crate::render::theme::ink_colours::{FIXED_INKS, HIGHLIGHTER_INKS};
use crate::screen_tools::Pixel;

const THICKNESSES: [EditorThickness; 3] = [EditorThickness::Thin, EditorThickness::Medium, EditorThickness::Thick];
const INKS: [EditorInk; 8] = [
    EditorInk::Orange,
    EditorInk::Red,
    EditorInk::Yellow,
    EditorInk::Green,
    EditorInk::Blue,
    EditorInk::White,
    EditorInk::Black,
    EditorInk::Custom,
];
const HIGHLIGHTS: [HighlighterInk; 5] =
    [HighlighterInk::Yellow, HighlighterInk::Green, HighlighterInk::Pink, HighlighterInk::Orange, HighlighterInk::Blue];

/// The place of `thickness` among the three.
fn place_of(thickness: EditorThickness) -> usize {
    THICKNESSES.iter().position(|candidate| *candidate == thickness).unwrap_or(1)
}

impl EditorView {
    /// The tool whose parts the strip shows: the armed one, or with Select
    /// armed the family of the mark selected, when it has one.
    pub(super) fn strip_tool(&self) -> EditorTool {
        self.selected_look().map_or(self.tool, |look| look.family)
    }

    /// The look of the selected mark, while Select is armed, or of the text
    /// mark open in the box: the strip shows it instead of the tool's own
    /// choices.
    fn selected_look(&self) -> Option<Look> {
        self.box_look().or_else(|| self.shown_look().filter(|_| self.tool == EditorTool::Select))
    }

    /// The colour of the ink cell at `index` of the tool's row; `None` for
    /// the custom cell before a colour was picked.
    pub(super) fn ink_colour(&self, index: usize) -> Option<Rgb8> {
        if self.strip_tool() == EditorTool::Highlighter {
            return HIGHLIGHTER_INKS.get(index).copied();
        }
        match INKS.get(index)? {
            EditorInk::Custom => self.custom_ink.map(|colour| Rgb8::new(colour.red, colour.green, colour.blue)),
            _ => FIXED_INKS.get(index).copied(),
        }
    }

    /// The place of the ink cell the tool draws with, or the selected mark's;
    /// none of the row's when that mark wears another colour.
    pub(super) fn chosen_ink(&self) -> usize {
        if let Some(look) = self.selected_look() {
            let wears = |colour: Rgb8| (colour.red, colour.green, colour.blue) == (look.ink.red, look.ink.green, look.ink.blue);
            return (0..INKS.len()).find(|index| self.ink_colour(*index).is_some_and(wears)).unwrap_or(usize::MAX);
        }
        if self.tool == EditorTool::Highlighter {
            return HIGHLIGHTS.iter().position(|ink| *ink == self.highlighter_ink).unwrap_or(0);
        }
        INKS.iter().position(|ink| *ink == self.ink).unwrap_or(0)
    }

    /// The place of the thickness cell the tool draws with, or the selected
    /// mark's.
    pub(super) fn chosen_thickness(&self) -> usize {
        if let Some(look) = self.selected_look() {
            return look.place;
        }
        place_of(match self.tool {
            EditorTool::Highlighter => self.thickness.highlighter,
            EditorTool::Text => self.thickness.text,
            EditorTool::Step => self.thickness.step,
            _ => self.thickness.stroke,
        })
    }

    /// The place of the Mosaic block size.
    pub(super) fn chosen_block(&self) -> usize {
        place_of(self.block)
    }

    /// The pointer went down on `target`: it is held, and a press outside
    /// Done's open menu, the zoom menu or the custom ink's popup closes it
    /// and goes no further. Whether the view changed.
    pub fn press(&mut self, target: Option<EditorTarget>) -> bool {
        (self.focus, self.nudged) = (None, None);
        let in_done = matches!(
            target,
            Some(EditorTarget::DoneChoice(_) | EditorTarget::DoneSaveAs | EditorTarget::DoneMenu | EditorTarget::DoneNote)
        );
        let in_zoom = matches!(target, Some(EditorTarget::ZoomChoice(_) | EditorTarget::ZoomMenu | EditorTarget::ZoomNote));
        let popup = self.press_outside_popup(target);
        let closes = (self.menu_open && !in_done) || (self.zoom_menu_open && !in_zoom) || popup;
        self.menu_open &= in_done;
        self.zoom_menu_open &= in_zoom;
        self.pressed = target.filter(|_| !closes);
        closes || self.pressed.is_some()
    }

    /// The pointer came up over `target`: a click when it is where it went
    /// down. The view takes what concerns it; the rest comes back.
    pub fn release(&mut self, target: Option<EditorTarget>) -> EditorOutcome {
        if let Some(outcome) = self.end_track() {
            self.pressed = None;
            return outcome;
        }
        match self.pressed.take() {
            Some(pressed) if Some(pressed) == target => {
                let outcome = self.activate(pressed);
                self.restyle_box(pressed);
                outcome
            }
            _ => EditorOutcome::Nothing,
        }
    }

    /// Whether a press is held, which a release then settles.
    pub fn holds_press(&self) -> bool {
        self.pressed.is_some()
    }

    /// Whether Esc closed Done's menu or the zoom menu, dropped a mark or a
    /// drag in the making, cleared the range of a recording, left Crop
    /// without applying it, or else cleared the selection: each before the
    /// next, and all before it closes the window.
    pub fn escape(&mut self) -> bool {
        let menu = std::mem::take(&mut self.menu_open);
        if menu && matches!(self.focus, Some(EditorTarget::DoneChoice(_))) {
            self.focus = Some(EditorTarget::DoneMenu);
        }
        let ended = menu
            | std::mem::take(&mut self.zoom_menu_open)
            | self.close_ink_popup()
            | self.gesture.take().is_some()
            | self.drag.take().is_some()
            | self.crop.drop_drag();
        ended || self.escape_range() || self.leave_crop() || !std::mem::take(&mut self.selection).is_empty()
    }

    /// The pointer left the window or lost its capture: nothing is held, no
    /// pan goes on and no mark is in the making or being dragged.
    pub fn let_go(&mut self) -> bool {
        self.hover.take().is_some()
            | self.pressed.take().is_some()
            | self.zoom.end_pan()
            | self.gesture.take().is_some()
            | self.drag.take().is_some()
            | self.crop.drop_drag()
            | self.grip.take().is_some()
            | self.drop_track()
            | self.drop_scrub()
    }

    pub(super) fn activate(&mut self, target: EditorTarget) -> EditorOutcome {
        match target {
            EditorTarget::Caption(part) => return EditorOutcome::Caption(part),
            EditorTarget::Undo => return EditorOutcome::Undo,
            EditorTarget::Redo => return EditorOutcome::Redo,
            EditorTarget::Copy => return EditorOutcome::Copy,
            EditorTarget::SaveAs => return EditorOutcome::SaveAs,
            EditorTarget::Apply => return EditorOutcome::Apply,
            EditorTarget::Cancel => return EditorOutcome::Cancel,
            EditorTarget::Done => return EditorOutcome::Done(self.done_choice()),
            EditorTarget::DoneChoice(choice) => {
                (self.done, self.menu_open) = (choice, false);
                return EditorOutcome::Done(choice);
            }
            EditorTarget::DoneSaveAs => {
                self.menu_open = false;
                return EditorOutcome::SaveAs;
            }
            EditorTarget::Transport(part) => return EditorOutcome::Transport(part),
            EditorTarget::CannotEdit(act) => return EditorOutcome::CannotEdit(act),
            EditorTarget::Export(act) => return self.activate_export(act, Instant::now()),
            EditorTarget::DoneMenu => self.menu_open = !self.menu_open,
            EditorTarget::ZoomOut => self.zoom.step(false),
            EditorTarget::ZoomIn => self.zoom.step(true),
            EditorTarget::ZoomFit => self.zoom.choose(ZoomStop::Fit),
            EditorTarget::ZoomMenu => self.zoom_menu_open = !self.zoom_menu_open,
            EditorTarget::ZoomChoice(stop) => {
                self.zoom.choose(stop);
                self.zoom_menu_open = false;
            }
            EditorTarget::DoneNote | EditorTarget::ZoomNote | EditorTarget::InkPopup | EditorTarget::InkTrack(_) => {}
            // The timeline acts when the pointer goes down and moves, not on a click.
            EditorTarget::Timeline | EditorTarget::Bar | EditorTarget::RangeEnd(_) | EditorTarget::Chip(_) | EditorTarget::ChipEnd(..) => {}
            EditorTarget::InkHex => self.focus = Some(EditorTarget::InkHex),
            EditorTarget::PickInk => return EditorOutcome::PickInk,
            EditorTarget::Band(choice) => return self.answer_band(choice),
            EditorTarget::Tool(tool) => {
                let owed = self.owes_crop();
                self.arm(tool);
                if owed && tool != EditorTool::Crop {
                    return EditorOutcome::Apply;
                }
            }
            EditorTarget::Ink(index) => return self.click_ink(index),
            EditorTarget::Thickness(index) => return self.choose_thickness(index),
            EditorTarget::Block(index) => self.block = THICKNESSES[index.min(2)],
            EditorTarget::Line => self.line = !self.line,
            // A mark open in the box flips its own plate, not the armed one.
            EditorTarget::Plate => self.plate ^= self.box_look().is_none(),
            EditorTarget::Style(style) => self.hide = style,
        }
        EditorOutcome::Nothing
    }

    /// An ink cell was clicked. The armed tool remembers it, but Select, which
    /// has none of its own, does not; with marks selected it comes back as
    /// the ink for them.
    pub(super) fn choose_ink(&mut self, index: usize) -> EditorOutcome {
        let Some(colour) = self.ink_colour(index) else {
            return EditorOutcome::Nothing;
        };
        if self.selected_look().is_none() {
            if self.tool == EditorTool::Highlighter {
                self.highlighter_ink = HIGHLIGHTS.get(index).copied().unwrap_or(self.highlighter_ink);
            } else if let Some(ink) = INKS.get(index) {
                self.ink = *ink;
            }
        }
        match self.selection.is_empty() {
            true => EditorOutcome::Nothing,
            false => EditorOutcome::Ink(Pixel { red: colour.red, green: colour.green, blue: colour.blue }),
        }
    }

    /// A thickness cell was clicked, remembered and handed back like an ink.
    fn choose_thickness(&mut self, index: usize) -> EditorOutcome {
        let chosen = THICKNESSES[index.min(2)];
        let (tool, borrowed) = (self.tool, self.selected_look().is_some());
        let family = &mut self.thickness;
        match (tool, borrowed) {
            (_, true) => {}
            (EditorTool::Highlighter, _) => family.highlighter = chosen,
            (EditorTool::Text, _) => family.text = chosen,
            (EditorTool::Step, _) => family.step = chosen,
            _ => family.stroke = chosen,
        }
        match self.selection.is_empty() {
            true => EditorOutcome::Nothing,
            false => EditorOutcome::Thickness(index.min(2)),
        }
    }

    /// What Done acts on now: its remembered choice when the capture went to
    /// a file, else the clipboard alone, which Replace names.
    pub(super) fn done_choice(&self) -> EditorDone {
        if self.saving { self.done } else { EditorDone::Replace }
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{EditorOutcome, EditorTarget, EditorView};
    use crate::config::{EditorDone, EditorInk, EditorState, EditorThickness, EditorTool, HexColour};
    use crate::screen_tools::MarkId;
    use crate::ui::snap_editor::{CaptionPart, HideStyle};

    fn view(state: EditorState) -> EditorView {
        EditorView::restored(&state, (800, 450), 96, true)
    }

    fn click(view: &mut EditorView, target: EditorTarget) -> EditorOutcome {
        view.press(Some(target));
        view.release(Some(target))
    }

    #[test]
    fn a_click_arms_a_tool_and_a_press_that_leaves_its_target_clicks_nothing() {
        let mut view = view(EditorState::default());
        assert_eq!(click(&mut view, EditorTarget::Tool(EditorTool::Arrow)), EditorOutcome::Nothing);
        assert_eq!(view.tool, EditorTool::Arrow);
        view.press(Some(EditorTarget::Tool(EditorTool::Pen)));
        assert_eq!(view.release(Some(EditorTarget::Tool(EditorTool::Text))), EditorOutcome::Nothing);
        assert_eq!(view.tool, EditorTool::Arrow, "released elsewhere");
    }

    #[test]
    fn the_highlighter_keeps_its_own_ink_and_every_family_its_own_thickness() {
        let mut view = view(EditorState::default());
        click(&mut view, EditorTarget::Tool(EditorTool::Pen));
        click(&mut view, EditorTarget::Ink(1));
        click(&mut view, EditorTarget::Thickness(2));
        click(&mut view, EditorTarget::Tool(EditorTool::Highlighter));
        assert_eq!((view.chosen_ink(), view.chosen_thickness()), (0, 1), "yellow, medium");
        click(&mut view, EditorTarget::Ink(2));
        click(&mut view, EditorTarget::Thickness(0));
        click(&mut view, EditorTarget::Tool(EditorTool::Pen));
        assert_eq!((view.chosen_ink(), view.chosen_thickness()), (1, 2), "red, thick: untouched");
        assert_eq!(view.ink, EditorInk::Red);
        assert_eq!(view.thickness.highlighter, EditorThickness::Thin);
    }

    #[test]
    fn the_custom_cell_selects_only_once_a_colour_was_picked() {
        let mut view = view(EditorState::default());
        click(&mut view, EditorTarget::Ink(7));
        assert_eq!(view.ink, EditorInk::Orange, "empty: nothing to select");
        view.custom_ink = HexColour::parse("#3CC4D8");
        click(&mut view, EditorTarget::Ink(7));
        assert_eq!(view.ink, EditorInk::Custom);
        assert_eq!(view.ink_colour(7).map(|colour| colour.hex_text()), Some("#3CC4D8".to_owned()));
    }

    #[test]
    fn the_toggles_flip_and_the_hide_style_and_block_size_are_chosen() {
        let mut view = view(EditorState::default());
        click(&mut view, EditorTarget::Line);
        click(&mut view, EditorTarget::Plate);
        assert!(view.line && !view.plate, "plate starts on");
        click(&mut view, EditorTarget::Style(HideStyle::Mosaic));
        click(&mut view, EditorTarget::Block(2));
        assert_eq!((view.hide, view.chosen_block()), (HideStyle::Mosaic, 2));
    }

    #[test]
    fn done_acts_on_the_remembered_choice_and_its_menu_remembers_the_one_picked() {
        let mut view = view(EditorState::default());
        assert_eq!(click(&mut view, EditorTarget::Done), EditorOutcome::Done(EditorDone::Replace));
        click(&mut view, EditorTarget::DoneMenu);
        assert!(view.menu_open);
        let chosen = click(&mut view, EditorTarget::DoneChoice(EditorDone::Both));
        assert_eq!(chosen, EditorOutcome::Done(EditorDone::Both));
        assert!(!view.menu_open, "the menu closes on a choice");
        assert_eq!(click(&mut view, EditorTarget::Done), EditorOutcome::Done(EditorDone::Both), "now remembered");
    }

    #[test]
    fn with_saving_off_done_names_the_clipboard_alone_whatever_was_remembered() {
        let remembered = EditorState { done: EditorDone::Both, ..EditorState::default() };
        let mut view = EditorView::restored(&remembered, (800, 450), 96, false);
        assert_eq!(click(&mut view, EditorTarget::Done), EditorOutcome::Done(EditorDone::Replace));
        assert!(!view.is_split(), "one plain button, no menu to open");
    }

    #[test]
    fn a_press_outside_the_open_menu_closes_it_and_goes_no_further_and_escape_closes_it_first() {
        let mut view = view(EditorState::default());
        click(&mut view, EditorTarget::DoneMenu);
        assert!(view.press(Some(EditorTarget::Tool(EditorTool::Pen))), "the menu closed");
        assert_eq!(view.release(Some(EditorTarget::Tool(EditorTool::Pen))), EditorOutcome::Nothing);
        assert_eq!(view.tool, EditorTool::Select, "the press never armed the tool");
        click(&mut view, EditorTarget::DoneMenu);
        assert!(view.escape() && !view.escape(), "the first Esc closes the menu, the next is the window's");
    }

    #[test]
    fn the_zoom_cells_step_the_zoom_and_the_percentage_opens_a_menu_a_choice_a_press_outside_or_escape_closes() {
        use crate::render::LogicalRect;
        use crate::ui::snap_editor::view::ZoomStop;
        let mut view = view(EditorState::default());
        view.zoom.set_canvas(LogicalRect { left: 53.0, top: 85.0, right: 1000.0, bottom: 608.0 });
        assert_eq!(view.zoom.percent(), 100);
        click(&mut view, EditorTarget::ZoomIn);
        assert_eq!(view.zoom.percent(), 200);
        click(&mut view, EditorTarget::ZoomOut);
        click(&mut view, EditorTarget::ZoomOut);
        assert_eq!(view.zoom.percent(), 50);
        click(&mut view, EditorTarget::ZoomFit);
        assert!(view.zoom.is_fit());
        click(&mut view, EditorTarget::ZoomMenu);
        assert!(view.zoom_menu_open);
        assert_eq!(click(&mut view, EditorTarget::ZoomNote), EditorOutcome::Nothing);
        assert!(view.zoom_menu_open, "the plate's own click leaves the menu open");
        click(&mut view, EditorTarget::ZoomChoice(ZoomStop::Percent(25)));
        assert_eq!(view.zoom.percent(), 25);
        assert!(!view.zoom_menu_open, "a choice closes it");
        click(&mut view, EditorTarget::ZoomMenu);
        assert!(view.press(Some(EditorTarget::Tool(EditorTool::Pen))), "a press outside closes it and goes no further");
        assert!(!view.zoom_menu_open);
        click(&mut view, EditorTarget::ZoomMenu);
        assert!(view.escape() && !view.zoom_menu_open && !view.escape());
    }

    #[test]
    fn with_a_mark_selected_the_strip_shows_its_own_ink_and_thickness_and_a_click_hands_back_a_restyle() {
        use crate::render::theme::Rgb8;
        use crate::screen_tools::{Document, MarkKind, Pixel, StillRect};
        use crate::ui::snap_editor::strip::is_dimmed;
        let pixel = |colour: Rgb8| Pixel { red: colour.red, green: colour.green, blue: colour.blue };
        let mut view = view(EditorState::default());
        let (red, blue) = (pixel(view.ink_colour(1).expect("red")), pixel(view.ink_colour(4).expect("blue")));
        let mut document = Document::new(800, 450).expect("a document");
        let bounds = StillRect { left: 10.0, top: 10.0, right: 90.0, bottom: 60.0 };
        let id = document.add(MarkKind::Rectangle { bounds }, red, 8.0).expect("a rectangle");
        assert!(is_dimmed(view.strip_tool()), "Select with nothing selected: the dimmed defaults");
        assert_eq!(click(&mut view, EditorTarget::Ink(4)), EditorOutcome::Nothing, "nothing selected: nothing to restyle");
        view.select_only(id);
        view.follow(&document);
        assert_eq!(view.strip_tool(), EditorTool::Rectangle);
        assert!(!is_dimmed(view.strip_tool()));
        assert_eq!((view.chosen_ink(), view.chosen_thickness()), (1, 2), "the mark's red and its thick");
        view.ink = EditorInk::Green;
        assert_eq!(click(&mut view, EditorTarget::Ink(4)), EditorOutcome::Ink(blue));
        assert_eq!(click(&mut view, EditorTarget::Thickness(0)), EditorOutcome::Thickness(0));
        assert_eq!((view.ink, view.thickness.stroke), (EditorInk::Green, EditorThickness::Medium), "Select remembers none of it");
        view.tool = EditorTool::Pen;
        assert_eq!(click(&mut view, EditorTarget::Ink(2)), EditorOutcome::Ink(pixel(view.ink_colour(2).expect("yellow"))));
        assert_eq!(view.ink, EditorInk::Yellow, "a drawing tool remembers it as well");
        view.select_only(MarkId(99));
        view.tool = EditorTool::Select;
        view.follow(&document);
        assert!(is_dimmed(view.strip_tool()), "the mark is gone");
    }

    #[test]
    fn a_press_puts_the_keyboard_ring_away_and_the_rail_arms_through_the_one_routine() {
        let mut view = view(EditorState::default());
        view.focus = Some(EditorTarget::Copy);
        view.press(None);
        assert_eq!(view.focus, None);
        view.selection = vec![MarkId(1)];
        click(&mut view, EditorTarget::Tool(EditorTool::Pen));
        assert!(view.selection.is_empty(), "arming a drawing tool drops the selection");
    }

    #[test]
    fn caption_buttons_and_the_actions_come_back_for_the_window_to_act_on() {
        let mut view = view(EditorState::default());
        assert_eq!(click(&mut view, EditorTarget::Caption(CaptionPart::Close)), EditorOutcome::Caption(CaptionPart::Close));
        assert_eq!(click(&mut view, EditorTarget::Copy), EditorOutcome::Copy);
        assert_eq!(click(&mut view, EditorTarget::SaveAs), EditorOutcome::SaveAs);
        assert_eq!(click(&mut view, EditorTarget::Undo), EditorOutcome::Undo);
    }
}
