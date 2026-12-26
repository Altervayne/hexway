//! The tool rail: ten cells of 36 in five groups (Select; Pen and
//! Highlighter; Arrow, Rectangle, Ellipse, Text and Step; Hide; Crop), a
//! hairline between groups. Only the armed tool wears the accent: a wash in
//! Premium, a pressed plate with corner ticks in Console. Over a video the
//! rail keeps Select, Text, Hide and Crop, in the same order.

// -- Crate Imports --
use super::EditorView;
use super::target::EditorTarget;
use super::video::on_video_rail;
use crate::config::{BarStyle, EditorTool};
use crate::render::theme::Palette;
use crate::render::{Error as RenderError, Fill, Glyph, GlyphFinish, LogicalRect, RenderContext};
use crate::ui::controls::{centred_box, control_plate, draw_corner_ticks};
use crate::ui::glyphs::editor_glyphs;

/// A cell's side, the glyph's side, the room round the cells and what a
/// divider takes (4, the hairline, 4).
pub const CELL: f32 = 36.0;
const GLYPH: f32 = 20.0;
const PADDING: f32 = 8.0;
const DIVIDER_ROOM: f32 = 9.0;
const DIVIDER_ABOVE: f32 = 4.0;
const DIVIDER_WIDTH: f32 = 28.0;

/// The tools in their groups.
const GROUPS: [&[EditorTool]; 5] = [
    &[EditorTool::Select],
    &[EditorTool::Pen, EditorTool::Highlighter],
    &[EditorTool::Arrow, EditorTool::Rectangle, EditorTool::Ellipse, EditorTool::Text, EditorTool::Step],
    &[EditorTool::Hide],
    &[EditorTool::Crop],
];

/// The height the cells and their dividers need.
#[cfg(test)]
fn rail_height() -> f32 {
    let cells: usize = GROUPS.iter().map(|group| group.len()).sum();
    PADDING * 2.0 + cells as f32 * CELL + (GROUPS.len() - 1) as f32 * DIVIDER_ROOM
}

/// Each tool's cell in `rail`, and the hairlines between the groups; a
/// video's rail leaves the image-only tools off, with no empty group's
/// hairline.
pub fn rail_cells(rail: LogicalRect, video: bool) -> (Vec<(LogicalRect, EditorTool)>, Vec<LogicalRect>) {
    let left = rail.left + PADDING;
    let mut top = rail.top + PADDING;
    let (mut cells, mut dividers) = (Vec::new(), Vec::new());
    for group in GROUPS {
        let tools: Vec<EditorTool> = group.iter().copied().filter(|tool| !video || on_video_rail(*tool)).collect();
        if tools.is_empty() {
            continue;
        }
        if !cells.is_empty() {
            let line = (rail.left + rail.right - DIVIDER_WIDTH) / 2.0;
            let at = top + DIVIDER_ABOVE;
            dividers.push(LogicalRect { left: line, top: at, right: line + DIVIDER_WIDTH, bottom: at + 1.0 });
            top += DIVIDER_ROOM;
        }
        for tool in tools {
            cells.push((LogicalRect { left, top, right: left + CELL, bottom: top + CELL }, tool));
            top += CELL;
        }
    }
    (cells, dividers)
}

/// The glyph of `tool`.
pub fn tool_glyph(tool: EditorTool) -> &'static Glyph {
    match tool {
        EditorTool::Select => &editor_glyphs::SELECT,
        EditorTool::Pen => &editor_glyphs::PEN,
        EditorTool::Highlighter => &editor_glyphs::HIGHLIGHTER,
        EditorTool::Arrow => &editor_glyphs::ARROW,
        EditorTool::Rectangle => &editor_glyphs::RECTANGLE,
        EditorTool::Ellipse => &editor_glyphs::ELLIPSE,
        EditorTool::Text => &editor_glyphs::TEXT,
        EditorTool::Step => &editor_glyphs::STEP,
        EditorTool::Hide => &editor_glyphs::HIDE,
        EditorTool::Crop => &editor_glyphs::CROP,
    }
}

