//! Drawing the property strip: the armed tool's parts on the left, each
//! placed by `strip`, and the actions on the right (`done_button`). An ink is
//! a flat-top hexagon with a 1 device pixel outline so Black and White read
//! on the surface, the chosen one ringed; the sizes, toggles and segments are
//! `strip_cells`'. With Select and no mark to edit the parts are dimmed and
//! take no pointer; with a mark selected they show its own ink and thickness.

// -- Crate Imports --
use super::done_button::ActionBoxes;
use super::strip::{
    HideStyle, NOTE_GLYPH, StripPart, StripWords, is_dimmed, place_strip, strip_parts, style_track,
};
use super::strip_cells::{StripLook, centre_of, hexagon};
use super::target::EditorTarget;
use super::EditorView;
use crate::config::BarStyle;
use crate::locale::Catalog;
use crate::render::theme::Palette;
use crate::render::{Error as RenderError, Fill, LogicalRect, RenderContext, TextAlignment, TextStyle};
use crate::ui::controls::{ButtonKind, ButtonState, centred_box, control_plate, draw_button};
use crate::ui::copy::{
    EDITOR_APPLY, EDITOR_CANCEL, EDITOR_LINE, EDITOR_MOSAIC, EDITOR_NOT_SECURE, EDITOR_PLATE, EDITOR_SIZE, EDITOR_SOLID,
};
use crate::ui::glyphs::editor_glyphs::{LINE, RECTANGLE, WARNING};
use crate::ui::glyphs::glyph_edit::{CHECK, PLUS};

/// What a dimmed part keeps of its colour.
const DIMMED: f32 = 0.45;
/// An ink hexagon's width and height, and its ring's.
const INK_SIZE: (f32, f32) = (20.0, 17.0);
const RING_SIZE: (f32, f32) = (26.0, 23.0);

impl EditorView {
    /// Draw the strip's parts and actions in `strip`; the actions' places
    /// come back for Done's menu.
    pub(super) fn draw_strip(
        &mut self,
        context: &mut RenderContext<'_>,
        (palette, style, catalog): (&Palette, BarStyle, &Catalog),
        strip: LogicalRect,
    ) -> Result<ActionBoxes, RenderError> {
        let words = strip_words(context, catalog);
        let placed = place_strip(strip, &strip_parts(self.strip_shown(), self.hide), &words);
        let dimmed = is_dimmed(self.strip_tool());
        let look = StripLook { palette, style, catalog, alpha: if dimmed { DIMMED } else { 1.0 } };
        if let Some(track) = style_track(&placed) {
            let plate = control_plate(style, track, 6.0);
            context.fill_shape(&plate, Fill::Solid(palette.surface_control))?;
            context.outline_shape(&plate, palette.stroke_subtle)?;
        }
        self.strip_reach = placed.iter().map(|(bounds, _)| bounds.right).fold(0.0, f32::max);
        for (bounds, part) in placed {
            let target = part_target(part).filter(|_| !dimmed);
            let (hovered, pressed) = target.map_or((false, false), |target| self.is_hot(target));
            // The custom cell stays hot while its popup is open.
            let hovered = hovered || target.is_some_and(|target| self.opens_popup(target));
            self.draw_part(context, &look, (bounds, part), (hovered, pressed))?;
            if let Some(target) = target {
                self.hits.push((bounds, target));
            }
        }
        self.draw_actions(context, (palette, style, catalog), strip)
    }

    fn draw_part(
        &self,
        context: &mut RenderContext<'_>,
        look: &StripLook<'_>,
        (bounds, part): (LogicalRect, StripPart),
        (hovered, pressed): (bool, bool),
    ) -> Result<(), RenderError> {
        let (palette, style) = (look.palette, look.style);
        let hot = hovered || pressed;
        let button = ButtonState { hovered, pressed, ..ButtonState::default() };
        match part {
            StripPart::Ink(index) => self.draw_ink(context, look, (bounds, index), hot),
            StripPart::Divider => {
                let scale = context.dpi_scale();
                let x = scale.snap(bounds.left + 6.0);
                let line = LogicalRect { left: x, right: x + scale.device_pixel(), ..bounds };
                context.fill_rect(line, look.fade(super::draw::rule_ink(palette, style)))
            }
            StripPart::Thickness(index) => self.draw_size(context, look, (bounds, index), hot),
            StripPart::Block(index) => self.draw_block(context, look, (bounds, index), hot),
            StripPart::Line => self.draw_toggle(context, look, (bounds, self.line), (&LINE, EDITOR_LINE), hot),
            StripPart::Plate => {
                let plate = self.shown_plate();
                let glyph = if plate { &CHECK } else { &RECTANGLE };
                self.draw_toggle(context, look, (bounds, plate), (glyph, EDITOR_PLATE), hot)
            }
            StripPart::Style(chosen) => {
                let key = if chosen == HideStyle::Solid { EDITOR_SOLID } else { EDITOR_MOSAIC };
                self.draw_segment(context, look, (bounds, key), (self.hide == chosen, hot))
            }
            StripPart::NotSecure => {
                let glyph = LogicalRect { left: bounds.left + 10.0, right: bounds.left + 10.0 + NOTE_GLYPH, ..centred_box(bounds, NOTE_GLYPH) };
                context.stroke_glyph(&WARNING, glyph, palette.text_tertiary, look.finish())?;
                let text = LogicalRect { left: glyph.right + 4.0, ..bounds };
                let words = look.catalog.text(EDITOR_NOT_SECURE);
                context.draw_text(words, TextStyle::Caption, text, palette.text_tertiary, TextAlignment::Leading)
            }
            StripPart::Readout => {
                let (across, down) = self.crop_size();
                let (width, height) = (across.to_string(), down.to_string());
                let text = look.catalog.fill(EDITOR_SIZE, [&width, &height]);
                context.draw_text(&text, TextStyle::Caption, bounds, palette.text_secondary, TextAlignment::Leading)
            }
            StripPart::Apply => {
                draw_button(context, palette, style, bounds, look.catalog.text(EDITOR_APPLY), ButtonKind::Accent, button)
            }
            StripPart::Cancel => {
                draw_button(context, palette, style, bounds, look.catalog.text(EDITOR_CANCEL), ButtonKind::Plain, button)
            }
        }
    }

