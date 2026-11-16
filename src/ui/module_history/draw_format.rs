//! Drawing the strip's copy format control in the Colours view: HEX, RGB and
//! HSL as three segments of a track, the format a colour is copied in on a
//! pressed plate. It is the setting the colour history window and Hexpick's
//! settings page share, so choosing here chooses there.

// -- Crate Imports --
use super::WindowTarget;
use super::draw::{Drawn, Scene};
use super::layout::rect;
use crate::config::BarStyle;
use crate::render::{Error as RenderError, Fill, LogicalRect, RenderContext, TextAlignment, TextStyle};
use crate::ui::controls::{control_plate, draw_corner_ticks, draw_focus_ring};
use crate::ui::hexpick::FORMATS;

/// A segment's width, and the room round and between the segments.
const SEGMENT: f32 = 40.0;
const INSET: f32 = 2.0;
/// The track's width and height.
pub(super) const FORMAT_WIDTH: f32 = SEGMENT * 3.0 + INSET * 4.0;
pub(super) const FORMAT_HEIGHT: f32 = 28.0;

/// Draw the control in `track`, recording what answers.
pub(super) fn draw_format(context: &mut RenderContext<'_>, scene: &Scene<'_>, track: LogicalRect, drawn: &mut Drawn) -> Result<(), RenderError> {
    let palette = scene.palette;
    let shape = control_plate(scene.style, track, 6.0);
    context.fill_shape(&shape, Fill::Solid(palette.surface_control))?;
    context.outline_shape(&shape, palette.stroke_subtle)?;
    for (index, (format, name)) in FORMATS.into_iter().enumerate() {
        let left = track.left + INSET + index as f32 * (SEGMENT + INSET);
        let part = rect(left, track.top + INSET, left + SEGMENT, track.bottom - INSET);
        let target = WindowTarget::FormatChoice(index);
        let (hovered, pressed) = scene.is_hot(target);
        let chosen = scene.state.format() == format;
        let plate = match (chosen || pressed, hovered) {
            (true, _) => Some(palette.surface_pressed),
            (false, true) => Some(palette.plate_hover),
            (false, false) => None,
        };
        if let Some(plate) = plate {
            context.fill_shape(&control_plate(scene.style, part, 4.0), Fill::Solid(plate))?;
        }
        if chosen && scene.style == BarStyle::Console {
            draw_corner_ticks(context, palette, part)?;
        }
        let ink = if chosen { palette.text_primary } else { palette.text_secondary };
        context.draw_text(scene.catalog.text(name), TextStyle::Caption, part, ink, TextAlignment::Center)?;
        drawn.hits.push((part, target));
    }
    if scene.shows_focus(WindowTarget::FormatSeg) {
        draw_focus_ring(context, palette, scene.style, track, 6.0)?;
    }
    drawn.hits.push((track, WindowTarget::FormatSeg));
    Ok(())
}
