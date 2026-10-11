//! Where the Start button's picture sits when it fills the button: the whole
//! picture letterboxed on the picker's stage with the square the button
//! shows framed and the rest dimmed, a zoom from 100 to 400 percent, and a
//! way back to the middle. A drag on the stage moves the frame and one on
//! the zoom slides it; both show as they go and write once when let go, and
//! a lost press writes nothing.

// -- Crate Imports --
use super::super::super::SettingsView;
use super::super::super::copy;
use super::super::super::outcome::SettingsOutcome;
use super::super::super::rows::RowId;
use super::super::super::target::Target;
use crate::config::TileIcon;
use crate::render::theme::Palette;
use crate::render::{
    Error as RenderError, Fill, LogicalPoint, LogicalRect, RenderContext, Shape, TextAlignment,
    TextStyle,
};
use crate::ui::start::{
    CropDrag, PictureFit, STAGE_HEIGHT, STAGE_WIDTH, box_frame, dragged_focus, letterbox,
    picture_request, zoom_at,
};

/// The square a filling picture covers, in DIPs: the compact button.
const BUTTON_BOX: (f32, f32) = (48.0, 48.0);
/// The zoom line under the stage.
const ZOOM_LINE: f32 = 20.0;
const ZOOM_GAP: f32 = 12.0;
const TRACK_WIDTH: f32 = 180.0;

/// The stage and its zoom line.
pub(in crate::ui) const CROP_HEIGHT: f32 = STAGE_HEIGHT + ZOOM_GAP + ZOOM_LINE;

/// A press on the stage.
const STAGE: Target = Target::Line(RowId::StartButtonCrop, 1);
/// A press on the zoom slider.
const ZOOM: Target = Target::Line(RowId::StartButtonCrop, 2);

impl SettingsView {
    /// The position the stage shows: a drag's, else the one written.
    fn shown_position(&self) -> ((u16, u16), u16) {
        let look = &self.model.settings.look.start_button;
        self.colours
            .start_button
            .draft
            .unwrap_or((look.focus, look.zoom))
    }

    /// Draw the stage and its zoom in `bounds`.
    pub(super) fn draw_crop_stage(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        bounds: LogicalRect,
        disabled: bool,
    ) -> Result<(), RenderError> {
        let Some(TileIcon::Image(name)) = self.model.settings.look.start_button.icon.clone() else {
            return Ok(());
        };
        let (focus, zoom) = self.shown_position();
        let stage = LogicalRect {
            right: bounds.left + STAGE_WIDTH.min(bounds.width()),
            bottom: bounds.top + STAGE_HEIGHT,
            ..bounds
        };
        context.fill_rect(stage, palette.surface_base)?;
        let scale = context.dpi_scale();
        let request = picture_request(&name, PictureFit::Contain, (STAGE_WIDTH, STAGE_HEIGHT), scale);
        let key = request.key;
        self.colours.start_button.wanted.push(request);
        if let Some((pixel_width, pixel_height)) = context.image_size(key) {
            context.draw_image(key, stage, 1.0)?;
            let pixel = scale.device_pixel();
            let shown = (
                (pixel_width as f32 * pixel).round() as u32,
                (pixel_height as f32 * pixel).round() as u32,
            );
            let fit = letterbox(shown, stage);
            let framed = box_frame(fit, BUTTON_BOX, focus, zoom);
            let framed = LogicalRect {
                left: framed.left.round(),
                top: framed.top.round(),
                right: framed.right.round(),
                bottom: framed.bottom.round(),
            };
            dim_around(context, palette, stage, framed)?;
            let ink = match self.colours.start_button.drag {
                Some(_) => palette.accent,
                None => palette.text_primary,
            };
            context.outline_shape(&Shape::Rect(framed), ink)?;
            self.colours.start_button.stage_fit = Some(fit);
        }
        if !disabled {
            self.hits.push((stage, STAGE));
        }
        self.draw_zoom_line(context, palette, (bounds, stage.bottom + ZOOM_GAP), zoom, disabled)
    }

