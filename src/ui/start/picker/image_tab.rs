//! The picker's Image tab: with no picture, Choose file and what a picture
//! may be (or why the last one was refused); with one, Icon or Fill, Replace
//! and Remove, then the mask and a preview in the icon box, or the crop stage
//! and the zoom for a fill.

// -- Crate Imports --
use super::crop::{STAGE_HEIGHT, STAGE_WIDTH, frame, letterbox};
use super::draw::{PADDING, PANEL_WIDTH, PREVIEW, point, rect};
use super::{PickStatus, PickerHit};
use crate::config::{IconMode, IconShape, TileAppearance, TileIcon, TileSize};
use crate::locale::TextKey;
use crate::render::theme::Palette;
use crate::render::{
    Color, Error as RenderError, Fill, LogicalRect, RenderContext, Shape, TextAlignment, TextStyle,
};
use crate::ui::start::Start;
use crate::ui::start::start_menu_copy::{
    CHOOSE_FILE, FROM_THIS_PC, MODE_FILL, MODE_ICON, PICTURE_LIMITS, PREPARING, REMOVE, REPLACE,
    RESET_POSITION, SHAPE_AS_IS, SHAPE_CIRCLE, SHAPE_HEXAGON, SHAPE_ROUNDED, ZOOM, ZOOM_VALUE,
};
use crate::ui::start::target::Target;
use crate::ui::start::tile_face::{PictureFit, icon_fit, picture_request};

const SHAPES: [(IconShape, TextKey); 4] = [
    (IconShape::AsIs, SHAPE_AS_IS),
    (IconShape::RoundedSquare, SHAPE_ROUNDED),
    (IconShape::Hexagon, SHAPE_HEXAGON),
    (IconShape::Circle, SHAPE_CIRCLE),
];

