//! The keyboard in a Hexsnap editor, as the window hands it over: a letter
//! arms its tool, Ctrl+Z, Ctrl+Y and Ctrl+Shift+Z walk the undo, Delete and
//! the arrows edit the selection, Ctrl+A selects every mark with Select
//! armed, and Ctrl+Enter is Done. Over a recording the player's keys come
//! first (`video::keys`). Tab walks a ring over the rail's cells and
//! then the strip's, in the order they are drawn, and Enter acts on the cell
//! it rests on, or with none applies the crop when Crop is armed, else opens a
//! lone selected text mark. Nothing acts while a menu is open or a drag is
//! going, which only Esc ends. A key makes an effect (an edit of the document, an outcome
//! for the window) and never touches the document itself.

// -- Crate Imports --
use super::EditorView;
use super::edit::Edit;
use super::target::{EditorOutcome, EditorTarget};
use super::tip::tool_key;
use crate::config::{BarStyle, EditorTool};
use crate::render::theme::Palette;
use crate::render::{Error as RenderError, LogicalRect, RenderContext};
use crate::screen_tools::{Document, StillRect};
use crate::ui::controls::draw_focus_ring;

/// The ten tools, in the rail's order.
const TOOLS: [EditorTool; 10] = [
    EditorTool::Select,
    EditorTool::Pen,
    EditorTool::Highlighter,
    EditorTool::Arrow,
    EditorTool::Rectangle,
    EditorTool::Ellipse,
    EditorTool::Text,
    EditorTool::Step,
    EditorTool::Hide,
    EditorTool::Crop,
];
/// How far an arrow key moves the selection, in still pixels, and with Shift.
const NUDGE: f32 = 1.0;
const NUDGE_BIG: f32 = 10.0;
/// The corner of a cell's focus ring.
const FOCUS_RADIUS: f32 = 6.0;

/// A key a Hexsnap editor acts on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EditorKey {
    /// A letter typed, which names a tool whatever its case.
    Letter(char),
    Undo,
    Redo,
    Delete,
    SelectAll,
    /// An arrow: -1, 0 or 1 across and down, with Shift for the long step;
    /// `held` when it is the keyboard's repeat of the arrow held down.
    Nudge { across: i8, down: i8, big: bool, held: bool },
    Tab { back: bool },
    Enter,
    /// Ctrl+Enter.
    Done,
    /// Space, Home and End, which a recording's player answers.
    Space,
    /// Space coming up, which plays or pauses a recording unless a drag
    /// panned while it was held.
    SpaceUp,
    Home,
    End,
    /// A character typed fresh, ahead of its `Letter` or `Space`: a held key's
    /// repeats come without it.
    Typing,
}

/// What a key asks of the window.
#[derive(Debug, Default, PartialEq)]
pub struct KeyEffect {
    /// The view changed and draws again.
    pub redraw: bool,
    pub edit: Option<Edit>,
    /// The edit replaces the document's last step, which was the same held
    /// nudge, so a held arrow is one step.
    pub amend: bool,
    pub outcome: EditorOutcome,
}

/// The tool a letter arms.
fn tool_of(letter: char) -> Option<EditorTool> {
    let letter = letter.to_ascii_uppercase();
    TOOLS.into_iter().find(|tool| tool_key(*tool) == letter)
}

/// Whether a strip cell is one the ring rests on.
fn in_strip(target: EditorTarget) -> bool {
    matches!(
        target,
        EditorTarget::Ink(_)
            | EditorTarget::Thickness(_)
            | EditorTarget::Block(_)
            | EditorTarget::Line
            | EditorTarget::Plate
            | EditorTarget::Style(_)
            | EditorTarget::Apply
            | EditorTarget::Cancel
            | EditorTarget::Copy
            | EditorTarget::SaveAs
            | EditorTarget::Done
            | EditorTarget::DoneMenu
    )
}

