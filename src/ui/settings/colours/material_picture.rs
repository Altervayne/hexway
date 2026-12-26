//! A material's picture: ridges at dusk over water, the same behind each, with
//! a small bar and a small dock of the glass over them. What lies behind the
//! glass is painted soft, never blurred, and the glass over it has the tint,
//! the rim and the lines the real one is drawn with.

// -- Crate Imports --
use crate::render::theme::GlassBar;
use crate::render::{
    Color, Error as RenderError, Fill, LogicalPoint, LogicalRect, LogicalSize, OwnedPath, RenderContext, Shadow, Shape,
    ShapeAxis,
};

const RADIUS: f32 = 6.0;
const BAR_HEIGHT: f32 = 13.0;
const DOCK_HEIGHT: f32 = 30.0;
const DOCK_RADIUS: f32 = 9.0;
/// How far the dock's foot stands above the picture's.
const DOCK_REST: f32 = 8.0;
const APP_SIDE: f32 = 18.0;
const APP_GAP: f32 = 4.0;
const DOCK_PADDING: f32 = 5.0;
/// How far the dock's lit line reaches past its sides, and where it is whole.
const FOOT_REACH: f32 = 12.0;
const FOOT_WHOLE: f32 = 0.2;
/// The apps on the dock, each lighter at its head.
const APPS: [[Color; 2]; 4] = [
    [Color::from_rgb8(0x4A, 0x43, 0x3A), Color::from_rgb8(0x2B, 0x26, 0x20)],
    [Color::from_rgb8(0x4F, 0xB4, 0xF2), Color::from_rgb8(0x1E, 0x6F, 0xD6)],
    [Color::from_rgb8(0x2C, 0x3E, 0x5C), Color::from_rgb8(0x16, 0x22, 0x36)],
    [Color::from_rgb8(0xF7, 0x8E, 0x5E), Color::from_rgb8(0xDE, 0x4B, 0x3A)],
];
/// The mark on each app.
const APP_MARKS: [Color; 4] = [
    Color::from_rgb8(0xF6, 0xBE, 0x4B),
    Color::from_rgb8(0xF4, 0xFA, 0xFF),
    Color::from_rgb8(0x7F, 0xD8, 0xF0),
    Color::from_rgb8(0xFF, 0xF4, 0xEC),
];
/// The sky down to the water, and the water.
const SKY: [(f32, Color); 4] = [
    (0.0, Color::from_rgb8(0x23, 0x30, 0x6F)),
    (0.30, Color::from_rgb8(0x6A, 0x4C, 0x9E)),
    (0.58, Color::from_rgb8(0xE2, 0x7A, 0x93)),
    (0.84, Color::from_rgb8(0xFF, 0xC8, 0x91)),
];
const WATER: [(f32, Color); 3] = [
    (0.0, Color::from_rgb8(0x5B, 0x47, 0x86)),
    (0.45, Color::from_rgb8(0xB0, 0x6A, 0x8E)),
    (1.0, Color::from_rgb8(0x3A, 0x35, 0x6C)),
];
const WATER_LINE: f32 = 0.835;
const SUN: Color = Color::from_rgb8(0xFF, 0xEC, 0xBE);
/// Where the sun stands, and its radius and its glow's, as shares of the
/// scene's height.
const SUN_PLACE: (f32, f32) = (0.37, 0.56);
const SUN_RADII: [(f32, f32); 4] = [(0.055, 1.0), (0.085, 0.35), (0.14, 0.16), (0.22, 0.10)];
/// The ridges from the far one: how high its foot stands and how tall it is,
/// as shares of the scene's height, and where its peaks fall.
const RIDGES: [(Color, f32, f32, [f32; 6]); 4] = [
    (Color::from_rgb8(0xC9, 0x7F, 0xA5), 0.66, 0.09, [0.4, 1.0, 0.5, 0.8, 0.3, 0.9]),
    (Color::from_rgb8(0x9A, 0x62, 0x9D), 0.71, 0.10, [0.9, 0.3, 0.8, 0.4, 1.0, 0.5]),
    (Color::from_rgb8(0x68, 0x4A, 0x88), 0.77, 0.11, [0.3, 0.8, 0.4, 1.0, 0.5, 0.7]),
    (Color::from_rgb8(0x33, 0x30, 0x62), 0.835, 0.10, [1.0, 0.5, 0.7, 0.2, 0.6, 1.0]),
];
/// What the bar and the dock see through a blur.
const BEHIND_BAR: [(f32, Color); 2] = [(0.0, Color::from_rgb8(0x35, 0x38, 0x7A)), (1.0, Color::from_rgb8(0x5A, 0x46, 0x95))];
const BEHIND_DOCK: [(f32, Color); 3] = [
    (0.0, Color::from_rgb8(0x8A, 0x5C, 0x97)),
    (0.55, Color::from_rgb8(0x57, 0x42, 0x7E)),
    (1.0, Color::from_rgb8(0x8E, 0x5B, 0x8B)),
];