    /// The zoom: its name, the slider, its value and the way back to the
    /// middle.
    fn draw_zoom_line(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        (bounds, top): (LogicalRect, f32),
        zoom: u16,
        disabled: bool,
    ) -> Result<(), RenderError> {
        let line = |left: f32, width: f32| LogicalRect {
            left,
            top,
            right: left + width,
            bottom: top + ZOOM_LINE,
        };
        let name = self.catalog.text(copy::CROP_ZOOM);
        let name_width = context.measure_text(name, TextStyle::Caption).width.ceil();
        context.draw_text(name, TextStyle::Caption, line(bounds.left, name_width), palette.text_secondary, TextAlignment::Leading)?;
        let track = LogicalRect {
            left: bounds.left + name_width + 12.0,
            top: top + 9.0,
            right: bounds.left + name_width + 12.0 + TRACK_WIDTH,
            bottom: top + 11.0,
        };
        context.fill_rect(track, palette.stroke_strong)?;
        let fraction = f32::from(zoom.saturating_sub(100)) / 300.0;
        let thumb_x = track.left + track.width() * fraction;
        context.fill_rect(LogicalRect { right: thumb_x, ..track }, palette.accent)?;
        let thumb = Shape::RoundedRect {
            bounds: LogicalRect {
                left: thumb_x - 6.0,
                top: top + 4.0,
                right: thumb_x + 6.0,
                bottom: top + 16.0,
            },
            radius: 6.0,
        };
        context.fill_shape(&thumb, Fill::Solid(palette.text_primary))?;
        self.colours.start_button.zoom_track = Some(track);
        let value = self.catalog.fill(copy::CROP_ZOOM_VALUE, [&zoom.to_string()]);
        context.draw_text(&value, TextStyle::Caption, line(track.right + 12.0, 48.0), palette.text_primary, TextAlignment::Leading)?;
        if disabled {
            return Ok(());
        }
        let reach = LogicalRect {
            left: track.left - 6.0,
            top,
            right: track.right + 6.0,
            bottom: top + ZOOM_LINE,
        };
        self.hits.push((reach, ZOOM));
        let words = self.catalog.text(copy::CROP_RESET_POSITION).to_owned();
        let action = LogicalRect {
            top: top - 2.0,
            bottom: top + ZOOM_LINE + 2.0,
            ..line(track.right + 72.0, 0.0)
        };
        self.draw_text_action(context, palette, action, &words, Target::Line(RowId::StartButtonCrop, 0))
    }

    /// A press on the stage or the zoom holds it; `None` for another target.
    pub(in crate::ui) fn crop_press(&mut self, target: Option<Target>, position: LogicalPoint) -> Option<SettingsOutcome> {
        let (focus, zoom) = self.shown_position();
        let state = &mut self.colours.start_button;
        let drag = match target? {
            STAGE => CropDrag::Focus { from: position, focus },
            ZOOM => CropDrag::Zoom,
            _ => return None,
        };
        state.drag = Some(drag);
        state.draft = Some((focus, zoom));
        self.crop_follow(position)
    }

    /// The held stage or zoom follows the pointer, shown on the stage only.
    pub(in crate::ui) fn crop_follow(&mut self, position: LogicalPoint) -> Option<SettingsOutcome> {
        let state = &mut self.colours.start_button;
        let ((focus, zoom), drag) = (state.draft?, state.drag?);
        let moved = match drag {
            CropDrag::Focus { from, focus: start } => {
                let fit = state.stage_fit?;
                (dragged_focus(fit, from, position, start), zoom)
            }
            CropDrag::Zoom => (focus, zoom_at(state.zoom_track?, position.x)),
        };
        let changed = state.draft != Some(moved);
        state.draft = Some(moved);
        Some(SettingsOutcome::redraw(changed))
    }

    /// The held stage or zoom is let go: the position it shows is written.
    pub(in crate::ui) fn crop_release(&mut self) -> Option<SettingsOutcome> {
        let state = &mut self.colours.start_button;
        state.drag.take()?;
        let (focus, zoom) = state.draft.take()?;
        Some(self.commit_position(focus, zoom))
    }

    /// The press was lost: the stage shows the written position again.
    pub(in crate::ui) fn crop_cancel(&mut self) -> Option<SettingsOutcome> {
        let state = &mut self.colours.start_button;
        state.drag.take()?;
        state.draft = None;
        Some(SettingsOutcome::redraw(true))
    }
}

/// The stage dimmed around the frame, in whole DIPs so the parts meet.
fn dim_around(
    context: &mut RenderContext<'_>,
    palette: &Palette,
    stage: LogicalRect,
    framed: LogicalRect,
) -> Result<(), RenderError> {
    let dim = palette.surface_base.with_alpha(0.72);
    let parts = [
        LogicalRect { bottom: framed.top, ..stage },
        LogicalRect { top: framed.bottom, ..stage },
        LogicalRect { top: framed.top, bottom: framed.bottom, right: framed.left, ..stage },
        LogicalRect { top: framed.top, bottom: framed.bottom, left: framed.right, ..stage },
    ];
    for part in parts {
        if part.width() > 0.0 && part.height() > 0.0 {
            context.fill_rect(part, dim)?;
        }
    }
    Ok(())
}