/// The cells Tab walks among `hits`, as the last frame drew them: the rail's
/// tools top to bottom, then the strip's parts left to right and its actions.
pub(super) fn ring(hits: &[(LogicalRect, EditorTarget)]) -> Vec<EditorTarget> {
    let rail = hits.iter().map(|(_, target)| *target).filter(|target| matches!(target, EditorTarget::Tool(_)));
    let strip = hits.iter().map(|(_, target)| *target).filter(|target| in_strip(*target));
    rail.chain(strip).collect()
}

impl EditorView {
    /// The cell the ring rests on, when the last frame drew it.
    pub fn focused(&self) -> Option<EditorTarget> {
        self.focus.filter(|focus| self.hits.iter().any(|(_, target)| target == focus))
    }

    /// Tab moves the ring on, or back; from nowhere it takes the first cell,
    /// or the last going back. Whether it moved.
    fn cycle_focus(&mut self, back: bool) -> bool {
        let cells = ring(&self.hits);
        let Some(last) = cells.len().checked_sub(1) else {
            return false;
        };
        let at = self.focused().and_then(|focus| cells.iter().position(|cell| *cell == focus));
        let next = match (at, back) {
            (None, false) => 0,
            (None, true) => last,
            (Some(place), false) => (place + 1) % cells.len(),
            (Some(place), true) => (place + last) % cells.len(),
        };
        self.focus = Some(cells[next]);
        true
    }

    /// The arrow came up: the next nudge is a step of its own.
    pub fn end_nudge(&mut self) {
        self.nudged = None;
    }

    /// The selection's move by `(across, down)` cut so its marks stay on the
    /// still; a mark already outside is only kept from going further out.
    fn kept_on_still(&self, document: &Document, (across, down): (f32, f32)) -> (f32, f32) {
        let bounds: Vec<StillRect> = self.selection.iter().filter_map(|id| document.mark(*id)).map(|mark| mark.bounds()).collect();
        let (width, height) = (self.still.0 as f32, self.still.1 as f32);
        let reach = |lows: f32, highs: f32, size: f32, by: f32| match by < 0.0 {
            true => by.max((-lows).min(0.0)),
            false => by.min((size - highs).max(0.0)),
        };
        let left = bounds.iter().map(|rect| rect.left).fold(f32::INFINITY, f32::min);
        let right = bounds.iter().map(|rect| rect.right).fold(f32::NEG_INFINITY, f32::max);
        let top = bounds.iter().map(|rect| rect.top).fold(f32::INFINITY, f32::min);
        let bottom = bounds.iter().map(|rect| rect.bottom).fold(f32::NEG_INFINITY, f32::max);
        if bounds.is_empty() { (0.0, 0.0) } else { (reach(left, right, width, across), reach(top, bottom, height, down)) }
    }

    /// A key while Done's menu is open: Down, Up and Tab walk its choices,
    /// Enter picks the one the ring rests on.
    fn menu_key(&mut self, key: EditorKey) -> KeyEffect {
        let mut effect = KeyEffect::default();
        let step = match key {
            EditorKey::Nudge { down, .. } if down != 0 => i32::from(down),
            EditorKey::Tab { back } => if back { -1 } else { 1 },
            EditorKey::Enter => {
                if let Some(choice @ EditorTarget::DoneChoice(_)) = self.focused() {
                    effect.outcome = self.activate(choice);
                    self.focus = Some(EditorTarget::DoneMenu);
                    effect.redraw = true;
                }
                return effect;
            }
            _ => return effect,
        };
        let choices: Vec<EditorTarget> = self.hits.iter().map(|(_, target)| *target).filter(|target| matches!(target, EditorTarget::DoneChoice(_))).collect();
        let at = self.focused().and_then(|focus| choices.iter().position(|choice| *choice == focus));
        let next = match at {
            Some(place) => (place as i32 + step).rem_euclid(choices.len() as i32) as usize,
            None if step < 0 => choices.len().saturating_sub(1),
            None => 0,
        };
        effect.redraw = choices.get(next).is_some_and(|choice| self.focus.replace(*choice) != Some(*choice));
        effect
    }

