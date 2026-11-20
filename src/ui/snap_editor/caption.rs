//! The title bar: the family icon, the product's name and the still's size,
//! then Undo and Redo as text actions beside the three caption buttons. An
//! action with no step to walk is dimmed and takes no pointer; one with a step
//! names it ("Undo: arrow"). Close turns the critical colour under the
//! pointer, as every Windows close does, and an inactive window dims its words
//! and glyphs.

// -- Crate Imports --
use super::EditorView;
use super::layout::caption_cells;
use super::target::{CaptionPart, EditorTarget};
use crate::config::BarStyle;
use crate::locale::{Catalog, TemplateKey, TextKey};
use crate::render::theme::Palette;
use crate::render::{Error as RenderError, Fill, GlyphFinish, LogicalRect, RenderContext, Shape, TextAlignment, TextStyle};
use crate::screen_tools::{EditLabel, MarkTag};
use crate::ui::controls::{CaptionButtonState, CaptionGlyph, draw_caption_button};
use crate::ui::copy::{
    EDITOR_CAPTION, EDITOR_EDIT_ARROW, EDITOR_EDIT_CROP, EDITOR_EDIT_DELETE, EDITOR_EDIT_ELLIPSE, EDITOR_EDIT_HIDE,
    EDITOR_EDIT_HIGHLIGHTER, EDITOR_EDIT_MOVE, EDITOR_EDIT_PEN, EDITOR_EDIT_RECTANGLE, EDITOR_EDIT_RESIZE, EDITOR_EDIT_STEP,
    EDITOR_EDIT_STYLE, EDITOR_EDIT_TEXT, EDITOR_EDIT_TEXT_EDIT, EDITOR_REDO, EDITOR_REDO_STEP, EDITOR_UNDO, EDITOR_UNDO_STEP,
};
use crate::ui::glyphs::glyph_set::CAPTURE;

/// The icon's place and side, and the room before the words.
const ICON_LEFT: f32 = 16.0;
const ICON_SIDE: f32 = 20.0;
const WORDS_LEFT: f32 = 46.0;
/// An action's height, the room either side of its word, the gap between
/// the two and the gap before the caption buttons.
const ACTION_HEIGHT: f32 = 24.0;
const ACTION_PADDING: f32 = 6.0;
const ACTION_GAP: f32 = 10.0;
const BUTTONS_GAP: f32 = 18.0;

/// What a step is called: the mark a tool added, or the edit made.
fn step_word(label: EditLabel) -> TextKey {
    match label {
        EditLabel::Added(tag) => match tag {
            MarkTag::Pen => EDITOR_EDIT_PEN,
            MarkTag::Highlighter => EDITOR_EDIT_HIGHLIGHTER,
            MarkTag::Arrow => EDITOR_EDIT_ARROW,
            MarkTag::Rectangle => EDITOR_EDIT_RECTANGLE,
            MarkTag::Ellipse => EDITOR_EDIT_ELLIPSE,
            MarkTag::Text => EDITOR_EDIT_TEXT,
            MarkTag::Step => EDITOR_EDIT_STEP,
            MarkTag::Solid | MarkTag::Mosaic => EDITOR_EDIT_HIDE,
        },
        EditLabel::Moved => EDITOR_EDIT_MOVE,
        EditLabel::Resized => EDITOR_EDIT_RESIZE,
        EditLabel::Restyled => EDITOR_EDIT_STYLE,
        EditLabel::TextEdited => EDITOR_EDIT_TEXT_EDIT,
        EditLabel::Deleted => EDITOR_EDIT_DELETE,
        EditLabel::Cropped => EDITOR_EDIT_CROP,
    }
}

/// What an action says: its plain word with no step, else the step named.
fn action_word(catalog: &Catalog, (plain, named): (TextKey, TemplateKey<1>), step: Option<EditLabel>) -> String {
    match step {
        Some(label) => catalog.fill(named, [catalog.text(step_word(label))]),
        None => catalog.text(plain).to_owned(),
    }
}

impl EditorView {
    /// Draw the title bar in `title`, recording what answers.
    pub(super) fn draw_caption(
        &mut self,
        context: &mut RenderContext<'_>,
        (palette, style, catalog): (&Palette, BarStyle, &Catalog),
        title: LogicalRect,
    ) -> Result<(), RenderError> {
        let ink = if self.active { palette.text_secondary } else { palette.text_tertiary };
        let middle = (title.top + title.bottom) / 2.0;
        let icon = LogicalRect { left: ICON_LEFT, top: middle - ICON_SIDE / 2.0, right: ICON_LEFT + ICON_SIDE, bottom: middle + ICON_SIDE / 2.0 };
        context.stroke_glyph(&CAPTURE, icon, palette.accent, GlyphFinish::Round)?;
        let (width, height) = (self.still.0.to_string(), self.still.1.to_string());
        let name = catalog.fill(EDITOR_CAPTION, [&width, &height]);
        let name_box = LogicalRect { left: WORDS_LEFT, right: title.right / 2.0, ..title };
        context.draw_text(&name, TextStyle::Caption, name_box, ink, TextAlignment::Leading)?;
        let cells = caption_cells(title.right);
        let mut right = cells[0].left - BUTTONS_GAP;
        for (target, step, words) in [
            (EditorTarget::Redo, self.redo, (EDITOR_REDO, EDITOR_REDO_STEP)),
            (EditorTarget::Undo, self.undo, (EDITOR_UNDO, EDITOR_UNDO_STEP)),
        ] {
            let word = action_word(catalog, words, step);
            let action = self.draw_action(context, (palette, style), (target, &word, step.is_some()), (right, middle))?;
            right = action.left - ACTION_GAP;
        }
        for (cell, part) in cells.into_iter().zip([CaptionPart::Minimize, CaptionPart::Maximize, CaptionPart::Close]) {
            let glyph = match part {
                CaptionPart::Minimize => CaptionGlyph::Minimize,
                CaptionPart::Maximize => CaptionGlyph::Maximize { maximized: self.maximized },
                CaptionPart::Close => CaptionGlyph::Close,
            };
            let target = EditorTarget::Caption(part);
            let (hovered, pressed) = self.is_hot(target);
            draw_caption_button(context, palette, cell, glyph, CaptionButtonState { hovered, pressed, active: self.active })?;
            self.hits.push((cell, target));
        }
        Ok(())
    }

