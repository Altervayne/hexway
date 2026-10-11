//! A hive card's miniature: each connected screen in true proportion, laid
//! out by the screen map, and every member of the hive in the zone its
//! arrangement gives it. A schematic, never a live thumbnail: a member is
//! most often minimized just before a switch, and a drawing costs nothing
//! at rest. Open members show their title where the zone has room, closed
//! ones are dimmed, and the one in front is outlined.

// -- Crate Imports --
use crate::config::{BarStyle, ScreenBox};
use crate::render::theme::Palette;
use crate::render::{
    Error as RenderError, Fill, LogicalRect, RenderContext, Shape, TextAlignment, TextStyle,
};
use crate::ui::controls::desktop_layout;

/// The miniature's row on the card.
pub(super) const MINIATURE_ROW: f32 = 128.0;
/// The smallest zone that shows its member's title.
const TITLED_WIDTH: f32 = 72.0;
const TITLED_HEIGHT: f32 = 36.0;

/// What a card's miniature draws.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CardMiniature {
    /// The connected screens, as physical desktop rectangles.
    pub screens: Vec<ScreenBox>,
    pub zones: Vec<CardZone>,
}

/// One member in its zone: on the screen at `screen` in the list, in
/// ten-thousandths of it, left, top, width and height, as an arrangement
/// stores it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CardZone {
    pub screen: usize,
    pub rect: [u16; 4],
    pub title: String,
    pub open: bool,
    pub lead: bool,
}

/// A plate rounded on premium, square on console.
fn plate(style: BarStyle, bounds: LogicalRect, radius: f32) -> Shape {
    match style {
        BarStyle::Premium => Shape::RoundedRect { bounds, radius },
        BarStyle::Console => Shape::Rect(bounds),
    }
}

/// Draw `miniature` in `bounds`.
pub(super) fn draw_miniature(
    context: &mut RenderContext<'_>,
    (palette, style): (&Palette, BarStyle),
    bounds: LogicalRect,
    miniature: &CardMiniature,
) -> Result<(), RenderError> {
    let area = LogicalRect {
        left: bounds.left + 8.0,
        right: bounds.right - 8.0,
        ..bounds
    };
    let screens = desktop_layout(&miniature.screens, area, 4.0);
    for screen in &screens {
        let shape = plate(style, *screen, 6.0);
        context.fill_shape(&shape, Fill::Solid(palette.surface_base))?;
        context.outline_shape(&shape, palette.stroke_strong)?;
    }
    for zone in &miniature.zones {
        let Some(screen) = screens.get(zone.screen) else {
            continue;
        };
        let [left, top, width, height] = zone.rect.map(|part| f32::from(part) / 10_000.0);
        let rect = LogicalRect {
            left: (screen.left + screen.width() * left + 1.0).round(),
            top: (screen.top + screen.height() * top + 1.0).round(),
            right: (screen.left + screen.width() * (left + width) - 1.0).round(),
            bottom: (screen.top + screen.height() * (top + height) - 1.0).round(),
        };
        let shape = plate(style, rect, 4.0);
        let fill = if zone.open {
            palette.plate_hover
        } else {
            palette.surface_control.with_alpha(0.5)
        };
        context.fill_shape(&shape, Fill::Solid(fill))?;
        if zone.lead {
            context.outline_shape(&shape, palette.text_primary)?;
        }
        if rect.width() >= TITLED_WIDTH && rect.height() >= TITLED_HEIGHT {
            let ink = if zone.open {
                palette.text_primary
            } else {
                palette.text_tertiary
            };
            let words = LogicalRect {
                left: rect.left + 4.0,
                right: rect.right - 4.0,
                ..rect
            };
            context.draw_text(&zone.title, TextStyle::Caption, words, ink, TextAlignment::Center)?;
        }
    }
    Ok(())
}