    fn draw_ink(
        &self,
        context: &mut RenderContext<'_>,
        look: &StripLook<'_>,
        (cell, index): (LogicalRect, usize),
        hot: bool,
    ) -> Result<(), RenderError> {
        let palette = look.palette;
        if hot {
            context.fill_shape(&control_plate(look.style, cell, 6.0), Fill::Solid(look.fade(palette.surface_control)))?;
        }
        let centre = centre_of(cell);
        let shape = hexagon(centre, INK_SIZE);
        let colour = self.ink_colour(index);
        match colour {
            Some(colour) => {
                context.fill_shape(&shape, Fill::Solid(look.fade(colour.to_color())))?;
                context.outline_shape(&shape, look.fade(palette.stroke_strong))?;
            }
            None => {
                context.outline_shape(&shape, look.fade(palette.text_tertiary))?;
                context.stroke_glyph(&PLUS, centred_box(cell, 14.0), look.fade(palette.text_secondary), look.finish())?;
            }
        }
        if self.chosen_ink() == index && colour.is_some() {
            context.stroke_shape(&hexagon(centre, RING_SIZE), 2.0, look.fade(palette.text_primary))?;
        }
        Ok(())
    }
}

/// What a part answers as, or `None` for one that only shows.
fn part_target(part: StripPart) -> Option<EditorTarget> {
    match part {
        StripPart::Ink(index) => Some(EditorTarget::Ink(index)),
        StripPart::Thickness(index) => Some(EditorTarget::Thickness(index)),
        StripPart::Block(index) => Some(EditorTarget::Block(index)),
        StripPart::Line => Some(EditorTarget::Line),
        StripPart::Plate => Some(EditorTarget::Plate),
        StripPart::Style(style) => Some(EditorTarget::Style(style)),
        StripPart::Apply => Some(EditorTarget::Apply),
        StripPart::Cancel => Some(EditorTarget::Cancel),
        StripPart::Divider | StripPart::NotSecure | StripPart::Readout => None,
    }
}

/// The widths of the strip's words in the active language.
fn strip_words(context: &RenderContext<'_>, catalog: &Catalog) -> StripWords {
    let width = |key, style| context.measure_text(catalog.text(key), style).width;
    let readout = catalog.fill(EDITOR_SIZE, ["99999", "99999"]);
    StripWords {
        line: width(EDITOR_LINE, TextStyle::Caption),
        plate: width(EDITOR_PLATE, TextStyle::Caption),
        solid: width(EDITOR_SOLID, TextStyle::Caption),
        mosaic: width(EDITOR_MOSAIC, TextStyle::Caption),
        not_secure: width(EDITOR_NOT_SECURE, TextStyle::Caption),
        readout: context.measure_text(&readout, TextStyle::Caption).width,
        apply: width(EDITOR_APPLY, TextStyle::CaptionStrong),
        cancel: width(EDITOR_CANCEL, TextStyle::Caption),
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{INK_SIZE, RING_SIZE, hexagon, part_target};
    use crate::render::Shape;
    use crate::ui::snap_editor::EditorTarget;
    use crate::ui::snap_editor::strip::{INK_CELL, StripPart};

    #[test]
    fn an_ink_hexagon_is_20_by_17_with_its_ring_at_offset_three_inside_the_28_cell() {
        let Shape::Hexagon { bounds, point_depth, .. } = hexagon((14.0, 14.0), INK_SIZE) else { panic!("a hexagon") };
        assert_eq!((bounds.width(), bounds.height(), point_depth), (20.0, 17.0, 5.0));
        let Shape::Hexagon { bounds: ring, .. } = hexagon((14.0, 14.0), RING_SIZE) else { panic!("a hexagon") };
        assert_eq!((ring.left, ring.right), (1.0, 27.0));
        assert!(ring.right - ring.left <= INK_CELL, "the ring stays in its cell");
    }

    #[test]
    fn only_the_parts_that_act_answer_the_pointer() {
        assert_eq!(part_target(StripPart::Ink(3)), Some(EditorTarget::Ink(3)));
        for part in [StripPart::Divider, StripPart::NotSecure, StripPart::Readout] {
            assert_eq!(part_target(part), None, "{part:?}");
        }
    }
}