impl EditorView {
    /// Draw the rail in `rail`, recording its cells.
    pub(super) fn draw_rail(
        &mut self,
        context: &mut RenderContext<'_>,
        (palette, style): (&Palette, BarStyle),
        rail: LogicalRect,
    ) -> Result<(), RenderError> {
        let (cells, dividers) = rail_cells(rail, self.video.is_some());
        let scale = context.dpi_scale();
        for line in dividers {
            let top = scale.snap(line.top);
            let rule = LogicalRect { top, bottom: top + scale.device_pixel(), ..line };
            context.fill_rect(rule, super::draw::rule_ink(palette, style))?;
        }
        let finish = if style == BarStyle::Console { GlyphFinish::Square } else { GlyphFinish::Round };
        for (cell, tool) in cells {
            let target = EditorTarget::Tool(tool);
            let (hovered, pressed) = self.is_hot(target);
            let armed = self.tool == tool;
            let plate = control_plate(style, cell, 6.0);
            let (fill, ink) = match (armed, pressed, hovered) {
                (true, _, _) if style == BarStyle::Console => (Some(palette.surface_pressed), palette.accent),
                (true, _, _) => (Some(palette.accent_wash), palette.written.accent),
                (false, true, _) => (Some(palette.surface_pressed), palette.text_primary),
                (false, false, true) => (Some(palette.surface_control), palette.text_primary),
                _ => (None, palette.text_secondary),
            };
            if let Some(fill) = fill {
                context.fill_shape(&plate, Fill::Solid(fill))?;
            }
            if armed && style == BarStyle::Console {
                draw_corner_ticks(context, palette, cell)?;
            }
            context.stroke_glyph(tool_glyph(tool), centred_box(cell, GLYPH), ink, finish)?;
            self.hits.push((cell, target));
        }
        Ok(())
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{CELL, rail_cells, rail_height};
    use crate::config::EditorTool;
    use crate::render::LogicalRect;
    use crate::ui::snap_editor::layout::EditorFrame;
    use crate::ui::snap_editor::EDITOR_MINIMUM;

    #[test]
    fn the_rail_needs_412_and_fits_the_canvas_column_of_the_minimum_window() {
        assert_eq!(rail_height(), 412.0);
        let frame = EditorFrame::standard(EDITOR_MINIMUM);
        assert_eq!(frame.rail.height(), 443.0, "560 less the title, strip, its rule and the status bar");
        assert!(rail_height() <= frame.rail.height());
        let (cells, _) = rail_cells(frame.rail, false);
        let last = cells.last().expect("cells").0;
        assert!(last.bottom + 8.0 <= frame.rail.bottom, "the last cell and its padding stay on the rail");
    }

    #[test]
    fn ten_cells_of_36_sit_in_five_groups_divided_by_four_hairlines() {
        let rail = LogicalRect { left: 0.0, top: 85.0, right: 52.0, bottom: 608.0 };
        let (cells, dividers) = rail_cells(rail, false);
        assert_eq!(cells.len(), 10);
        assert_eq!(dividers.len(), 4);
        assert_eq!(cells[0].0, LogicalRect { left: 8.0, top: 93.0, right: 44.0, bottom: 129.0 });
        assert_eq!(cells[0].1, EditorTool::Select);
        assert_eq!(cells[1].0.top, 129.0 + 9.0, "a divider's 9 between the groups");
        assert_eq!(cells[2].0.top, cells[1].0.top + CELL, "none inside a group");
        assert_eq!(dividers[0], LogicalRect { left: 12.0, top: 133.0, right: 40.0, bottom: 134.0 });
        assert_eq!(cells[9].1, EditorTool::Crop);
    }

    #[test]
    fn the_cells_come_in_the_groups_order_and_every_tool_has_one() {
        let tools: Vec<EditorTool> =
            rail_cells(LogicalRect { left: 0.0, top: 0.0, right: 52.0, bottom: 500.0 }, false).0.into_iter().map(|(_, tool)| tool).collect();
        assert_eq!(
            tools,
            [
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
            ]
        );
    }

    #[test]
    fn a_video_s_rail_keeps_select_text_hide_and_crop_in_four_groups_and_leaves_the_rest_off() {
        let rail = LogicalRect { left: 0.0, top: 85.0, right: 52.0, bottom: 608.0 };
        let (cells, dividers) = rail_cells(rail, true);
        let tools: Vec<EditorTool> = cells.iter().map(|(_, tool)| *tool).collect();
        assert_eq!(tools, [EditorTool::Select, EditorTool::Text, EditorTool::Hide, EditorTool::Crop]);
        assert_eq!(dividers.len(), 3, "one between each pair of groups left, none for a group left off");
        for pair in cells.windows(2) {
            assert_eq!(pair[1].0.top, pair[0].0.top + CELL + 9.0, "each its own group");
        }
        assert_eq!(dividers[0].top, cells[0].0.bottom + 4.0);
        assert!(cells[3].0.bottom + 8.0 <= rail.bottom, "all four fit the video's rail");
    }
}
