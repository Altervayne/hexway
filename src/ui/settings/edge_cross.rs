//! The edge cross: a small screen plate with the bar drawn on its chosen
//! edge, and the four edges as buttons placed round it, each one word, so the
//! cross keeps its size in every language. An edge that touches another
//! screen draws that screen's side beside the plate.

// -- Crate Imports --
use super::SettingsView;
use super::screen_values::edge_name;
use super::target::Target;
use crate::config::DockEdge;
use crate::render::theme::Palette;
use crate::render::{Error as RenderError, Fill, LogicalRect, RenderContext, TextAlignment, TextStyle};
use crate::config::touching_screen as touching;
use crate::ui::controls::draw_focus_ring;

/// The cross's height, and the least room either side of the plate.
pub(in crate::ui) const CROSS_HEIGHT: f32 = 104.0;
const SIDE_LEAST: f32 = 52.0;
const BUTTON_HEIGHT: f32 = 24.0;
const BUTTON_PADDING: f32 = 8.0;
const PLATE_WIDTH: f32 = 64.0;
const PLATE_TOP: f32 = 32.0;
const PLATE_HEIGHT: f32 = 40.0;
/// Between the plate and a side's button.
const SIDE_GAP: f32 = 4.0;

/// An edge's button width for its word.
fn button_width(measure: &dyn Fn(&str) -> f32, word: &str) -> f32 {
    (measure(word) + BUTTON_PADDING * 2.0).ceil()
}

/// The room either side of the plate: the wider side button, and never
/// less than the cross's own.
fn side_room(left: f32, right: f32) -> f32 {
    (left.max(right) + SIDE_GAP).max(SIDE_LEAST + SIDE_GAP)
}

/// The cross's width for its left and right buttons' widths.
pub(in crate::ui) fn cross_width(measure: &dyn Fn(&str) -> f32, left: &str, right: &str) -> f32 {
    side_room(button_width(measure, left), button_width(measure, right)) * 2.0 + PLATE_WIDTH
}

impl SettingsView {
    /// The selected screen's edge cross in `bounds`.
    pub(in crate::ui) fn draw_edge_cross(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        bounds: LogicalRect,
        disabled: bool,
    ) -> Result<(), RenderError> {
        let screen = self.selected_screen();
        let Some(line) = self.model.screens.get(screen) else {
            return Ok(());
        };
        let chosen = line.bar.edge;
        let boxes: Vec<_> = self.model.screens.iter().map(|line| line.bounds).collect();
        let catalog = self.catalog;
        let measure = |text: &str| context.measure_text(text, TextStyle::Caption).width;
        let widths = [DockEdge::Top, DockEdge::Bottom, DockEdge::Left, DockEdge::Right]
            .map(|edge| button_width(&measure, catalog.text(edge_name(edge))));
        let side = side_room(widths[2], widths[3]);
        let plate = LogicalRect {
            left: bounds.left + side,
            top: bounds.top + PLATE_TOP,
            right: bounds.left + side + PLATE_WIDTH,
            bottom: bounds.top + PLATE_TOP + PLATE_HEIGHT,
        };
        let scale = context.dpi_scale();
        for edge in [DockEdge::Top, DockEdge::Bottom, DockEdge::Left, DockEdge::Right] {
            if touching(&boxes, screen, edge).is_some() {
                let neighbour = beside(plate, edge, 4.0, scale.device_pixel());
                context.fill_rect(neighbour, palette.text_tertiary)?;
            }
        }
        context.fill_shape(&self.plate(plate, 4.0), Fill::Solid(palette.surface_control))?;
        context.outline_shape(&self.plate(plate, 4.0), palette.stroke_strong)?;
        let rule = beside(plate, chosen, -6.0, 3.0);
        context.fill_shape(&self.plate(rule, 1.0), Fill::Solid(palette.text_secondary))?;
        let edges = [DockEdge::Top, DockEdge::Bottom, DockEdge::Left, DockEdge::Right];
        for (edge, width) in edges.into_iter().zip(widths) {
            let word = catalog.text(edge_name(edge));
            let button = button_box(plate, edge, width);
            let target = Target::Edge(edge);
            let on = edge == chosen;
            let fill = if on {
                palette.surface_pressed
            } else if self.hover == Some(target) && !disabled {
                palette.plate_hover
            } else {
                palette.surface_control
            };
            context.fill_shape(&self.plate(button, 4.0), Fill::Solid(fill))?;
            if on {
                context.outline_shape(&self.plate(button, 4.0), palette.stroke_strong)?;
            }
            let ink = if disabled {
                palette.text_disabled
            } else if on {
                palette.text_primary
            } else {
                palette.text_secondary
            };
            context.draw_text(word, TextStyle::Caption, button, ink, TextAlignment::Center)?;
            if self.shows_focus(target) {
                draw_focus_ring(context, palette, self.style, button, 4.0)?;
            }
            if !disabled {
                self.hits.push((button, target));
            }
        }
        Ok(())
    }
}

