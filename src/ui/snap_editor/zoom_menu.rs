//! The zoom menu: the percentage in the status bar opens it above the bar,
//! its right edge on the zoom cluster's. Fit and the six zooms stand one over
//! the other, the one the view is at checked, and under a rule a note says
//! what 100 percent means on a screen of another scale.

// -- Crate Imports --
use super::EditorView;
use super::draw::rule_ink;
use super::status_bar::ZoomBoxes;
use super::target::EditorTarget;
use super::view::{ZOOM_STOPS, ZoomStop};
use crate::config::BarStyle;
use crate::locale::Catalog;
use crate::render::theme::Palette;
use crate::render::{
    Error as RenderError, Fill, GlyphFinish, LogicalPoint, LogicalRect, RenderContext, Shadow, Shape, TextAlignment, TextStyle,
};
use crate::ui::controls::{control_plate, wrap};
use crate::ui::copy::{EDITOR_FIT, EDITOR_ZOOM_NOTE};
use crate::ui::glyphs::glyph_edit::CHECK;

/// The menu's width, the room round its items, an item's height, the check's
/// column and the room either side of an item.
const WIDTH: f32 = 232.0;
const PADDING: f32 = 4.0;
const ITEM_HEIGHT: f32 = 28.0;
const CHECK_COLUMN: f32 = 16.0;
const CHECK_GLYPH: f32 = 14.0;
const ITEM_SIDE: f32 = 10.0;
/// The room over and under the rule, a line of the note and the room after it.
const RULE_ROOM: f32 = 4.0;
const NOTE_LINE: f32 = 16.0;
const NOTE_AFTER: f32 = 6.0;
/// How far the menu stands over the status bar.
const OFF: f32 = 4.0;

/// The menu's plate, a box for each zoom, the rule and the note.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ZoomMenu {
    pub bounds: LogicalRect,
    pub items: [(LogicalRect, ZoomStop); 7],
    pub rule: LogicalRect,
    pub note: LogicalRect,
}

/// The menu over `status` with its right edge on the zoom cluster's, the
/// note taking `note_lines` lines.
pub fn zoom_menu(status: LogicalRect, boxes: &ZoomBoxes, note_lines: usize) -> ZoomMenu {
    let items_height = ITEM_HEIGHT * ZOOM_STOPS.len() as f32;
    let note_height = NOTE_LINE * note_lines as f32;
    let height = PADDING + items_height + RULE_ROOM + 1.0 + RULE_ROOM + note_height + NOTE_AFTER + PADDING;
    let (right, bottom) = (boxes.into.right, status.top - OFF);
    let bounds = LogicalRect { left: right - WIDTH, top: bottom - height, right, bottom };
    let item = |index: usize| LogicalRect {
        left: bounds.left + PADDING,
        top: bounds.top + PADDING + ITEM_HEIGHT * index as f32,
        right: bounds.right - PADDING,
        bottom: bounds.top + PADDING + ITEM_HEIGHT * (index + 1) as f32,
    };
    let items = std::array::from_fn(|index| (item(index), ZOOM_STOPS[index]));
    let rule_top = bounds.top + PADDING + items_height + RULE_ROOM;
    let (left, right) = (bounds.left + PADDING + ITEM_SIDE, bounds.right - PADDING - ITEM_SIDE);
    let rule = LogicalRect { left, top: rule_top, right, bottom: rule_top + 1.0 };
    let note = LogicalRect { left, top: rule.bottom + RULE_ROOM, right, bottom: rule.bottom + RULE_ROOM + note_height };
    ZoomMenu { bounds, items, rule, note }
}

