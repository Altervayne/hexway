//! Drawing the panel: the chrome, the head with its field, buttons and
//! filters, the lines under it, then the list and the preview side by side, or the
//! sheet that stands in their place.

// -- Crate Imports --
use super::lines::FILTERS;
use super::pointer::{FIELD_LEAD, Target};
use super::{BoardPanel, BoardPhase};
use crate::config::BarStyle;
use crate::render::theme::Palette;
use crate::render::{
    Error as RenderError, Fill, LayerKey, LayerPainter, LayerScene, LogicalPoint, LogicalRect, RenderContext, Shape, TextAlignment, TextStyle,
};
use crate::ui::controls::{FieldLayout, FieldLook, centred_box, control_plate, draw_text_field};
use crate::ui::copy::BOARD_SEARCH;
use crate::ui::glyphs::board_glyphs::{EYE, EYE_OFF};
use crate::ui::glyphs::glyph_edit::MORE;
use crate::ui::glyphs::glyph_set::SEARCH;
use crate::ui::glyphs::status_glyphs::{PAUSE, PLAY};
use crate::ui::status::glyph_finish;

/// How far before the placeholder the caret of an empty field stands.
const CARET_ASIDE: f32 = 3.0;

/// Draws one frame of the panel.
pub struct BoardPainter<'a> {
    panel: &'a BoardPanel,
    palette: &'a Palette,
}

/// Where a part is drawn and with what.
#[derive(Clone, Copy)]
pub(super) struct Scene<'a> {
    pub(super) palette: &'a Palette,
    /// What stands on a plate is drawn with these.
    pub(super) lit: &'a Palette,
    pub(super) origin: LogicalPoint,
}

impl Scene<'_> {
    /// `place`, in the panel's own DIPs, in the window's.
    pub(super) fn at(&self, place: LogicalRect) -> LogicalRect {
        LogicalRect {
            left: place.left + self.origin.x,
            top: place.top + self.origin.y,
            right: place.right + self.origin.x,
            bottom: place.bottom + self.origin.y,
        }
    }
}

impl BoardPanel {
    /// The painter for a frame of the panel in `palette`.
    pub fn painter<'a>(&'a self, palette: &'a Palette) -> BoardPainter<'a> {
        BoardPainter { panel: self, palette: self.frame.ground_palette(palette) }
    }

    fn draw(&self, context: &mut RenderContext<'_>, palette: &Palette) -> Result<(), RenderError> {
        let panel = self.frame.panel_rect(self.size);
        let scene = Scene { palette, lit: self.frame.plate_palette(palette, true), origin: self.origin() };
        self.frame.draw_under(context, palette, self.style, panel)?;
        if self.phase == BoardPhase::Welcome {
            self.draw_welcome(context, scene)?;
            self.draw_toasts(context, scene)?;
        } else {
            self.draw_head(context, scene)?;
            self.draw_head_lines(context, scene)?;
            self.draw_body(context, scene)?;
            self.draw_toasts(context, scene)?;
            self.draw_over_all(context, scene)?;
        }
        self.frame.draw_over(context, palette, self.style, panel)
    }

    fn draw_body(&self, context: &mut RenderContext<'_>, scene: Scene<'_>) -> Result<(), RenderError> {
        if self.lines.is_empty() {
            return if self.phase == BoardPhase::Waiting && !self.is_late() { Ok(()) } else { self.draw_nothing(context, scene) };
        }
        let (_, line) = self.layout().list();
        self.draw_list(context, scene)?;
        context.fill_rect(scene.at(line), scene.palette.stroke_subtle)?;
        self.draw_pane(context, scene)
    }

