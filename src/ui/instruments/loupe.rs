//! The loupe both screen tools draw beside the pointer: the frozen pixels
//! round it magnified, inside a hexagon, with a pixel grid and a ring round
//! the centre pixel, and an info plate under it. Hexpick's plate shows a
//! swatch, the colour in the copy format and the position; Hexspan's shows
//! the position. A cell is a whole number of device pixels at any scale, and
//! the centre pixel is the pointer's: what is measured or picked is what the
//! ring encloses. The box sits 24 DIP down and right of the pointer, flipped
//! to its other side near the screen's right or bottom edge, and to the
//! diagonal opposite (or against it) where a measurement's label would lie
//! under it.

// -- Crate Imports --
use super::contrast_plate::draw_contrast_plate;
use super::frame_space::{FrameDrawer, FrameSpace};
use super::placement::beside_clear_of;
use crate::config::BarStyle;
use crate::render::theme::{GRID_ALPHA, InstrumentPalette};
use crate::render::{
    Color, Error as RenderError, Fill, LogicalPoint, LogicalRect, LogicalSize, RenderContext, Shape, ShapeAxis,
    TextAlignment, TextStyle,
};
use crate::screen_tools::{Pixel, VirtualPoint, VirtualRect, Zoom};

/// The hexagonal body, in DIPs, and how deep its points are.
const BODY_WIDTH: f32 = 140.0;
const BODY_HEIGHT: f32 = 120.0;
const POINT_DEPTH: f32 = 35.0;
/// The gap under the body, and the plates' heights.
const PLATE_GAP: f32 = 6.0;
const COLOUR_PLATE_HEIGHT: f32 = 40.0;
const POSITION_PLATE_HEIGHT: f32 = 22.0;
/// How far the box sits from the pointer, and the room it keeps from the
/// screen's right and bottom edges.
const OFFSET: f32 = 24.0;
const MARGIN: f32 = 8.0;
/// The room kept between the box and a label it avoids.
const CLEARANCE: f32 = 8.0;
/// The rim round the body, and how much deeper a point gets per DIP it grows.
const RIM: f32 = 2.0;
const POINT_GROWTH: f32 = 0.58;
/// The swatch on Hexpick's plate, its place, and where the words start.
const SWATCH: f32 = 16.0;
const SWATCH_LEFT: f32 = 10.0;
const SWATCH_TOP: f32 = 12.0;
const WORDS_LEFT: f32 = 34.0;
const WORDS_RIGHT: f32 = 10.0;
/// A console tick off each side point.
const TICK_LENGTH: f32 = 4.0;
const TICK_GAP: f32 = 2.0;

/// What the loupe shows this frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LoupeShown<'a> {
    /// The pixel it is centred on, on the desktop.
    pub centre: VirtualPoint,
    /// The pixels the pick averages, which the ring outlines: the centre
    /// pixel alone, or the square round it.
    pub sampled: VirtualRect,
    pub zoom: Zoom,
    /// Hexpick's plate: the colour under the centre and its text in the
    /// copy format. Without one the plate reads the position alone.
    pub colour: Option<(Pixel, &'a str)>,
    /// A pick just made: the ring wears the accent.
    pub pulse: bool,
    /// A label the box keeps clear of, in the overlay's DIPs.
    pub avoid: Option<LogicalRect>,
}

/// Where the loupe is drawn: the overlay's pixels, the palette and the style.
#[derive(Clone, Copy)]
pub(in crate::ui) struct LoupeKit<'a> {
    pub(in crate::ui) space: FrameSpace,
    pub(in crate::ui) palette: &'a InstrumentPalette,
    pub(in crate::ui) style: BarStyle,
}

/// The loupe's body and plate in the overlay's DIPs, and which ways the
/// box flipped.
#[derive(Clone, Copy, Debug, PartialEq)]
struct LoupeLayout {
    body: LogicalRect,
    plate: LogicalRect,
    flipped_left: bool,
    flipped_up: bool,
}