    /// One text action ending at `right`: its plate under the pointer, its
    /// word dimmed when it has no step. Its box comes back.
    fn draw_action(
        &mut self,
        context: &mut RenderContext<'_>,
        (palette, style): (&Palette, BarStyle),
        (target, word, enabled): (EditorTarget, &str, bool),
        (right, middle): (f32, f32),
    ) -> Result<LogicalRect, RenderError> {
        let width = context.measure_text(word, TextStyle::Caption).width.ceil() + ACTION_PADDING * 2.0;
        let action = LogicalRect { left: right - width, top: middle - ACTION_HEIGHT / 2.0, right, bottom: middle + ACTION_HEIGHT / 2.0 };
        let (hovered, pressed) = self.is_hot(target);
        let lit = enabled && (hovered || pressed);
        if lit {
            let plate = match style {
                BarStyle::Premium => Shape::RoundedRect { bounds: action, radius: 4.0 },
                BarStyle::Console => Shape::Rect(action),
            };
            context.fill_shape(&plate, Fill::Solid(palette.surface_control))?;
        }
        let ink = match (enabled, lit, self.active) {
            (false, _, _) => palette.text_disabled,
            (true, true, _) => palette.text_primary,
            (true, false, true) => palette.text_secondary,
            (true, false, false) => palette.text_tertiary,
        };
        context.draw_text(word, TextStyle::Caption, action, ink, TextAlignment::Center)?;
        if enabled {
            self.hits.push((action, target));
        }
        Ok(action)
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{action_word, step_word};
    use crate::locale::Catalog;
    use crate::screen_tools::{EditLabel, MarkTag};
    use crate::ui::copy::{EDITOR_REDO, EDITOR_REDO_STEP, EDITOR_UNDO, EDITOR_UNDO_STEP};

    const LABELS: [EditLabel; 14] = [
        EditLabel::Added(MarkTag::Pen),
        EditLabel::Added(MarkTag::Highlighter),
        EditLabel::Added(MarkTag::Arrow),
        EditLabel::Added(MarkTag::Rectangle),
        EditLabel::Added(MarkTag::Ellipse),
        EditLabel::Added(MarkTag::Text),
        EditLabel::Added(MarkTag::Step),
        EditLabel::Added(MarkTag::Solid),
        EditLabel::Moved,
        EditLabel::Resized,
        EditLabel::Restyled,
        EditLabel::TextEdited,
        EditLabel::Deleted,
        EditLabel::Cropped,
    ];

    #[test]
    fn undo_names_the_step_and_a_hidden_region_of_either_kind_is_a_hide() {
        let english = Catalog::english();
        let undo = |label| action_word(english, (EDITOR_UNDO, EDITOR_UNDO_STEP), label);
        assert_eq!(undo(None), "Undo");
        assert_eq!(undo(Some(EditLabel::Added(MarkTag::Arrow))), "Undo: arrow");
        assert_eq!(undo(Some(EditLabel::Added(MarkTag::Solid))), "Undo: hide");
        assert_eq!(undo(Some(EditLabel::Added(MarkTag::Mosaic))), "Undo: hide");
        assert_eq!(undo(Some(EditLabel::Moved)), "Undo: move");
        assert_eq!(undo(Some(EditLabel::Resized)), "Undo: resize");
        assert_eq!(undo(Some(EditLabel::Restyled)), "Undo: style");
        assert_eq!(undo(Some(EditLabel::Deleted)), "Undo: delete");
        assert_eq!(action_word(english, (EDITOR_REDO, EDITOR_REDO_STEP), Some(EditLabel::Moved)), "Redo: move");
        assert_eq!(action_word(english, (EDITOR_REDO, EDITOR_REDO_STEP), None), "Redo");
    }

    #[test]
    fn every_step_has_a_name_in_both_languages() {
        let french = Catalog::bundled("fr").expect("bundled");
        for label in LABELS {
            for catalog in [Catalog::english(), french] {
                let word = catalog.text(step_word(label));
                assert!(!word.is_empty() && !word.contains("editor_edit"), "{label:?}: {word:?}");
            }
        }
        assert_eq!(action_word(french, (EDITOR_UNDO, EDITOR_UNDO_STEP), Some(EditLabel::Added(MarkTag::Arrow))), "Annuler\u{a0}: fl\u{e8}che");
    }
}
