//! The title bar: the family icon, the product's name and the still's size,
//! then Undo and Redo as text actions beside the three caption buttons. An
//! action with no step to walk is dimmed and takes no pointer. Close turns the
//! critical colour under the pointer, as every Windows close does, and an
//! inactive window dims its words and glyphs.

// -- Crate Imports --
use super::EditorView;
use super::layout::caption_cells;
use super::target::{CaptionPart, EditorTarget};
use crate::config::BarStyle;
use crate::locale::{Catalog, TextKey};
use crate::render::theme::Palette;
use crate::render::{Error as RenderError, Fill, GlyphFinish, LogicalRect, RenderContext, Shape, TextAlignment, TextStyle};
use crate::ui::controls::{CaptionButtonState, CaptionGlyph, draw_caption_button};
use crate::ui::copy::{EDITOR_CAPTION, EDITOR_REDO, EDITOR_UNDO};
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

impl EditorView {
    /// Whether Undo and Redo have a step to walk.
    #[expect(dead_code, reason = "no document walks its steps in an editor window yet")]
    pub fn set_steps(&mut self, undo: bool, redo: bool) {
        (self.can_undo, self.can_redo) = (undo, redo);
    }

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
        for (target, key, enabled) in [
            (EditorTarget::Redo, EDITOR_REDO, self.can_redo),
            (EditorTarget::Undo, EDITOR_UNDO, self.can_undo),
        ] {
            let action = self.draw_action(context, (palette, style, catalog), (target, key, enabled), (right, middle))?;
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
        (palette, style, catalog): (&Palette, BarStyle, &Catalog),
        (target, key, enabled): (EditorTarget, TextKey, bool),
        (right, middle): (f32, f32),
    ) -> Result<LogicalRect, RenderError> {
        let word = catalog.text(key);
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