/// Where the box goes for a pointer whose pixel has its corner at `anchor`,
/// with an info plate `plate_width` wide at least and `plate_height` tall,
/// clear of `avoid`.
fn layout(anchor: LogicalPoint, plate: LogicalSize, screen: LogicalRect, avoid: Option<LogicalRect>) -> LoupeLayout {
    let size = LogicalSize {
        width: BODY_WIDTH.max(plate.width),
        height: BODY_HEIGHT + PLATE_GAP + plate.height,
    };
    let grown = avoid.map(|label| LogicalRect {
        left: label.left - CLEARANCE,
        top: label.top - CLEARANCE,
        right: label.right + CLEARANCE,
        bottom: label.bottom + CLEARANCE,
    });
    let placed = beside_clear_of(anchor, OFFSET, size, (screen, MARGIN), grown);
    let origin = placed.origin;
    let body = LogicalRect { left: origin.x, top: origin.y, right: origin.x + BODY_WIDTH, bottom: origin.y + BODY_HEIGHT };
    let plate_top = body.bottom + PLATE_GAP;
    LoupeLayout {
        body,
        plate: LogicalRect { left: origin.x, top: plate_top, right: origin.x + size.width, bottom: plate_top + plate.height },
        flipped_left: placed.flipped_left,
        flipped_up: placed.flipped_up,
    }
}

/// The hexagon `body` grown by `amount` DIPs on every side.
fn grown(body: LogicalRect, amount: f32) -> Shape {
    let bounds = LogicalRect {
        left: body.left - amount,
        top: body.top - amount,
        right: body.right + amount,
        bottom: body.bottom + amount,
    };
    Shape::Hexagon { bounds, point_depth: POINT_DEPTH + amount * POINT_GROWTH, axis: ShapeAxis::Horizontal }
}

/// Draw the loupe, its frame pixels drawn by `frame`.
pub(in crate::ui) fn draw_loupe(
    context: &mut RenderContext<'_>,
    kit: LoupeKit<'_>,
    shown: LoupeShown<'_>,
    frame: FrameDrawer<'_>,
) -> Result<(), RenderError> {
    let LoupeKit { space, palette, style } = kit;
    let plate_size = LogicalSize {
        width: match shown.colour {
            Some((_, value)) => (WORDS_LEFT + context.measure_text(value, TextStyle::BodyStrong).width + WORDS_RIGHT).ceil(),
            None => 0.0,
        },
        height: if shown.colour.is_some() { COLOUR_PLATE_HEIGHT } else { POSITION_PLATE_HEIGHT },
    };
    let (column, row) = space.local(shown.centre);
    let size = context.bar_size();
    let screen = LogicalRect { left: 0.0, top: 0.0, right: size.width, bottom: size.height };
    let anchor = space.corner(shown.centre);
    let placed = layout(anchor, plate_size, screen, shown.avoid);
    // The body on whole device pixels, so its cells tile it exactly.
    let left = space.pixels_of(placed.body.left);
    let top = space.pixels_of(placed.body.top);
    let (width, height) = (space.pixels_of(BODY_WIDTH), space.pixels_of(BODY_HEIGHT));
    let body = space.local_rect(left, top, left + width, top + height);
    draw_rim(context, kit, body)?;
    let hexagon = grown(body, 0.0);
    context.with_shape_clip(&hexagon, |context| {
        let cell = space.pixels_of(shown.zoom.cell_dips() as f32).max(1);
        let centre_left = left + (width - cell + 1) / 2;
        let centre_top = top + (height - cell + 1) / 2;
        let reach_across = (width + 2 * cell - 1) / (2 * cell) + 1;
        let reach_down = (height + 2 * cell - 1) / (2 * cell) + 1;
        let source = VirtualRect {
            left: column - reach_across,
            top: row - reach_down,
            right: column + reach_across + 1,
            bottom: row + reach_down + 1,
        };
        let (first_left, first_top) = (centre_left - reach_across * cell, centre_top - reach_down * cell);
        let first = space.local_rect(first_left, first_top, first_left, first_top);
        frame(context, source, LogicalPoint { x: first.left, y: first.top }, cell as u32)?;
        if shown.zoom.shows_grid() {
            let grid = palette.surface_base.with_alpha(GRID_ALPHA);
            for line in -reach_across..=reach_across + 1 {
                let x = centre_left + line * cell;
                context.fill_rect(space.local_rect(x, top, x + 1, top + height), grid)?;
            }
            for line in -reach_down..=reach_down + 1 {
                let y = centre_top + line * cell;
                context.fill_rect(space.local_rect(left, y, left + width, y + 1), grid)?;
            }
        }
        // The ring hugs the centre cell from outside: light, then dark.
        let square = shown.sampled;
        let ringed = (
            centre_left + (square.left - shown.centre.x) * cell,
            centre_top + (square.top - shown.centre.y) * cell,
            (square.right - square.left) * cell,
            (square.bottom - square.top) * cell,
        );
        let light = if shown.pulse { palette.accent } else { palette.text_primary };
        draw_ring(context, space, ringed, 1, light)?;
        draw_ring(context, space, ringed, 2, palette.surface_base)
    })?;
    if style == BarStyle::Console {
        draw_ticks(context, space, palette.accent, (left, top, width, height))?;
    }
    draw_plate(context, kit, placed.plate, shown, (column, row))
}