    /// `key` is pressed. Nothing acts while the zoom menu or the custom ink's
    /// popup (which takes its own keys) is open or a drag is going, and while
    /// Done's menu is open only its own keys do.
    pub fn key(&mut self, key: EditorKey, document: &Document) -> KeyEffect {
        let mut effect = KeyEffect::default();
        if self.zoom_menu_open || self.ink_popup.is_some() || self.holds_mark() || self.holds_drag() {
            return effect;
        }
        if self.menu_open {
            return self.menu_key(key);
        }
        if !matches!(key, EditorKey::Nudge { .. }) {
            self.nudged = None;
        }
        if let Some(effect) = self.video_key(key, document) {
            return effect;
        }
        let chosen = || (!self.selection.is_empty()).then(|| self.selection.clone());
        match key {
            EditorKey::Letter(letter) => {
                let owed = self.owes_crop();
                effect.redraw = tool_of(letter).is_some_and(|tool| self.arm(tool));
                if owed && self.tool != EditorTool::Crop {
                    effect.outcome = EditorOutcome::Apply;
                }
            }
            EditorKey::Undo if self.undo.is_some() => effect.outcome = EditorOutcome::Undo,
            EditorKey::Redo if self.redo.is_some() => effect.outcome = EditorOutcome::Redo,
            EditorKey::Undo | EditorKey::Redo => {}
            EditorKey::Delete => effect.edit = chosen().map(Edit::Delete),
            EditorKey::SelectAll => effect.redraw = self.select_all(document),
            EditorKey::Nudge { across, down, big, held } => {
                let step = if big { NUDGE_BIG } else { NUDGE };
                let by = self.kept_on_still(document, (f32::from(across) * step, f32::from(down) * step));
                let joined = self.nudged.take().filter(|(ids, _)| held && *ids == self.selection);
                if let Some(ids) = chosen().filter(|_| by != (0.0, 0.0)) {
                    effect.amend = joined.is_some();
                    let total = joined.map_or(by, |(_, total)| (total.0 + by.0, total.1 + by.1));
                    self.nudged = Some((ids.clone(), total));
                    effect.edit = Some(Edit::Move { ids, by: total });
                } else {
                    self.nudged = joined;
                }
            }
            EditorKey::Tab { back } => effect.redraw = self.cycle_focus(back),
            EditorKey::Enter => {
                if let Some(target) = self.focused() {
                    effect.outcome = self.activate(target);
                    effect.redraw = true;
                    if self.menu_open {
                        self.focus = Some(EditorTarget::DoneChoice(self.done_choice()));
                    }
                } else if self.tool == EditorTool::Crop {
                    effect.outcome = EditorOutcome::Apply;
                } else {
                    effect.redraw = self.reopen_selected(document);
                }
            }
            EditorKey::Done => effect.outcome = EditorOutcome::Done(self.done_choice()),
            // Only a recording's player answers these.
            EditorKey::Space | EditorKey::SpaceUp | EditorKey::Home | EditorKey::End | EditorKey::Typing => {}
        }
        effect
    }