    /// The search field with its glyph and caret, and the filters under it.
    fn draw_head(&self, context: &mut RenderContext<'_>, scene: Scene<'_>) -> Result<(), RenderError> {
        let Scene { palette, .. } = scene;
        let bounds = scene.at(self.layout().field());
        let look = FieldLook {
            text: "",
            placeholder: self.catalog.text(BOARD_SEARCH),
            editing: Some(&self.query),
            refused: false,
            disabled: false,
            lead: FIELD_LEAD,
            scroll: self.field_drawn.borrow().as_ref().map_or(0.0, FieldLayout::shift),
        };
        let shown = draw_text_field(context, scene.lit, self.style, bounds, &look)?;
        let glyph = LogicalRect { left: bounds.left + 10.0, right: bounds.left + 26.0, ..centred_box(bounds, 16.0) };
        context.stroke_glyph(&SEARCH, glyph, scene.lit.text_secondary, glyph_finish(self.style))?;
        if let Some(shown) = shown {
            // An empty field's stands before its placeholder, not on it.
            let aside = if self.query.is_empty() { CARET_ASIDE } else { 0.0 };
            let caret = LogicalRect { left: shown.caret.left - aside, right: shown.caret.right - aside, ..shown.caret };
            context.fill_rect(caret, palette.accent)?;
            self.field_drawn.replace(Some(shown.layout));
        }
        self.draw_head_icons(context, scene)?;
        self.draw_filters(context, scene)?;
        context.fill_rect(scene.at(self.layout().head_line()), palette.stroke_subtle)
    }

    fn draw_filters(&self, context: &mut RenderContext<'_>, scene: Scene<'_>) -> Result<(), RenderError> {
        let Scene { palette, .. } = scene;
        let (track, cells) = self.layout().filters(&self.fitted.filters);
        let shape = |bounds, radius| match self.style {
            BarStyle::Premium => Shape::RoundedRect { bounds, radius },
            BarStyle::Console => Shape::Rect(bounds),
        };
        context.fill_shape(&shape(scene.at(track), 6.0), Fill::Solid(palette.surface_control))?;
        context.outline_shape(&shape(scene.at(track), 6.0), palette.stroke_subtle)?;
        for (cell, (filter, name)) in cells.into_iter().zip(FILTERS) {
            let (cell, chosen) = (scene.at(cell), filter == self.filter);
            let hovered = self.hovered == Some(Target::Filter(filter));
            if chosen {
                context.fill_shape(&shape(cell, 4.0), Fill::Solid(palette.surface_pressed))?;
            } else if hovered {
                context.fill_shape(&shape(cell, 4.0), Fill::Solid(palette.plate_hover))?;
            }
            let ink = if chosen || hovered { scene.lit.text_primary } else { scene.lit.text_secondary };
            context.draw_text(self.catalog.text(name), TextStyle::Caption, cell, ink, TextAlignment::Center)?;
            if chosen {
                let mark = LogicalRect { left: cell.left + 6.0, right: cell.right - 6.0, top: cell.bottom - 2.0, ..cell };
                context.fill_rect(mark, palette.accent)?;
            }
        }
        Ok(())
    }

    /// The pause, the previews and the menu, at the field's right. The first
    /// two are lit while they are on.
    fn draw_head_icons(&self, context: &mut RenderContext<'_>, scene: Scene<'_>) -> Result<(), RenderError> {
        let paused = self.notes.paused.is_some();
        let icons = [
            (if paused { &PLAY } else { &PAUSE }, Target::Pause, paused, self.notes.off),
            (if self.hidden { &EYE_OFF } else { &EYE }, Target::Eye, self.hidden, false),
            (&MORE, Target::More, false, false),
        ];
        for ((glyph, target, on, off), place) in icons.into_iter().zip(self.layout().head_icons()) {
            let (place, hovered) = (scene.at(place), self.hovered == Some(target) && !off);
            let (plate, ink) = match () {
                () if off => (None, scene.palette.text_disabled),
                () if on => (Some(scene.palette.accent_wash), scene.palette.written.accent),
                () if hovered => (Some(scene.palette.surface_pressed), scene.lit.text_primary),
                () => (None, scene.palette.text_secondary),
            };
            if let Some(plate) = plate {
                context.fill_shape(&control_plate(self.style, place, 6.0), Fill::Solid(plate))?;
            }
            context.stroke_glyph(glyph, centred_box(place, 16.0), ink, glyph_finish(self.style))?;
        }
        Ok(())
    }
}

impl LayerPainter for BoardPainter<'_> {
    fn paint_base(&mut self, context: &mut RenderContext<'_>) -> Result<(), RenderError> {
        self.panel.draw(context, self.palette)
    }

    fn scene(&mut self) -> LayerScene {
        LayerScene::default()
    }

    fn paint_layer(&mut self, _key: LayerKey, _context: &mut RenderContext<'_>) -> Result<(), RenderError> {
        Ok(())
    }
}
