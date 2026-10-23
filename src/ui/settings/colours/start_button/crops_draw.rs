//! How the Start button looks, in four crops over the wall: a docked bar, a
//! Start island in both styles, and a slim bar at the side, each drawn by
//! the bar's own Start button painter through a viewport, at true size. A
//! picture the window does not hold yet shows the logo until it arrives.

// -- Crate Imports --
use super::super::super::SettingsView;
use super::super::super::copy;
use crate::config::{BarForm, BarLineup, BarStyle, BarWidth, Details, DockEdge};
use crate::render::theme::Palette;
use crate::render::{
    Error as RenderError, Fill, LogicalPoint, LogicalRect, RenderContext, TextAlignment, TextStyle,
};
use crate::ui::bar::BarSpec;
use crate::ui::glyphs::{LogoState, draw_start_logo, draw_start_logo_glow};
use crate::ui::widgets::{StartPicture, draw_start_picture, start_container};

/// A crop, the gap between two, and the line naming it under it.
const CROP_WIDTH: f32 = 120.0;
const CROP_HEIGHT: f32 = 72.0;
const CROP_GAP: f32 = 24.0;
const NAME_LINE: f32 = 20.0;

/// The crops' whole height: two rows of two.
pub(super) const CROPS_HEIGHT: f32 = 2.0 * (CROP_HEIGHT + NAME_LINE) + CROP_GAP / 2.0;

/// A bar of `form`, `style` and `edge`, at the thickness the crop shows.
fn crop_spec(form: BarForm, style: BarStyle, edge: DockEdge) -> BarSpec {
    BarSpec {
        edge,
        form,
        aesthetic: style,
        thickness: 48.0,
        vertical_width: BarWidth::Slim,
        details: Details::default(),
        clock_seconds: false,
        lineup: BarLineup::default(),
        media_titles: true,
        status_icons: crate::config::StatusIcons::ALL,
        alignment: crate::config::BarAlignment::Left,
        media_place: crate::config::MediaPlace::BarEnd,
        centred_media_place: crate::config::CentredMediaPlace::Left,
    }
}

/// A rectangle in a crop's own coordinates.
fn local(left: f32, top: f32, right: f32, bottom: f32) -> LogicalRect {
    LogicalRect {
        left,
        top,
        right,
        bottom,
    }
}

impl SettingsView {
    /// Draw the four crops in `bounds`, and note the pictures they draw.
    pub(super) fn draw_crops(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        bounds: LogicalRect,
    ) -> Result<(), RenderError> {
        let crops = [
            (crop_spec(BarForm::Docked, BarStyle::Premium, DockEdge::Bottom), local(8.0, 28.0, 48.0, 68.0)),
            (crop_spec(BarForm::Islands, BarStyle::Premium, DockEdge::Bottom), local(12.0, 16.0, 68.0, 64.0)),
            (crop_spec(BarForm::Islands, BarStyle::Console, DockEdge::Bottom), local(12.0, 16.0, 68.0, 64.0)),
            (crop_spec(BarForm::Docked, BarStyle::Premium, DockEdge::Left), local(8.0, 8.0, 48.0, 48.0)),
        ];
        let picture = StartPicture::of(&self.model.settings.look.start_button);
        self.colours.start_button.wanted.clear();
        for (index, (spec, element)) in crops.into_iter().enumerate() {
            let (column, line) = ((index % 2) as f32, (index / 2) as f32);
            let left = bounds.left + column * (CROP_WIDTH + CROP_GAP);
            let top = bounds.top + line * (CROP_HEIGHT + NAME_LINE + CROP_GAP / 2.0);
            let crop = LogicalRect {
                left,
                top,
                right: left + CROP_WIDTH,
                bottom: top + CROP_HEIGHT,
            };
            let frame = self.plate(crop, 8.0);
            context.fill_shape(&frame, Fill::Solid(palette.surface_base))?;
            if let Some(request) = picture
                .as_ref()
                .and_then(|picture| picture.request(&spec, (element, true), context.dpi_scale()))
            {
                self.colours.start_button.wanted.push(request);
            }
            context.with_viewport(crop, LogicalPoint { x: 0.0, y: 0.0 }, |context| {
                draw_crop(context, palette, &spec, element, picture.as_ref())
            })?;
            context.outline_shape(&frame, palette.stroke_subtle)?;
            let name = LogicalRect {
                top: crop.bottom + 2.0,
                bottom: crop.bottom + NAME_LINE,
                ..crop
            };
            let words = self.catalog.text(copy::CROP_NAMES[index]);
            context.draw_text(words, TextStyle::Label, name, palette.text_tertiary, TextAlignment::Leading)?;
        }
        Ok(())
    }
}

/// One crop: its bar, then the Start element with the person's picture or
/// the logo, the console logo glowing behind it.
fn draw_crop(
    context: &mut RenderContext<'_>,
    palette: &Palette,
    spec: &BarSpec,
    element: LogicalRect,
    picture: Option<&StartPicture>,
) -> Result<(), RenderError> {
    match (spec.form, spec.edge) {
        (BarForm::Islands, _) => {
            let island = start_container(spec, element);
            context.fill_shape(&island, Fill::Solid(palette.surface_raised))?;
            context.outline_shape(&island, palette.stroke_subtle)?;
        }
        (_, DockEdge::Left) => {
            context.fill_rect(local(0.0, 0.0, 56.0, CROP_HEIGHT), palette.surface_raised)?;
            context.fill_rect(local(56.0, 0.0, 57.0, CROP_HEIGHT), palette.stroke_subtle)?;
        }
        _ => {
            context.fill_rect(local(0.0, 24.0, CROP_WIDTH, CROP_HEIGHT), palette.surface_raised)?;
            context.fill_rect(local(0.0, 24.0, CROP_WIDTH, 25.0), palette.stroke_subtle)?;
        }
    }
    let center = LogicalPoint {
        x: (element.left + element.right) / 2.0,
        y: (element.top + element.bottom) / 2.0,
    };
    // The glow behind the logo, as the console bar draws it.
    if LogoState::Rest.glows(spec.is_console(), picture.is_some()) {
        draw_start_logo_glow(context, &[center], palette)?;
    }
    let pictured = match picture {
        Some(picture) => draw_start_picture(context, (spec, palette), picture, (element, true, false), center)?,
        None => false,
    };
    if pictured {
        return Ok(());
    }
    draw_start_logo(context, center, (false, LogoState::Rest), palette)
}