    /// Draw the ring round the cell the keyboard rests on; the HEX field
    /// shows its own focus. A cell the frame did not draw loses it.
    pub(super) fn draw_focus(&mut self, context: &mut RenderContext<'_>, (palette, style): (&Palette, BarStyle)) -> Result<(), RenderError> {
        if self.focused().is_none() {
            self.focus = None;
        }
        let bounds = self.focused().filter(|focus| *focus != EditorTarget::InkHex).and_then(|focus| self.hits.iter().rev().find(|(_, target)| *target == focus));
        bounds.map_or(Ok(()), |(bounds, _)| draw_focus_ring(context, palette, style, *bounds, FOCUS_RADIUS))
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{EditorKey, KeyEffect, ring, tool_of};
    use crate::config::{EditorDone, EditorState, EditorTool};
    use crate::render::{LogicalRect, RenderDevice};
    use crate::screen_tools::{Document, EditLabel, MarkKind, Pixel, StillPoint, StillRect};
    use crate::ui::snap_editor::edit::Edit;
    use crate::ui::snap_editor::{CaptionPart, EditorOutcome, EditorTarget, EditorView};

    const INK: Pixel = Pixel { red: 1, green: 2, blue: 3 };

    fn view() -> EditorView {
        EditorView::restored(&EditorState::default(), (400, 300), 96, true)
    }

    fn cell(left: f32) -> LogicalRect {
        LogicalRect { left, top: 0.0, right: left + 10.0, bottom: 10.0 }
    }

    /// What the last frame drew, in the order the frame draws it: the caption,
    /// the strip's parts and actions, the rail, then the status bar.
    fn drawn() -> Vec<(LogicalRect, EditorTarget)> {
        let mut hits = vec![
            (cell(0.0), EditorTarget::Redo),
            (cell(0.0), EditorTarget::Undo),
            (cell(0.0), EditorTarget::Caption(CaptionPart::Close)),
            (cell(0.0), EditorTarget::Ink(0)),
            (cell(0.0), EditorTarget::Ink(1)),
            (cell(0.0), EditorTarget::Thickness(0)),
            (cell(0.0), EditorTarget::Line),
            (cell(0.0), EditorTarget::Copy),
            (cell(0.0), EditorTarget::SaveAs),
            (cell(0.0), EditorTarget::Done),
            (cell(0.0), EditorTarget::DoneMenu),
        ];
        let tools = [EditorTool::Select, EditorTool::Pen, EditorTool::Highlighter, EditorTool::Arrow];
        hits.extend(tools.map(|tool| (cell(0.0), EditorTarget::Tool(tool))));
        hits.extend([(cell(0.0), EditorTarget::ZoomIn), (cell(0.0), EditorTarget::ZoomFit)]);
        hits
    }

    fn document() -> Document {
        let mut document = Document::new(400, 300).expect("a document");
        let bounds = StillRect { left: 10.0, top: 10.0, right: 50.0, bottom: 40.0 };
        document.add(MarkKind::Rectangle { bounds }, INK, 4.0).expect("a rectangle");
        document.add(MarkKind::Step { centre: StillPoint { x: 100.0, y: 100.0 } }, INK, 10.0).expect("a step");
        document
    }

    #[test]
    fn the_ring_walks_the_rail_then_the_strip_and_leaves_the_caption_and_the_status_bar_out() {
        use EditorTarget::{Copy, Done, DoneMenu, Ink, Line, SaveAs, Thickness, Tool};
        let cells = ring(&drawn());
        let tools = [EditorTool::Select, EditorTool::Pen, EditorTool::Highlighter, EditorTool::Arrow].map(Tool);
        assert_eq!(cells[..4], tools, "the rail, top to bottom");
        assert_eq!(cells[4..], [Ink(0), Ink(1), Thickness(0), Line, Copy, SaveAs, Done, DoneMenu], "the strip, left to right");
    }

    #[test]
    fn tab_moves_round_the_ring_and_back_and_wraps_and_a_cell_not_drawn_any_more_starts_again() {
        let mut view = view();
        let document = document();
        view.hits = drawn();
        let last = EditorTarget::DoneMenu;
        view.key(EditorKey::Tab { back: true }, &document);
        assert_eq!(view.focused(), Some(last), "Shift+Tab from nowhere takes the last");
        assert!(view.key(EditorKey::Tab { back: false }, &document).redraw);
        assert_eq!(view.focused(), Some(EditorTarget::Tool(EditorTool::Select)), "wrapped to the first");
        view.key(EditorKey::Tab { back: false }, &document);
        assert_eq!(view.focused(), Some(EditorTarget::Tool(EditorTool::Pen)));
        view.key(EditorKey::Tab { back: true }, &document);
        view.key(EditorKey::Tab { back: true }, &document);
        assert_eq!(view.focused(), Some(last), "back past the first wraps to the last");
        view.hits.retain(|(_, target)| *target != last);
        assert_eq!(view.focused(), None, "a cell the frame did not draw has no ring");
        view.key(EditorKey::Tab { back: false }, &document);
        assert_eq!(view.focused(), Some(EditorTarget::Tool(EditorTool::Select)));
        view.hits.clear();
        assert!(!view.key(EditorKey::Tab { back: false }, &document).redraw, "no cells, nowhere to go");
    }

    #[test]
    fn a_letter_arms_its_tool_in_either_case_and_a_press_of_any_other_does_nothing() {
        let mut view = view();
        let document = document();
        for (letter, tool) in [('v', EditorTool::Select), ('P', EditorTool::Pen), ('h', EditorTool::Highlighter), ('A', EditorTool::Arrow), ('r', EditorTool::Rectangle),
            ('O', EditorTool::Ellipse), ('t', EditorTool::Text), ('N', EditorTool::Step), ('x', EditorTool::Hide), ('C', EditorTool::Crop)] {
            assert_eq!(tool_of(letter), Some(tool));
            view.key(EditorKey::Letter(letter), &document);
            assert_eq!(view.tool, tool);
        }
        assert!(!view.key(EditorKey::Letter('C'), &document).redraw, "already armed");
        assert!(!view.key(EditorKey::Letter('q'), &document).redraw && view.tool == EditorTool::Crop);
        assert_eq!(tool_of('1'), None);
    }

    #[test]
    fn arming_a_drawing_tool_drops_the_selection_and_select_keeps_it() {
        let mut view = view();
        let document = document();
        view.select_all(&document);
        view.key(EditorKey::Letter('v'), &document);
        assert_eq!(view.selection().len(), 2);
        assert!(view.key(EditorKey::Letter('p'), &document).redraw);
        assert!(view.selection().is_empty());
    }

    #[test]
    fn undo_and_redo_ask_only_when_there_is_a_step_and_ctrl_enter_is_done() {
        let mut view = view();
        let mut document = document();
        assert_eq!(view.key(EditorKey::Undo, &document), KeyEffect::default(), "nothing followed yet");
        view.follow(&document);
        assert_eq!(view.key(EditorKey::Undo, &document).outcome, EditorOutcome::Undo);
        assert_eq!(view.key(EditorKey::Redo, &document).outcome, EditorOutcome::Nothing, "nothing to redo");
        document.undo();
        view.follow(&document);
        assert_eq!(view.key(EditorKey::Redo, &document).outcome, EditorOutcome::Redo);
        assert_eq!(view.key(EditorKey::Done, &document).outcome, EditorOutcome::Done(EditorDone::Replace));
        assert_eq!(view.undo, Some(EditLabel::Added(crate::screen_tools::MarkTag::Rectangle)));
    }

    #[test]
    fn delete_and_the_arrows_edit_the_selection_by_one_and_by_ten_with_shift_and_do_nothing_without_one() {
        let mut view = view();
        let document = document();
        assert_eq!(view.key(EditorKey::Delete, &document), KeyEffect::default());
        assert_eq!(view.key(EditorKey::Nudge { across: 1, down: 0, big: false, held: false }, &document).edit, None);
        view.select_all(&document);
        let ids: Vec<_> = view.selection().to_vec();
        assert_eq!(view.key(EditorKey::Delete, &document).edit, Some(Edit::Delete(ids.clone())));
        let by = |across, down, big| view.clone().key(EditorKey::Nudge { across, down, big, held: false }, &document).edit;
        assert_eq!(by(1, 0, false), Some(Edit::Move { ids: ids.clone(), by: (1.0, 0.0) }));
        assert_eq!(by(-1, 0, true), Some(Edit::Move { ids: ids.clone(), by: (-10.0, 0.0) }));
        assert_eq!(by(0, -1, false), Some(Edit::Move { ids: ids.clone(), by: (0.0, -1.0) }));
        assert_eq!(by(0, 1, true), Some(Edit::Move { ids, by: (0.0, 10.0) }));
    }

    #[test]
    fn a_held_arrow_is_one_undo_step_and_a_new_press_a_key_up_or_another_edit_starts_the_next() {
        let mut view = view();
        let mut document = document();
        view.select_all(&document);
        let first = view.selection()[0];
        let nudge = |held| EditorKey::Nudge { across: 1, down: 0, big: false, held };
        let left = |document: &Document| document.mark(first).expect("kept").frame().left;
        let device = RenderDevice::new().expect("a render device");
        let measure = device.text_core().measure_context();
        view.press_key(&mut document, &measure, nudge(false));
        for _ in 0..4 {
            view.press_key(&mut document, &measure, nudge(true));
        }
        assert_eq!(left(&document), 15.0);
        assert_eq!(view.undo, Some(EditLabel::Moved));
        view.end_nudge();
        view.press_key(&mut document, &measure, nudge(true));
        assert_eq!(left(&document), 16.0);
        view.press_key(&mut document, &measure, nudge(false));
        view.press_key(&mut document, &measure, nudge(true));
        assert_eq!(left(&document), 18.0);
        document.undo();
        assert_eq!(left(&document), 16.0, "the new press was a step of its own");
        document.undo();
        assert_eq!(left(&document), 15.0, "a key up ended the first");
        document.undo();
        assert_eq!(left(&document), 10.0, "the first held arrow was one step");
        assert!(document.undo(), "and only the marks' own steps are left");
        assert_eq!(document.marks().len(), 1);
    }

    #[test]
    fn a_nudge_stops_at_the_still_s_edge_and_a_mark_already_off_it_only_comes_back() {
        let mut view = view();
        let mut document = document();
        view.select_all(&document);
        let by = |view: &mut EditorView, document: &Document, across, big| view.key(EditorKey::Nudge { across, down: 0, big, held: false }, document).edit;
        assert_eq!(by(&mut view, &document, -1, true),Some(Edit::Move { ids: view.selection().to_vec(), by: (-10.0, 0.0) }), "10 to the edge");
        let device = RenderDevice::new().expect("a render device");
        let measure = device.text_core().measure_context();
        view.press_key(&mut document, &measure, EditorKey::Nudge { across: -1, down: 0, big: true, held: false });
        assert_eq!(by(&mut view, &document, -1, false), None, "the rectangle sits on the edge");
        assert!(document.mark(view.selection()[0]).expect("kept").bounds().left >= 0.0);
        view.press_key(&mut document, &measure, EditorKey::Nudge { across: 1, down: 0, big: true, held: false });
        let right = |document: &Document| document.marks().iter().map(|mark| mark.bounds().right).fold(0.0, f32::max);
        for _ in 0..50 {
            view.press_key(&mut document, &measure, EditorKey::Nudge { across: 1, down: 0, big: true, held: false });
        }
        assert_eq!(right(&document), 400.0, "the farthest mark stops on the right edge");
    }

    #[test]
    fn done_s_menu_opened_by_key_is_walked_by_arrows_and_tab_and_enter_picks() {
        let mut view = view();
        let document = document();
        view.hits = vec![
            (cell(0.0), EditorTarget::DoneMenu),
            (cell(0.0), EditorTarget::DoneChoice(EditorDone::Replace)),
            (cell(0.0), EditorTarget::DoneChoice(EditorDone::Both)),
        ];
        view.focus = Some(EditorTarget::DoneMenu);
        assert!(view.key(EditorKey::Enter, &document).redraw && view.menu_open);
        assert_eq!(view.focus, Some(EditorTarget::DoneChoice(EditorDone::Replace)), "the remembered choice");
        let down = EditorKey::Nudge { across: 0, down: 1, big: false, held: false };
        view.key(down, &document);
        assert_eq!(view.focused(), Some(EditorTarget::DoneChoice(EditorDone::Both)));
        view.key(EditorKey::Tab { back: false }, &document);
        assert_eq!(view.focused(), Some(EditorTarget::DoneChoice(EditorDone::Replace)), "wrapped");
        view.key(EditorKey::Nudge { across: 0, down: -1, big: false, held: false }, &document);
        assert_eq!(view.focused(), Some(EditorTarget::DoneChoice(EditorDone::Both)));
        assert_eq!(view.key(EditorKey::Delete, &document), KeyEffect::default(), "no other key acts");
        let picked = view.key(EditorKey::Enter, &document);
        assert_eq!(picked.outcome, EditorOutcome::Done(EditorDone::Both));
        assert!(!view.menu_open && view.focus == Some(EditorTarget::DoneMenu));
        view.menu_open = true;
        view.focus = Some(EditorTarget::DoneChoice(EditorDone::Both));
        assert!(view.escape() && !view.menu_open);
        assert_eq!(view.focus, Some(EditorTarget::DoneMenu), "Esc closes the menu and the ring goes back to its button");
    }

    #[test]
    fn a_cell_the_frame_did_not_draw_loses_the_ring() {
        use crate::config::BarStyle;
        use crate::render::RenderDevice;
        use crate::render::theme::Palette;
        let device = RenderDevice::new().expect("a render device");
        let mut view = view();
        view.hits = drawn();
        view.focus = Some(EditorTarget::Copy);
        let draw = |view: &mut EditorView| device.draw_pixels(60, 96, |context| view.draw_focus(context, (&Palette::CORRIDOR, BarStyle::Premium))).expect("drawn");
        draw(&mut view);
        assert_eq!(view.focus, Some(EditorTarget::Copy));
        view.hits.retain(|(_, target)| *target != EditorTarget::Copy);
        draw(&mut view);
        assert_eq!(view.focus, None);
    }

    #[test]
    fn select_all_needs_the_select_tool() {
        let mut view = view();
        let document = document();
        view.tool = EditorTool::Pen;
        assert!(!view.key(EditorKey::SelectAll, &document).redraw && view.selection().is_empty());
        view.tool = EditorTool::Select;
        assert!(view.key(EditorKey::SelectAll, &document).redraw && view.selection().len() == 2);
    }

    #[test]
    fn enter_acts_on_the_cell_the_ring_rests_on_and_on_nothing_else() {
        let mut view = view();
        let document = document();
        view.hits = drawn();
        assert_eq!(view.key(EditorKey::Enter, &document), KeyEffect::default(), "no ring, no action");
        while view.focused() != Some(EditorTarget::Tool(EditorTool::Arrow)) {
            view.key(EditorKey::Tab { back: false }, &document);
        }
        assert!(view.key(EditorKey::Enter, &document).redraw);
        assert_eq!(view.tool, EditorTool::Arrow);
        while view.focused() != Some(EditorTarget::Done) {
            view.key(EditorKey::Tab { back: false }, &document);
        }
        assert_eq!(view.key(EditorKey::Enter, &document).outcome, EditorOutcome::Done(EditorDone::Replace));
    }

    #[test]
    fn no_key_acts_while_a_menu_is_open_a_mark_is_being_drawn_or_a_drag_is_going() {
        let mut view = view();
        let document = document();
        view.select_all(&document);
        view.menu_open = true;
        assert_eq!(view.key(EditorKey::Delete, &document), KeyEffect::default());
        assert_eq!(view.key(EditorKey::Letter('p'), &document), KeyEffect::default());
        view.menu_open = false;
        view.zoom_menu_open = true;
        assert_eq!(view.key(EditorKey::Delete, &document), KeyEffect::default());
        view.zoom_menu_open = false;
        view.drag = Some(crate::ui::snap_editor::select::Drag::Move { from: StillPoint { x: 0.0, y: 0.0 }, by: (0.0, 0.0), collapse: None });
        assert_eq!(view.key(EditorKey::Delete, &document), KeyEffect::default());
        assert_eq!(view.tool, EditorTool::Select);
    }
}
