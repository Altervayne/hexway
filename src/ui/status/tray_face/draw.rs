//! Drawing the hidden icons' face: the chrome, then each line in view: the
//! filter's words or its hint, a section's header, a row of cells (each
//! icon's picture one pixel to one pixel as the bar draws it, a hollow
//! hexagon for one that never read, nothing while its app blinks it, an
//! accent dot while its balloon waits unread), or the words for an empty
//! face; then the foot's rule and its link to the tray's settings.

// -- Crate Imports --
use super::layout::{HEADER, Line, PADDING, cell, foot_link, panel_size, placed, rect};
use super::{Target, TrayPanel, shifted};
use crate::config::BarStyle;
use crate::render::theme::Palette;
use crate::render::{
    Error as RenderError, Fill, LayerKey, LayerPainter, LayerScene, LogicalPoint, LogicalRect, RenderContext, Shape,
    TextAlignment, TextStyle,
};
use crate::ui::bar::{TRAY_ICON, TrayCellShown, draw_tray_picture};
use crate::ui::controls::{PressLook, centred_box, draw_focus_ring, draw_press_plate};
use crate::ui::copy::{
    TRAY_FILTER_HINT, TRAY_HIDDEN_ICONS, TRAY_NO_HIDDEN, TRAY_NO_ICONS, TRAY_NO_MATCH, TRAY_ON_THE_BAR,
    TRAY_SETTINGS_SHORT, console_upper,
};

/// Draws one frame of the face.
pub struct TrayFacePainter<'a> {
    panel: &'a TrayPanel,
    palette: &'a Palette,
}

impl TrayPanel {
    /// The painter for a frame of the face in `palette`.
    pub fn painter<'a>(&'a self, palette: &'a Palette) -> TrayFacePainter<'a> {
        TrayFacePainter { panel: self, palette: self.frame.ground_palette(palette) }
    }

    /// Whether its outline is one glass can be cut to.
    pub(in crate::ui::status) fn takes_glass(&self) -> bool {
        self.style == BarStyle::Premium
    }

    fn draw(&self, context: &mut RenderContext<'_>, palette: &Palette) -> Result<(), RenderError> {
        let lines = self.lines();
        let content = self.content_height();
        let panel = self.frame.panel_rect(panel_size(content));
        let origin = LogicalPoint { x: panel.left, y: panel.top };
        self.frame.draw_under(context, palette, self.style, panel)?;
        let entries = self.entries();
        let focused = entries.get(self.focus).map(|(_, cell)| cell.id).filter(|_| self.focus_shown);
        for (line, top) in placed(&lines, self.first_line, self.most_rows) {
            // The filter and the headers line up with the cells under them.
            let band = shifted(rect(PADDING, top, panel.width() - PADDING * 2.0, HEADER), origin);
            match line {
                Line::Filter => {
                    let (words, ink) = if self.query.is_empty() {
                        (self.catalog.text(TRAY_FILTER_HINT).to_owned(), palette.text_tertiary)
                    } else {
                        (self.query.clone(), palette.text_primary)
                    };
                    context.draw_text(&words, TextStyle::Caption, band, ink, TextAlignment::Leading)?;
                }
                Line::Header { hidden } => {
                    let words = self.catalog.text(if hidden { TRAY_HIDDEN_ICONS } else { TRAY_ON_THE_BAR });
                    let words = if self.style == BarStyle::Console { console_upper(words) } else { words.to_owned() };
                    context.draw_text(&words, TextStyle::Label, band, palette.text_secondary, TextAlignment::Leading)?;
                }
                Line::Cells { hidden, first, count } => {
                    let list: Vec<&TrayCellShown> = entries.iter().filter(|(in_hidden, _)| *in_hidden == hidden).map(|(_, cell)| *cell).collect();
                    for slot in 0..count {
                        if let Some(entry) = list.get(first + slot) {
                            let bounds = shifted(cell(slot, top), origin);
                            self.draw_cell(context, palette, entry, bounds, focused == Some(entry.id))?;
                            if hidden {
                                let marker = (first + slot, list.len(), self.drop_at);
                                crate::ui::bar::draw_tray_drop_marker(context, palette, bounds, true, marker)?;
                            }
                        }
                    }
                }
                Line::Empty => {
                    let words = if !self.query.is_empty() {
                        self.catalog.fill(TRAY_NO_MATCH, [&self.query])
                    } else if self.sections {
                        self.catalog.text(TRAY_NO_ICONS).to_owned()
                    } else {
                        self.catalog.text(TRAY_NO_HIDDEN).to_owned()
                    };
                    let words_box = shifted(rect(16.0, top + 12.0, panel.width() - 32.0, 20.0), origin);
                    context.draw_text(&words, TextStyle::Caption, words_box, palette.text_tertiary, TextAlignment::Leading)?;
                }
            }
        }
        self.draw_foot(context, palette, origin, content, panel.width())?;
        self.frame.draw_over(context, palette, self.style, panel)
    }

    fn draw_cell(
        &self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        entry: &TrayCellShown,
        bounds: LogicalRect,
        focused: bool,
    ) -> Result<(), RenderError> {
        let target = Target::Icon(entry.id);
        let look = PressLook {
            hovered: self.hovered == Some(target),
            pressed: self.pressed.is_some_and(|(pressed, _)| pressed == target),
            disabled: false,
        };
        draw_press_plate(context, palette, self.style, bounds, look)?;
        let icon = centred_box(bounds, TRAY_ICON);
        let shown = draw_tray_picture(context, entry, bounds, self.ink, palette.text_tertiary)?;
        if shown && entry.unread {
            let dot = LogicalRect { left: icon.right - 3.0, top: icon.top - 1.0, right: icon.right + 1.0, bottom: icon.top + 3.0 };
            context.fill_shape(&Shape::RoundedRect { bounds: dot, radius: 2.0 }, Fill::Solid(palette.accent))?;
        }
        if focused {
            draw_focus_ring(context, palette, self.style, bounds, 6.0)?;
        }
        Ok(())
    }

    fn draw_foot(
        &self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        origin: LogicalPoint,
        content: f32,
        width: f32,
    ) -> Result<(), RenderError> {
        let pixel = context.dpi_scale().device_pixel();
        let link = shifted(foot_link(content), origin);
        let rule = LogicalRect { left: origin.x, top: link.top - 4.0, right: origin.x + width, bottom: link.top - 4.0 + pixel };
        context.fill_rect(rule, palette.stroke_subtle)?;
        let hovered = self.hovered == Some(Target::Foot);
        let ink = if hovered { palette.accent } else { palette.text_secondary };
        context.draw_text(self.catalog.text(TRAY_SETTINGS_SHORT), TextStyle::Caption, link, ink, TextAlignment::Leading)
    }
}

impl LayerPainter for TrayFacePainter<'_> {
    fn paint_base(&mut self, context: &mut RenderContext<'_>) -> Result<(), RenderError> {
        self.panel.draw(context, self.palette)
    }

    fn scene(&mut self) -> LayerScene {
        LayerScene { layers: Vec::new() }
    }

    fn paint_layer(&mut self, _key: LayerKey, _context: &mut RenderContext<'_>) -> Result<(), RenderError> {
        Ok(())
    }
}