/// Draw `glass` in `view`.
pub(super) fn draw_material(context: &mut RenderContext<'_>, view: LogicalRect, glass: &GlassBar) -> Result<(), RenderError> {
    context.with_shape_clip(&Shape::RoundedRect { bounds: view, radius: RADIUS }, |context| {
        draw_scene(context, view)?;
        draw_bar(context, view, glass)?;
        draw_dock(context, view, glass)
    })
}

/// The scene, as wide as the picture and never lower than it, its foot on the
/// picture's.
fn draw_scene(context: &mut RenderContext<'_>, view: LogicalRect) -> Result<(), RenderError> {
    let tall = view.height().max(view.width() * 0.56);
    let scene = LogicalRect { top: view.bottom - tall, ..view };
    let down = |share: f32| scene.top + tall * share;
    context.fill_shape_through(&Shape::Rect(scene), ShapeAxis::Vertical, &SKY)?;
    let sun = LogicalPoint { x: scene.left + scene.width() * SUN_PLACE.0, y: down(SUN_PLACE.1) };
    for (radius, strength) in SUN_RADII.into_iter().rev() {
        let radii = LogicalSize { width: tall * radius, height: tall * radius };
        context.fill_ellipse(sun, radii, SUN.with_alpha(strength))?;
    }
    for (color, foot, height, peaks) in RIDGES {
        context.fill_path(&ridge(scene, down(foot), tall * height, &peaks), color)?;
    }
    let water = LogicalRect { top: down(WATER_LINE), ..scene };
    context.fill_shape_through(&Shape::Rect(water), ShapeAxis::Vertical, &WATER)
}

/// A ridge across `scene` standing on `foot`, its peaks at shares of `height`
/// above it.
fn ridge(scene: LogicalRect, foot: f32, height: f32, peaks: &[f32]) -> OwnedPath {
    let step = scene.width() / (peaks.len() - 1) as f32;
    let at = |index: usize| LogicalPoint { x: scene.left + step * index as f32, y: foot - height * peaks[index] };
    let mut path = OwnedPath::new();
    path.move_to(LogicalPoint { x: scene.left, y: scene.bottom });
    path.line_to(at(0));
    for index in 1..peaks.len() {
        let (from, to) = (at(index - 1), at(index));
        // Down into a pass, then up the next slope.
        let pass = LogicalPoint { x: (from.x + to.x) / 2.0, y: from.y.max(to.y) + height * 0.12 };
        path.line_to(pass);
        path.line_to(to);
    }
    path.line_to(LogicalPoint { x: scene.right, y: scene.bottom });
    path.close();
    path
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
    let count = APPS.len() as f32;
    let width = DOCK_PADDING * 2.0 + APP_SIDE * count + APP_GAP * (count - 1.0);
    let left = ((view.left + view.right - width) / 2.0).round();
    let bottom = view.bottom - DOCK_REST;
    let dock = LogicalRect { left, top: bottom - DOCK_HEIGHT, right: left + width, bottom };
    let plate = Shape::RoundedRect { bounds: dock, radius: DOCK_RADIUS };
    let offset = LogicalPoint { x: 0.0, y: 5.0 };
    context.draw_shadow(&[plate], Shadow { offset, blur: 12.0, color: glass.finish.shadows[0] })?;
    context.fill_shape_through(&plate, ShapeAxis::Vertical, &BEHIND_DOCK)?;
    context.fill_shape(&plate, Fill::Solid(glass.dock_tint))?;
    let [head, sides, foot] = glass.finish.rim;
    context.rim_shape(&plate, &[(0.0, head), (0.5, sides), (1.0, foot)])?;
    for (index, ([top, bottom], mark)) in APPS.into_iter().zip(APP_MARKS).enumerate() {
        let left = dock.left + DOCK_PADDING + index as f32 * (APP_SIDE + APP_GAP);
        let app = LogicalRect { left, top: dock.top + DOCK_PADDING, right: left + APP_SIDE, bottom: dock.top + DOCK_PADDING + APP_SIDE };
        context.fill_shape(&Shape::RoundedRect { bounds: app, radius: 4.5 }, Fill::VerticalGradient { top, bottom })?;
        let sign = LogicalRect { left: app.left + 5.0, top: app.top + 6.0, right: app.right - 5.0, bottom: app.bottom - 6.0 };
        context.fill_shape(&Shape::RoundedRect { bounds: sign, radius: 2.0 }, Fill::Solid(mark))?;
    }
    if let Some([ends, middle]) = glass.finish.beam {
        let line = LogicalRect { left: dock.left - FOOT_REACH, top: dock.bottom - 1.0, right: dock.right + FOOT_REACH, bottom: dock.bottom };
        let stops = [(0.0, ends.with_alpha(0.0)), (FOOT_WHOLE, middle), (1.0 - FOOT_WHOLE, middle), (1.0, ends.with_alpha(0.0))];
        context.fill_shape_through(&Shape::Rect(line), ShapeAxis::Horizontal, &stops)?;
    }
    Ok(())
}