/// The rim round the body: premium a raised ring with a strong edge, console
/// the base surface with an accent edge.
fn draw_rim(context: &mut RenderContext<'_>, kit: LoupeKit<'_>, body: LogicalRect) -> Result<(), RenderError> {
    let rim = kit.space.pixels_of(RIM).max(1) as f32 * kit.space.pixel();
    let (edge, fill) = match kit.style {
        BarStyle::Premium => (kit.palette.stroke_strong, kit.palette.surface_raised),
        BarStyle::Console => (kit.palette.accent, kit.palette.surface_base),
    };
    context.fill_shape(&grown(body, rim + kit.space.pixel()), Fill::Solid(edge))?;
    context.fill_shape(&grown(body, rim), Fill::Solid(fill))
}

/// A one device pixel ring `offset` pixels out from the cells at
/// `(left, top, width, height)` (overlay pixels).
fn draw_ring(
    context: &mut RenderContext<'_>,
    space: FrameSpace,
    (left, top, width, height): (i32, i32, i32, i32),
    offset: i32,
    colour: Color,
) -> Result<(), RenderError> {
    let (outer_left, outer_top) = (left - offset, top - offset);
    let (outer_right, outer_bottom) = (left + width + offset, top + height + offset);
    let sides = [
        (outer_left, outer_top, outer_right, outer_top + 1),
        (outer_left, outer_bottom - 1, outer_right, outer_bottom),
        (outer_left, outer_top, outer_left + 1, outer_bottom),
        (outer_right - 1, outer_top, outer_right, outer_bottom),
    ];
    for (a, b, c, d) in sides {
        context.fill_rect(space.local_rect(a, b, c, d), colour)?;
    }
    Ok(())
}

/// The console's ticks off the body's two side points.
fn draw_ticks(
    context: &mut RenderContext<'_>,
    space: FrameSpace,
    colour: Color,
    (left, top, width, height): (i32, i32, i32, i32),
) -> Result<(), RenderError> {
    let rim = space.pixels_of(RIM).max(1) + 1;
    let (length, gap) = (space.pixels_of(TICK_LENGTH), space.pixels_of(TICK_GAP));
    let middle = top + height / 2;
    let before = left - rim - gap;
    let after = left + width + rim + gap;
    context.fill_rect(space.local_rect(before - length, middle, before, middle + 1), colour)?;
    context.fill_rect(space.local_rect(after, middle, after + length, middle + 1), colour)
}

