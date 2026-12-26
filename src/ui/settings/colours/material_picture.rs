//! A material's picture: ridges at dusk over water, the same behind each, with
//! a small bar and a small dock of the glass over them. What lies behind the
//! glass is painted soft, never blurred, and the glass over it has the tint,
//! the rim and the lines the real one is drawn with.

// -- Crate Imports --
use super::super::pictures::{draw_app, draw_scene};
use crate::render::theme::GlassBar;
use crate::render::{Color, Error as RenderError, Fill, LogicalRect, RenderContext, Shape, ShapeAxis};

const RADIUS: f32 = 6.0;
const BAR_HEIGHT: f32 = 13.0;
const DOCK_HEIGHT: f32 = 30.0;
const DOCK_RADIUS: f32 = 9.0;
/// How far the dock's foot stands above the picture's.
const DOCK_REST: f32 = 8.0;
const APPS: usize = 4;
const APP_SIDE: f32 = 18.0;
const APP_GAP: f32 = 4.0;
const DOCK_PADDING: f32 = 5.0;
/// How far the dock's lit line reaches past its sides, and where it is whole.
const FOOT_REACH: f32 = 12.0;
const FOOT_WHOLE: f32 = 0.2;
/// What the bar and the dock see through a blur.
const BEHIND_BAR: [(f32, Color); 2] = [(0.0, Color::from_rgb8(0x35, 0x38, 0x7A)), (1.0, Color::from_rgb8(0x5A, 0x46, 0x95))];
const BEHIND_DOCK: [(f32, Color); 3] = [
    (0.0, Color::from_rgb8(0x8A, 0x5C, 0x97)),
    (0.55, Color::from_rgb8(0x57, 0x42, 0x7E)),
    (1.0, Color::from_rgb8(0x8E, 0x5B, 0x8B)),
];

/// Draw `glass` in `view`.
pub(in crate::ui::settings) fn draw_material(context: &mut RenderContext<'_>, view: LogicalRect, glass: &GlassBar) -> Result<(), RenderError> {
    context.with_shape_clip(&Shape::RoundedRect { bounds: view, radius: RADIUS }, |context| {
        draw_scene(context, view)?;
        draw_bar(context, view, glass)?;
        draw_dock(context, view, glass)
    })
}

fn draw_bar(context: &mut RenderContext<'_>, view: LogicalRect, glass: &GlassBar) -> Result<(), RenderError> {
    let bar = LogicalRect { bottom: view.top + BAR_HEIGHT, ..view };
    context.fill_shape_through(&Shape::Rect(bar), ShapeAxis::Vertical, &BEHIND_BAR)?;
    context.fill_shape(&Shape::Rect(bar), Fill::Solid(glass.tint))?;
    let foot = LogicalRect { top: bar.bottom - 1.0, ..bar };
    let [ends, middle] = glass.finish.line;
    context.fill_shape_through(&Shape::Rect(foot), ShapeAxis::Horizontal, &[(0.0, ends), (0.5, middle), (1.0, ends)])?;
    let ink = glass.bar.text_primary;
    let marks = [(view.left + 8.0, 7.0, glass.bar.accent), (view.left + 20.0, 26.0, ink), (view.right - 28.0, 20.0, ink)];
    for (left, width, color) in marks {
        let bounds = LogicalRect { left, top: bar.top + 5.0, right: left + width, bottom: bar.top + 8.0 };
        context.fill_shape(&Shape::RoundedRect { bounds, radius: 1.5 }, Fill::Solid(color))?;
    }
    Ok(())
}

fn draw_dock(context: &mut RenderContext<'_>, view: LogicalRect, glass: &GlassBar) -> Result<(), RenderError> {
    let count = APPS as f32;
    let width = DOCK_PADDING * 2.0 + APP_SIDE * count + APP_GAP * (count - 1.0);
    let left = ((view.left + view.right - width) / 2.0).round();
    let bottom = view.bottom - DOCK_REST;
    let dock = LogicalRect { left, top: bottom - DOCK_HEIGHT, right: left + width, bottom };
    let plate = Shape::RoundedRect { bounds: dock, radius: DOCK_RADIUS };
    context.fill_shape_through(&plate, ShapeAxis::Vertical, &BEHIND_DOCK)?;
    context.fill_shape(&plate, Fill::Solid(glass.dock_tint))?;
    let [head, sides, foot] = glass.finish.rim;
    context.rim_shape(&plate, &[(0.0, head), (0.5, sides), (1.0, foot)])?;
    for index in 0..APPS {
        let left = dock.left + DOCK_PADDING + index as f32 * (APP_SIDE + APP_GAP);
        let top = dock.top + DOCK_PADDING;
        draw_app(context, index, LogicalRect { left, top, right: left + APP_SIDE, bottom: top + APP_SIDE })?;
    }
    if let Some([ends, middle]) = glass.finish.beam {
        let line = LogicalRect { left: dock.left - FOOT_REACH, top: dock.bottom - 1.0, right: dock.right + FOOT_REACH, bottom: dock.bottom };
        let stops = [(0.0, ends.with_alpha(0.0)), (FOOT_WHOLE, middle), (1.0 - FOOT_WHOLE, middle), (1.0, ends.with_alpha(0.0))];
        context.fill_shape_through(&Shape::Rect(line), ShapeAxis::Horizontal, &stops)?;
    }
    Ok(())
}