/// A strip `thickness` thick along `edge` of `plate`, `gap` outside it, or
/// inside it for a negative gap.
fn beside(plate: LogicalRect, edge: DockEdge, gap: f32, thickness: f32) -> LogicalRect {
    let inset = if gap < 0.0 { -gap - thickness } else { 0.0 };
    match edge {
        DockEdge::Top if gap < 0.0 => LogicalRect {
            top: plate.top + inset,
            bottom: plate.top + inset + thickness,
            left: plate.left + 3.0,
            right: plate.right - 3.0,
        },
        DockEdge::Bottom if gap < 0.0 => LogicalRect {
            top: plate.bottom - inset - thickness,
            bottom: plate.bottom - inset,
            left: plate.left + 3.0,
            right: plate.right - 3.0,
        },
        DockEdge::Left if gap < 0.0 => LogicalRect {
            left: plate.left + inset,
            right: plate.left + inset + thickness,
            top: plate.top + 3.0,
            bottom: plate.bottom - 3.0,
        },
        DockEdge::Right if gap < 0.0 => LogicalRect {
            left: plate.right - inset - thickness,
            right: plate.right - inset,
            top: plate.top + 3.0,
            bottom: plate.bottom - 3.0,
        },
        DockEdge::Top => LogicalRect {
            top: plate.top - gap - thickness,
            bottom: plate.top - gap,
            ..plate
        },
        DockEdge::Bottom => LogicalRect {
            top: plate.bottom + gap,
            bottom: plate.bottom + gap + thickness,
            ..plate
        },
        DockEdge::Left => LogicalRect {
            left: plate.left - gap - thickness,
            right: plate.left - gap,
            ..plate
        },
        DockEdge::Right => LogicalRect {
            left: plate.right + gap,
            right: plate.right + gap + thickness,
            ..plate
        },
    }
}

/// An edge's button, `width` wide, placed round `plate`.
fn button_box(plate: LogicalRect, edge: DockEdge, width: f32) -> LogicalRect {
    let center_x = (plate.left + plate.right) / 2.0;
    let center_y = (plate.top + plate.bottom) / 2.0;
    let (left, top) = match edge {
        DockEdge::Top => (center_x - width / 2.0, plate.top - PLATE_TOP),
        DockEdge::Bottom => (
            center_x - width / 2.0,
            plate.top - PLATE_TOP + CROSS_HEIGHT - BUTTON_HEIGHT,
        ),
        DockEdge::Left => (plate.left - SIDE_GAP - width, center_y - BUTTON_HEIGHT / 2.0),
        DockEdge::Right => (plate.right + SIDE_GAP, center_y - BUTTON_HEIGHT / 2.0),
    };
    LogicalRect {
        left: left.round(),
        top: top.round(),
        right: (left + width).round(),
        bottom: (top + BUTTON_HEIGHT).round(),
    }
}
