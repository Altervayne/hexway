//! What a drag carries, drawn under the pointer and over the window: the
//! item's cell from the ring, or a chip from the list.

// -- Crate Imports --
use crate::render::theme::Palette;
use crate::render::{Error as RenderError, Fill, LogicalPoint, RenderContext, Shape, TextAlignment, TextStyle};
use crate::ui::settings::layout::rect;
use crate::ui::settings::{SettingsView, copy};
use crate::ui::{RingStage, draw_cell_alone};

/// The carried cell's size beside the ring's, and how far under the pointer
/// it hangs.
const CARRIED: f32 = 0.8;
const UNDER: f32 = 30.0;

impl SettingsView {
    /// What is carried, under the pointer and over the window.
    pub(in crate::ui) fn draw_ring_carried(&mut self, context: &mut RenderContext<'_>, palette: &Palette) -> Result<(), RenderError> {
        let Some(drag) = self.ring_input.drag.clone().filter(|drag| drag.lifted) else {
            return Ok(());
        };
        let map = &self.ring_input.map;
        let cell = map.cells.get(drag.slot + map.offset).or_else(|| map.cells.last()).copied();
        if let (Some(stage), Some(cell), true) = (map.stage, cell, map.lines.is_empty()) {
            let size = stage.size * CARRIED;
            let centre = LogicalPoint {
                x: drag.at.x - cell.centre.x as f32 * size,
                y: drag.at.y + UNDER - cell.centre.y as f32 * size,
            };
            let stage = RingStage { centre, size, ..stage };
            return draw_cell_alone(context, palette, self.style, drag.face.as_ref(), (&stage, &cell));
        }
        let chip = rect(drag.at.x - 24.0, drag.at.y + 6.0, drag.at.x + 216.0, drag.at.y + 40.0);
        let shape = Shape::RoundedRect { bounds: chip, radius: 6.0 };
        context.fill_shape(&shape, Fill::Solid(palette.surface_control))?;
        context.outline_shape(&shape, palette.accent)?;
        let words = rect(chip.left + 36.0, chip.top + 7.0, chip.right - 8.0, chip.bottom - 7.0);
        let name = match &drag.face {
            Some(face) => {
                let icon = rect(chip.left + 10.0, chip.top + 8.0, chip.left + 28.0, chip.top + 26.0);
                self.draw_line_icon(context, palette, face, icon)?;
                face.name.clone()
            }
            None => self.catalog.text(copy::RING_ADD_HERE).to_owned(),
        };
        context.draw_text(&name, TextStyle::Body, words, palette.text_primary, TextAlignment::Leading)
    }
}
