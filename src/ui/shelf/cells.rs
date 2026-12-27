//! The row of cells on the bar over the notch: hexagons as the bar's own, one
//! per thing the notch carries, centred on it, each with what it says in one
//! or two characters.

// -- Crate Imports --
use crate::render::{Color, DpiScale, Error as RenderError, Fill, LogicalPoint, LogicalRect, RenderContext, Shape, ShapeAxis, TextStyle};

const WIDTH: f32 = 24.0;
const HEIGHT: f32 = 20.0;
const PITCH: f32 = 27.0;
/// Halfway down the row, over a notch that hangs.
pub(super) const HANGING_ROW: f32 = 19.0;
/// How deep a cell's points are, of its height.
const POINT_DEPTH: f32 = 0.289;
const RIM: f32 = 1.5;
/// The mark of a cell with nothing to count.
const DASH: (f32, f32) = (9.0, 1.5);

/// What one cell shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum CellMark {
    Count(usize),
    Nothing,
}

/// What a row of cells is drawn in.
#[derive(Clone, Copy, Debug)]
pub(super) struct CellInks {
    pub(super) rim: Color,
    pub(super) text: Color,
    pub(super) dash: Color,
    pub(super) ground: Color,
    pub(super) hovered: Color,
}

/// Where cell `index` of `count` stands in a row about `middle`.
fn bounds(index: usize, count: usize, middle: LogicalPoint) -> LogicalRect {
    let first = middle.x - (count.saturating_sub(1)) as f32 * PITCH / 2.0;
    let center = first + index as f32 * PITCH;
    LogicalRect { left: center - WIDTH / 2.0, top: middle.y - HEIGHT / 2.0, right: center + WIDTH / 2.0, bottom: middle.y + HEIGHT / 2.0 }
}

/// Where `length` stands in the middle of `from` to `to`, on whole pixels: one
/// more than its own where that alone leaves as much on either side.
fn dash_within((from, to): (f32, f32), length: f32, scale: DpiScale) -> (f32, f32) {
    let [from, to, length] = [from, to, length].map(|at| scale.logical_to_physical(at));
    let room = to - from - length.max(1);
    let first = from + room / 2;
    (scale.physical_to_logical(first), scale.physical_to_logical(to - room / 2))
}

/// Draw `cells` about `middle`, the one at `hovered` as pointed at.
pub(super) fn draw_cells(
    context: &mut RenderContext<'_>,
    (cells, hovered): (&[CellMark], Option<usize>),
    middle: LogicalPoint,
    inks: &CellInks,
) -> Result<(), RenderError> {
    for (index, cell) in cells.iter().enumerate() {
        let bounds = bounds(index, cells.len(), middle);
        let shape = Shape::Hexagon { bounds, point_depth: HEIGHT * POINT_DEPTH, axis: ShapeAxis::Horizontal };
        let ground = if hovered == Some(index) { inks.hovered } else { inks.ground };
        if ground.alpha > 0.0 {
            context.fill_shape(&shape, Fill::Solid(ground))?;
        }
        context.stroke_shape(&shape, RIM, inks.rim)?;
        match cell {
            CellMark::Count(count) => {
                // Two characters fit; the line under the notch says the rest.
                let text = if *count > 99 { "99".to_owned() } else { count.to_string() };
                context.draw_text_ink_centred(&text, TextStyle::CaptionStrong, bounds, inks.text)?;
            }
            CellMark::Nothing => {
                let (left, right) = dash_within((bounds.left, bounds.right), DASH.0, context.dpi_scale());
                let (top, bottom) = dash_within((bounds.top, bounds.bottom), DASH.1, context.dpi_scale());
                context.fill_rect(LogicalRect { left, top, right, bottom }, inks.dash)?;
            }
        }
    }
    Ok(())
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{CellInks, CellMark, HANGING_ROW, bounds, draw_cells};
    use crate::render::{Color, LogicalPoint, RenderDevice, ink_middle};

    const WHITE: Color = Color::from_rgb8(255, 255, 255);

    /// The middle of what a lone cell draws of `mark` with only `rim` or only
    /// `text` showing, in device pixels.
    fn middle_of(device: &RenderDevice, (dpi, down): (u32, f32), mark: CellMark, (rim, text): (Color, Color)) -> LogicalPoint {
        const SIDE: u32 = 96;
        let clear = Color::TRANSPARENT;
        let inks = CellInks { rim, text, dash: text, ground: clear, hovered: clear };
        let pixels = device.draw_pixels(SIDE, dpi, |context| draw_cells(context, (&[mark], None), LogicalPoint { x: 22.0, y: down }, &inks)).expect("drawn");
        let coverage: Vec<f32> = pixels.bytes().chunks_exact(4).map(|pixel| f32::from(pixel[3]) / 255.0).collect();
        ink_middle(&coverage, SIDE as usize).expect("ink")
    }

    #[test]
    fn every_count_stands_in_the_middle_of_its_hexagon_at_every_scale() {
        // A rim an odd number of pixels wide lies half a pixel off its box, so
        // less than a whole one is as near as digits on the pixel grid come.
        const NEAR: f32 = 0.95;
        let device = RenderDevice::new().expect("a render device");
        let mut far = Vec::new();
        // Hanging, flat, and on the way between them.
        let places = [96, 120, 144, 168, 192].map(|dpi| (dpi, HANGING_ROW)).into_iter().chain([96, 144].into_iter().flat_map(|dpi| [16.0, 16.6, 17.4, 18.3].map(|down| (dpi, down))));
        for (dpi, down) in places {
            let at = (dpi, down);
            let hexagon = middle_of(&device, at, CellMark::Count(8), (WHITE, Color::TRANSPARENT));
            let counts = (1..=12).chain([20, 42, 68, 77, 99, 150]).map(CellMark::Count);
            for count in counts.chain([CellMark::Nothing]) {
                let ink = middle_of(&device, at, count.clone(), (Color::TRANSPARENT, WHITE));
                let (x, y) = (ink.x - hexagon.x, ink.y - hexagon.y);
                if x.abs() > NEAR || y.abs() > NEAR {
                    far.push(format!("{count:?} at {dpi}, {down} down: {x:.2}, {y:.2}"));
                }
            }
        }
        assert!(far.is_empty(), "{} off centre:\n{}", far.len(), far.join("\n"));
    }

    #[test]
    fn any_number_of_cells_stands_about_the_middle_and_four_fit_the_notch_at_rest() {
        for count in 1..=4 {
            let [first, last] = [0, count - 1].map(|index| bounds(index, count, LogicalPoint { x: 500.0, y: HANGING_ROW }));
            assert_eq!(first.left + last.right, 1000.0, "{count}");
            assert!(last.right - first.left <= 132.0 - 14.0, "{count}");
        }
    }
}