impl Start {
    pub(super) fn draw_image_tab(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        look: &TileAppearance,
        size: TileSize,
        left: f32,
        top: f32,
    ) -> Result<(), RenderError> {
        let status = self
            .picker
            .open
            .as_ref()
            .map(|picker| picker.status.clone());
        let width = PANEL_WIDTH - PADDING * 2.0;
        let Some(TileIcon::Image(name)) = &look.icon else {
            let area = rect(left, top + 4.0, width, 168.0);
            context.outline_shape(
                &Shape::RoundedRect {
                    bounds: area,
                    radius: 8.0,
                },
                palette.stroke_subtle,
            )?;
            if status == Some(PickStatus::Preparing) {
                return context.draw_text(
                    self.text(PREPARING),
                    TextStyle::Body,
                    area,
                    palette.text_secondary,
                    TextAlignment::Center,
                );
            }
            context.draw_text(
                self.text(FROM_THIS_PC),
                TextStyle::Body,
                rect(left, top + 28.0, width, 20.0),
                palette.text_secondary,
                TextAlignment::Center,
            )?;
            let choose = rect(left + width / 2.0 - 64.0, top + 60.0, 128.0, 28.0);
            self.button(
                context,
                palette,
                choose,
                self.text(CHOOSE_FILE),
                PickerHit::Choose,
            )?;
            context.draw_text(
                self.text(PICTURE_LIMITS),
                TextStyle::Caption,
                rect(left, top + 104.0, width, 16.0),
                palette.text_tertiary,
                TextAlignment::Center,
            )?;
            if let Some(PickStatus::Refused(reason)) = status {
                context.draw_text(
                    &reason,
                    TextStyle::Caption,
                    rect(left, top + 128.0, width, 16.0),
                    palette.status_critical,
                    TextAlignment::Center,
                )?;
            }
            return Ok(());
        };
        let mut x = left;
        for (mode, label) in [(IconMode::Icon, MODE_ICON), (IconMode::Fill, MODE_FILL)] {
            let label = self.text(label);
            self.segment(
                context,
                palette,
                rect(x, top + 4.0, 64.0, 28.0),
                label,
                look.mode == mode,
                PickerHit::Mode(mode),
            )?;
            x += 64.0;
        }
        let right = left + width;
        let removed = self.text_action(
            context,
            palette,
            self.text(REMOVE),
            point(right, top + 8.0),
            PickerHit::Remove,
            false,
        )?;
        self.text_action(
            context,
            palette,
            self.text(REPLACE),
            point(removed - 16.0, top + 8.0),
            PickerHit::Choose,
            false,
        )?;
        let scale = context.dpi_scale();
        if look.mode == IconMode::Icon {
            let mut x = left;
            for (shape, label) in SHAPES {
                let label = self.text(label);
                self.segment(
                    context,
                    palette,
                    rect(x, top + 44.0, 80.0, 28.0),
                    label,
                    look.shape == shape,
                    PickerHit::Shape(shape),
                )?;
                x += 80.0;
            }
            let preview = rect(
                left + width / 2.0 - PREVIEW / 2.0,
                top + 96.0,
                PREVIEW,
                PREVIEW,
            );
            let key = picture_request(name, icon_fit(look.shape), (PREVIEW, PREVIEW), scale).key;
            return context.draw_image(key, preview, 1.0).map(|_| ());
        }
        let stage = rect(left, top + 44.0, STAGE_WIDTH.min(width), STAGE_HEIGHT);
        context.fill_rect(stage, palette.surface_base)?;
        self.hits.push((stage, Target::Picker(PickerHit::Stage)));
        let key = picture_request(
            name,
            PictureFit::Contain,
            (STAGE_WIDTH, STAGE_HEIGHT),
            scale,
        )
        .key;
        if let Some((pixel_width, pixel_height)) = context.image_size(key) {
            context.draw_image(key, stage, 1.0)?;
            let pixel = scale.device_pixel();
            let shown = (
                (pixel_width as f32 * pixel).round() as u32,
                (pixel_height as f32 * pixel).round() as u32,
            );
            let fit = letterbox(shown, stage);
            self.draw_crop_frames(context, palette, (stage, fit), size, look)?;
            if let Some(picker) = self.picker.open.as_mut() {
                picker.stage_fit = fit;
            }
        }
        let zoom_top = stage.bottom + 12.0;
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

    /// The stage's scrim outside the frame `size` shows, that frame, and the
    /// other sizes' outlines, over the picture letterboxed at `fit`.
    fn draw_crop_frames(
        &self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        (stage, fit): (LogicalRect, LogicalRect),
        size: TileSize,
        look: &TileAppearance,
    ) -> Result<(), RenderError> {
        // Whole DIPs, so the dimmed parts around the frame meet without a seam.
        let shown = frame(fit, size, look);
        let current = LogicalRect {
            left: shown.left.round(),
            top: shown.top.round(),
            right: shown.right.round(),
            bottom: shown.bottom.round(),
        };
        let dim = palette.surface_base.with_alpha(0.72);
        for part in [
            LogicalRect {
                bottom: current.top,
                ..stage
            },
            LogicalRect {
                top: current.bottom,
                ..stage
            },
            LogicalRect {
                top: current.top,
                bottom: current.bottom,
                right: current.left,
                ..stage
            },
            LogicalRect {
                top: current.top,
                bottom: current.bottom,
                left: current.right,
                ..stage
            },
        ] {
            if part.width() > 0.0 && part.height() > 0.0 {
                context.fill_rect(part, dim)?;
            }
        }
        for other in [TileSize::Medium, TileSize::Wide, TileSize::Large] {
            if other != size {
                context
                    .outline_shape(&Shape::Rect(frame(fit, other, look)), palette.stroke_strong)?;
            }
        }
        let dragging = self
            .picker
            .open
            .as_ref()
            .is_some_and(|picker| picker.drag.is_some());
        let colour: Color = if dragging {
            palette.accent
        } else {
            palette.text_primary
        };
        context.outline_shape(&Shape::Rect(current), colour)
    }
}
