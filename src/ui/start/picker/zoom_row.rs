//! The crop stage's zoom row, shared by every subject's Image tab: the
//! slider from 100 to 400 percent, its value, and Reset position.

// -- Crate Imports --
use super::PickerHit;
use super::draw::{point, rect};
use crate::config::TileAppearance;
use crate::render::theme::Palette;
use crate::render::{Error as RenderError, Fill, LogicalRect, RenderContext, Shape, TextAlignment, TextStyle};
use crate::ui::start::Start;
use crate::ui::start::start_menu_copy::{RESET_POSITION, ZOOM, ZOOM_VALUE};
use crate::ui::start::target::Target;

impl Start {
    /// The zoom row for `look`, from `left` to `right`, its top at
    /// `zoom_top`; the track's place is kept for the pointer.
    pub(super) fn draw_zoom_row(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        look: &TileAppearance,
        (left, right): (f32, f32),
        zoom_top: f32,
    ) -> Result<(), RenderError> {
        context.draw_text(
            self.text(ZOOM),
            TextStyle::Caption,
            rect(left, zoom_top, 40.0, 20.0),
            palette.text_secondary,
            TextAlignment::Leading,
        )?;
        let track = rect(left + 48.0, zoom_top + 9.0, 180.0, 2.0);
        context.fill_rect(track, palette.stroke_strong)?;
        let fraction = f32::from(look.zoom.saturating_sub(100)) / 300.0;
        context.fill_rect(
            LogicalRect {
                right: track.left + track.width() * fraction,
                ..track
            },
            palette.accent,
        )?;
        let thumb_x = track.left + track.width() * fraction;
        context.fill_shape(
            &Shape::RoundedRect {
                bounds: rect(thumb_x - 6.0, zoom_top + 4.0, 12.0, 12.0),
                radius: 6.0,
            },
            Fill::Solid(palette.text_primary),
        )?;
        let track_hit = rect(track.left - 6.0, zoom_top, track.width() + 12.0, 20.0);
        self.hits.push((track_hit, Target::Picker(PickerHit::Zoom)));
        if let Some(picker) = self.picker.open.as_mut() {
            picker.zoom_track = track;
        }
        context.draw_text(
            &self.catalog.fill(ZOOM_VALUE, [&look.zoom.to_string()]),
            TextStyle::Caption,
            rect(track.right + 12.0, zoom_top, 44.0, 20.0),
            palette.text_primary,
            TextAlignment::Leading,
        )?;
        self.text_action(
            context,
            palette,
            self.text(RESET_POSITION),
            point(right, zoom_top),
            PickerHit::Recenter,
            false,
        )?;
        Ok(())
    }
}