impl EditorView {
    /// Draw the zoom menu over `status`, when open, recording its choices.
    pub(super) fn draw_zoom_menu(
        &mut self,
        context: &mut RenderContext<'_>,
        (palette, style, catalog): (&Palette, BarStyle, &Catalog),
        (status, boxes): (LogicalRect, &ZoomBoxes),
    ) -> Result<(), RenderError> {
        if !self.zoom_menu_open {
            return Ok(());
        }
        let width = WIDTH - (PADDING + ITEM_SIDE) * 2.0;
        let note = wrap(&|line| context.measure_text(line, TextStyle::Caption).width, catalog.text(EDITOR_ZOOM_NOTE), width);
        let menu = zoom_menu(status, boxes, note.len());
        let plate = match style {
            BarStyle::Premium => Shape::RoundedRect { bounds: menu.bounds, radius: 8.0 },
            BarStyle::Console => Shape::Chamfer { bounds: menu.bounds, cut: 8.0 },
        };
        let shadow = Shadow { offset: LogicalPoint { x: 0.0, y: 4.0 }, blur: 16.0, color: palette.shadow_key };
        context.draw_shadow(&[plate], shadow)?;
        context.fill_shape(&plate, Fill::Solid(palette.surface_raised))?;
        context.outline_shape(&plate, palette.stroke_strong)?;
        // The plate before its choices, so each choice answers over it.
        self.hits.push((menu.bounds, EditorTarget::ZoomNote));
        for (item, stop) in menu.items {
            let target = EditorTarget::ZoomChoice(stop);
            if self.is_hot(target).0 {
                context.fill_shape(&control_plate(style, item, 4.0), Fill::Solid(palette.surface_control))?;
            }
            let middle = (item.top + item.bottom) / 2.0;
            if self.zoom.is_at(stop) {
                let left = item.left + ITEM_SIDE;
                let check = LogicalRect { left, top: middle - CHECK_GLYPH / 2.0, right: left + CHECK_GLYPH, bottom: middle + CHECK_GLYPH / 2.0 };
                context.stroke_glyph(&CHECK, check, palette.accent, GlyphFinish::Round)?;
            }
            let label = match stop {
                ZoomStop::Fit => catalog.text(EDITOR_FIT).to_owned(),
                ZoomStop::Percent(percent) => format!("{percent}%"),
            };
            let text = LogicalRect { left: item.left + ITEM_SIDE + CHECK_COLUMN + 4.0, right: item.right - ITEM_SIDE, ..item };
            context.draw_text(&label, TextStyle::Body, text, palette.text_primary, TextAlignment::Leading)?;
            self.hits.push((item, target));
        }
        let scale = context.dpi_scale();
        let rule = LogicalRect { bottom: scale.snap(menu.rule.top) + scale.device_pixel(), top: scale.snap(menu.rule.top), ..menu.rule };
        context.fill_rect(rule, rule_ink(palette, style))?;
        for (index, line) in note.iter().enumerate() {
            let top = menu.note.top + NOTE_LINE * index as f32;
            let bounds = LogicalRect { top, bottom: top + NOTE_LINE, ..menu.note };
            context.draw_text(line, TextStyle::Caption, bounds, palette.text_tertiary, TextAlignment::Leading)?;
        }
        Ok(())
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{ITEM_HEIGHT, WIDTH, zoom_menu};
    use crate::render::LogicalRect;
    use crate::ui::snap_editor::status_bar::zoom_boxes;
    use crate::ui::snap_editor::view::ZoomStop;

    const STATUS: LogicalRect = LogicalRect { left: 0.0, top: 608.0, right: 1000.0, bottom: 640.0 };

    #[test]
    fn the_menu_stands_over_the_status_bar_on_the_cluster_s_right_edge_with_seven_zooms_in_order() {
        let boxes = zoom_boxes(STATUS, 14.0);
        let menu = zoom_menu(STATUS, &boxes, 3);
        assert_eq!(menu.bounds.right, boxes.into.right);
        assert_eq!(menu.bounds.width(), WIDTH);
        assert_eq!(menu.bounds.bottom, STATUS.top - 4.0);
        assert_eq!(menu.items[0].1, ZoomStop::Fit);
        assert_eq!(menu.items[6].1, ZoomStop::Percent(800));
        assert_eq!(menu.items[1].0.top - menu.items[0].0.top, ITEM_HEIGHT);
        assert!(menu.items[6].0.bottom < menu.rule.top && menu.rule.bottom < menu.note.top);
        assert!(menu.note.bottom < menu.bounds.bottom, "the note stays inside the plate");
    }

    #[test]
    fn a_longer_note_grows_the_menu_upward_and_nothing_else_moves() {
        let boxes = zoom_boxes(STATUS, 14.0);
        let (short, long) = (zoom_menu(STATUS, &boxes, 2), zoom_menu(STATUS, &boxes, 4));
        assert_eq!(long.bounds.top, short.bounds.top - 32.0);
        assert_eq!(long.bounds.bottom, short.bounds.bottom);
        assert_eq!(long.items[0].0.top, short.items[0].0.top - 32.0, "the choices move up with the plate's top");
        assert_eq!(long.note.bottom - long.note.top, short.note.bottom - short.note.top + 32.0);
    }
}
