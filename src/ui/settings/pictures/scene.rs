//! What every picture stands on and holds: ridges at dusk over water, and the
//! apps of a small bar or dock, each lighter at its head with a mark on it.

// -- Crate Imports --
use crate::render::{
    Color, Error as RenderError, Fill, LogicalPoint, LogicalRect, LogicalSize, OwnedPath, RenderContext, Shape, ShapeAxis,
};

/// The apps, each lighter at its head, and the mark on each.
const APPS: [([Color; 2], Color); 4] = [
    ([Color::from_rgb8(0x4A, 0x43, 0x3A), Color::from_rgb8(0x2B, 0x26, 0x20)], Color::from_rgb8(0xF6, 0xBE, 0x4B)),
    ([Color::from_rgb8(0x4F, 0xB4, 0xF2), Color::from_rgb8(0x1E, 0x6F, 0xD6)], Color::from_rgb8(0xF4, 0xFA, 0xFF)),
    ([Color::from_rgb8(0x2C, 0x3E, 0x5C), Color::from_rgb8(0x16, 0x22, 0x36)], Color::from_rgb8(0x7F, 0xD8, 0xF0)),
    ([Color::from_rgb8(0xF7, 0x8E, 0x5E), Color::from_rgb8(0xDE, 0x4B, 0x3A)], Color::from_rgb8(0xFF, 0xF4, 0xEC)),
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

/// Draw the scene, as wide as the picture and never lower than it, its foot
/// on the picture's.
pub(in crate::ui::settings) fn draw_scene(context: &mut RenderContext<'_>, view: LogicalRect) -> Result<(), RenderError> {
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

/// Draw app `index`, the same few over again, in the square `bounds`.
pub(in crate::ui::settings) fn draw_app(context: &mut RenderContext<'_>, index: usize, bounds: LogicalRect) -> Result<(), RenderError> {
    let ([top, bottom], mark) = APPS[index % APPS.len()];
    let side = bounds.width();
    context.fill_shape(&Shape::RoundedRect { bounds, radius: side / 4.0 }, Fill::VerticalGradient { top, bottom })?;
    let sign = LogicalRect {
        left: bounds.left + side * 0.28,
        top: bounds.top + side * 0.33,
        right: bounds.left + side * 0.72,
        bottom: bounds.top + side * 0.67,
    };
    context.fill_shape(&Shape::RoundedRect { bounds: sign, radius: side * 0.11 }, Fill::Solid(mark))
}