/// The info plate: Hexpick's swatch, value and position, or Hexspan's
/// position alone.
fn draw_plate(
    context: &mut RenderContext<'_>,
    kit: LoupeKit<'_>,
    plate: LogicalRect,
    shown: LoupeShown<'_>,
    (column, row): (i32, i32),
) -> Result<(), RenderError> {
    let LoupeKit { palette, style, .. } = kit;
    draw_contrast_plate(context, palette, style, plate)?;
    let position = format!("{column}, {row}");
    let Some((colour, value)) = shown.colour else {
        return context.draw_text(&position, TextStyle::Caption, plate, palette.text_secondary, TextAlignment::Center);
    };
    let swatch = LogicalRect {
        left: plate.left + SWATCH_LEFT,
        top: plate.top + SWATCH_TOP,
        right: plate.left + SWATCH_LEFT + SWATCH,
        bottom: plate.top + SWATCH_TOP + SWATCH,
    };
    let shape = match style {
        BarStyle::Premium => Shape::RoundedRect { bounds: swatch, radius: 3.0 },
        BarStyle::Console => Shape::Rect(swatch),
    };
    context.fill_shape(&shape, Fill::Solid(Color::from_rgb8(colour.red, colour.green, colour.blue)))?;
    context.outline_shape(&shape, palette.stroke_strong)?;
    let words = |top: f32, height: f32| LogicalRect {
        left: plate.left + WORDS_LEFT,
        top: plate.top + top,
        right: plate.right - WORDS_RIGHT,
        bottom: plate.top + top + height,
    };
    context.draw_text(value, TextStyle::BodyStrong, words(2.0, 20.0), palette.text_primary, TextAlignment::Leading)?;
    context.draw_text(&position, TextStyle::Caption, words(22.0, 16.0), palette.text_secondary, TextAlignment::Leading)
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{BODY_HEIGHT, BODY_WIDTH, layout};
    use crate::render::{DpiScale, LogicalPoint, LogicalRect, LogicalSize};
    use crate::screen_tools::Zoom;
    use crate::ui::instruments::frame_space::FrameSpace;
    use crate::screen_tools::VirtualPoint;

    const SCREEN: LogicalRect = LogicalRect { left: 0.0, top: 0.0, right: 1280.0, bottom: 720.0 };
    const COLOUR_PLATE: LogicalSize = LogicalSize { width: 140.0, height: 40.0 };

    fn at(x: f32, y: f32) -> LogicalPoint {
        LogicalPoint { x, y }
    }

    #[test]
    fn the_box_sits_down_and_right_of_the_pointer_and_flips_at_the_right_and_bottom_edges() {
        let open = layout(at(400.0, 300.0), COLOUR_PLATE, SCREEN, None);
        assert_eq!((open.body.left, open.body.top), (424.0, 324.0));
        assert_eq!((open.body.width(), open.body.height()), (BODY_WIDTH, BODY_HEIGHT));
        assert_eq!((open.plate.left, open.plate.top, open.plate.bottom), (424.0, 450.0, 490.0), "6 under the body");
        assert!(!open.flipped_left && !open.flipped_up);
        let right = layout(at(1200.0, 300.0), COLOUR_PLATE, SCREEN, None);
        assert_eq!(right.body.right, 1200.0 - 24.0, "its right edge 24 left of the pointer");
        assert!(right.flipped_left && !right.flipped_up);
        let bottom = layout(at(400.0, 650.0), COLOUR_PLATE, SCREEN, None);
        assert_eq!(bottom.plate.bottom, 650.0 - 24.0, "the plate's bottom 24 above the pointer");
        assert!(!bottom.flipped_left && bottom.flipped_up);
        let corner = layout(at(1270.0, 715.0), COLOUR_PLATE, SCREEN, None);
        assert!(corner.flipped_left && corner.flipped_up, "both in the corner");
    }

    #[test]
    fn the_box_keeps_clear_of_a_measurement_label_beside_the_pointer() {
        let pointer = at(400.0, 300.0);
        let label = LogicalRect { left: 416.0, top: 316.0, right: 536.0, bottom: 354.0 };
        let placed = layout(pointer, LogicalSize { width: 140.0, height: 22.0 }, SCREEN, Some(label));
        assert!(placed.flipped_left && placed.flipped_up, "up and left, away from the label's diagonal");
        let whole = LogicalRect { bottom: placed.plate.bottom, ..placed.body };
        let apart = whole.right <= label.left || whole.left >= label.right || whole.bottom <= label.top || whole.top >= label.bottom;
        assert!(apart, "{whole:?} against {label:?}");
        let plain = layout(pointer, LogicalSize { width: 140.0, height: 22.0 }, SCREEN, None);
        assert_eq!((plain.body.left, plain.body.top), (424.0, 324.0), "without a label it is where it was");
    }

    #[test]
    fn a_wide_plate_widens_the_box_and_brings_the_flip_in_sooner() {
        let wide = LogicalSize { width: 190.0, height: 40.0 };
        let plain = layout(at(1100.0, 300.0), COLOUR_PLATE, SCREEN, None);
        let long = layout(at(1100.0, 300.0), wide, SCREEN, None);
        assert!(!plain.flipped_left, "140 wide fits");
        assert!(long.flipped_left, "190 wide does not: the plate's width counts, not the body's");
        assert_eq!(long.plate.width(), 190.0);
        assert_eq!(long.body.width(), BODY_WIDTH);
        let small = LogicalRect { right: 150.0, bottom: 100.0, ..SCREEN };
        let cramped = layout(at(60.0, 20.0), COLOUR_PLATE, small, None);
        assert!(cramped.body.left >= 0.0 && cramped.body.top >= 0.0, "kept on the screen at the top left");
    }

    #[test]
    fn a_cell_is_a_whole_number_of_device_pixels_from_100_to_250_percent() {
        for dpi in [96, 120, 144, 168, 192, 216, 240] {
            let space = FrameSpace::new(VirtualPoint { x: 0, y: 0 }, DpiScale::from_dots_per_inch(dpi));
            let factor = dpi as f32 / 96.0;
            let mut zoom = Zoom::nearest(4);
            for _ in 0..4 {
                let cell = space.pixels_of(zoom.cell_dips() as f32);
                assert_eq!(cell as f32, zoom.cell_dips() as f32 * factor, "{} DIP at {dpi} dpi", zoom.cell_dips());
                zoom = zoom.larger();
            }
        }
    }
}
