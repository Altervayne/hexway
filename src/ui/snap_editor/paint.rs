//! The one routine that paints a document, for the canvas and for an export
//! alike: the base still, then the pixelated regions, then every other mark in
//! the document's order, then the solid blocks over all of them. Marks lie in
//! still pixels and the view says how many DIPs a still pixel takes, so the
//! same marks come out the same at any zoom. It draws into a context it is
//! handed and names neither a window nor the device.

// -- Crate Imports --
use crate::render::{
    Color, DocumentView, Error as RenderError, LogicalPoint, LogicalRect, LogicalSize, OwnedPath, PathCap, PathFinish,
    PathJoin, RenderContext, Sampling,
};
use crate::screen_tools::{Document, Mark, MarkKind, StillPoint, StillRect, arrow_head, blocks};

/// The opacity of a highlighter's stroke.
const HIGHLIGHT_ALPHA: f32 = 0.40;
/// How much of a short arrow's length its head may take, and how far its
/// shaft reaches into the head so the two never part.
const HEAD_SHARE: f32 = 0.6;
const SHAFT_OVERLAP: f32 = 1.0;
/// The miter limit of a rectangle's corners.
const MITRE_LIMIT: f32 = 4.0;

/// The still the marks lie on: its key on the device, its size, and its
/// premultiplied BGRA pixels, which a pixelated region averages.
#[derive(Clone, Copy, Debug)]
pub struct BaseStill<'a> {
    pub key: u64,
    pub size: (u32, u32),
    pub bgra: &'a [u8],
}

/// Where a mark paints among the others: pixelation just over the base,
/// every other mark in order, solid blocks last.
fn layer(mark: &Mark) -> u8 {
    match mark.kind {
        MarkKind::Mosaic { .. } => 0,
        MarkKind::Solid { .. } => 2,
        _ => 1,
    }
}

/// Paint `document` over `base` under `view`: the still's point `0,0` at
/// `view.origin`, a still pixel `view.scale` DIPs across. A mark never takes
/// less than a device pixel.
pub fn paint_document(
    context: &mut RenderContext<'_>,
    document: &Document,
    base: BaseStill<'_>,
    view: DocumentView,
) -> Result<(), RenderError> {
    let device_pixel = context.dpi_scale().device_pixel();
    let (zoom, thin) = (view.scale / device_pixel, device_pixel / view.scale);
    let whole = LogicalRect { left: 0.0, top: 0.0, right: base.size.0 as f32, bottom: base.size.1 as f32 };
    context.with_document(view, |scope| {
        scope.draw_image_scaled(base.key, whole, whole, Sampling::at_zoom(zoom))?;
        for wanted in 0..3 {
            for mark in document.marks().iter().filter(|mark| layer(mark) == wanted) {
                paint_mark(scope, mark, (base, thin))?;
            }
        }
        Ok(())
    })
}

fn point(at: StillPoint) -> LogicalPoint {
    LogicalPoint { x: at.x, y: at.y }
}

fn rect(bounds: StillRect) -> LogicalRect {
    LogicalRect { left: bounds.left, top: bounds.top, right: bounds.right, bottom: bounds.bottom }
}

fn middle(first: StillPoint, second: StillPoint) -> StillPoint {
    StillPoint { x: (first.x + second.x) / 2.0, y: (first.y + second.y) / 2.0 }
}

fn finish(cap: PathCap, join: PathJoin) -> PathFinish {
    PathFinish { cap, join, miter_limit: MITRE_LIMIT }
}

/// Paint one mark; `thin` is a device pixel in still pixels.
fn paint_mark(scope: &mut RenderContext<'_>, mark: &Mark, (base, thin): (BaseStill<'_>, f32)) -> Result<(), RenderError> {
    let ink = Color::from_rgb8(mark.ink.red, mark.ink.green, mark.ink.blue);
    let width = mark.width.max(thin);
    match &mark.kind {
        MarkKind::Pen { points } => paint_stroke(scope, points, width, ink, finish(PathCap::Round, PathJoin::Round)),
        MarkKind::Highlighter { points } => {
            paint_stroke(scope, points, width, ink.with_alpha(HIGHLIGHT_ALPHA), finish(PathCap::Square, PathJoin::Round))
        }
        MarkKind::Arrow { from, to, line } => paint_arrow(scope, (*from, *to, *line), width, ink),
        MarkKind::Rectangle { bounds } => paint_rectangle(scope, *bounds, width, ink),
        MarkKind::Ellipse { bounds } => {
            let centre = LogicalPoint { x: (bounds.left + bounds.right) / 2.0, y: (bounds.top + bounds.bottom) / 2.0 };
            scope.stroke_ellipse(centre, LogicalSize { width: bounds.width() / 2.0, height: bounds.height() / 2.0 }, width, ink)
        }
        MarkKind::Step { centre } => paint_badge(scope, *centre, mark.width, ink),
        MarkKind::Solid { bounds } => scope.fill_rectangle(rect(*bounds), ink),
        MarkKind::Mosaic { bounds, block } => paint_mosaic(scope, base, (*bounds, *block), thin),
        // The canvas has no sized text, so a text mark has no glyphs here.
        MarkKind::Text { .. } => Ok(()),
    }
}

/// A freehand stroke through `points`: each sample steers a curve that passes
/// the middle of the samples either side of it. One point is a disc.
fn paint_stroke(
    scope: &mut RenderContext<'_>,
    points: &[StillPoint],
    width: f32,
    ink: Color,
    finish: PathFinish,
) -> Result<(), RenderError> {
    let [first, second, ..] = points else {
        let radius = LogicalSize { width: width / 2.0, height: width / 2.0 };
        return points.first().map_or(Ok(()), |only| scope.fill_ellipse(point(*only), radius, ink));
    };
    let mut path = OwnedPath::new();
    path.move_to(point(*first)).line_to(point(middle(*first, *second)));
    for window in points.windows(3) {
        path.quad_to(point(window[1]), point(middle(window[1], window[2])));
    }
    path.line_to(point(points[points.len() - 1]));
    scope.stroke_path(&path, width, ink, finish)
}

/// A shaft from `from` and, unless it is a plain line, a filled head on `to`.
/// The head takes at most `HEAD_SHARE` of a short arrow's length and keeps
/// its proportions; the shaft ends just inside the head's base.
fn paint_arrow(
    scope: &mut RenderContext<'_>,
    (from, to, line): (StillPoint, StillPoint, bool),
    width: f32,
    ink: Color,
) -> Result<(), RenderError> {
    let head = arrow_head(from, to, width).filter(|_| !line);
    let mut shaft = OwnedPath::new();
    shaft.move_to(point(from));
    let Some([tip, left, right]) = head else {
        shaft.line_to(point(to));
        return scope.stroke_path(&shaft, width, ink, finish(PathCap::Flat, PathJoin::Miter));
    };
    let length = (to.x - from.x).hypot(to.y - from.y);
    let share = (HEAD_SHARE * length / (3.0 * width + 8.0)).min(1.0);
    let shrunk = |wing: StillPoint| StillPoint { x: tip.x + (wing.x - tip.x) * share, y: tip.y + (wing.y - tip.y) * share };
    let (left, right) = (shrunk(left), shrunk(right));
    let base = middle(left, right);
    let reach = (tip.x - base.x).hypot(tip.y - base.y).max(f32::EPSILON);
    let end = StillPoint { x: base.x + (tip.x - base.x) / reach * SHAFT_OVERLAP, y: base.y + (tip.y - base.y) / reach * SHAFT_OVERLAP };
    shaft.line_to(point(end));
    scope.stroke_path(&shaft, width, ink, finish(PathCap::Flat, PathJoin::Miter))?;
    let mut triangle = OwnedPath::new();
    triangle.move_to(point(tip)).line_to(point(left)).line_to(point(right)).close();
    scope.fill_path(&triangle, ink)
}

/// A rectangle's outline with its outer edge on `bounds` and square corners;
/// one the stroke fills is a solid block.
fn paint_rectangle(scope: &mut RenderContext<'_>, bounds: StillRect, width: f32, ink: Color) -> Result<(), RenderError> {
    if bounds.width() <= width || bounds.height() <= width {
        return scope.fill_rectangle(rect(bounds), ink);
    }
    let inner = rect(bounds);
    let half = width / 2.0;
    let corner = |x: f32, y: f32| LogicalPoint { x, y };
    let mut path = OwnedPath::new();
    path.move_to(corner(inner.left + half, inner.top + half))
        .line_to(corner(inner.right - half, inner.top + half))
        .line_to(corner(inner.right - half, inner.bottom - half))
        .line_to(corner(inner.left + half, inner.bottom - half))
        .close();
    scope.stroke_path(&path, width, ink, finish(PathCap::Flat, PathJoin::Miter))
}

/// A step's badge: a flat-top hexagon of the circumradius `radius`.
fn paint_badge(scope: &mut RenderContext<'_>, centre: StillPoint, radius: f32, ink: Color) -> Result<(), RenderError> {
    let corner = |sixth: u8| {
        let angle = f32::from(sixth) * std::f32::consts::FRAC_PI_3;
        LogicalPoint { x: centre.x + radius * angle.cos(), y: centre.y + radius * angle.sin() }
    };
    let mut path = OwnedPath::new();
    path.move_to(corner(0));
    for sixth in 1..6 {
        path.line_to(corner(sixth));
    }
    path.close();
    scope.fill_path(&path, ink)
}

/// A pixelated region: each block of the still's grid inside `bounds` filled
/// with the average of its pixels. A block reaches a device pixel into the
/// next, which the next paints over, so no seam shows between blocks at a
/// zoom that cuts through a pixel; the last of a row or column stops at the
/// region's edge.
fn paint_mosaic(scope: &mut RenderContext<'_>, base: BaseStill<'_>, (bounds, block): (StillRect, u32), thin: f32) -> Result<(), RenderError> {
    let (limit_right, limit_bottom) = (bounds.right.ceil().min(base.size.0 as f32), bounds.bottom.ceil().min(base.size.1 as f32));
    for cell in blocks(base.bgra, base.size.0, base.size.1, bounds, block) {
        if cell.bgra[3] == 0 {
            continue;
        }
        let alpha = f32::from(cell.bgra[3]) / 255.0;
        let straight = |channel: u8| (f32::from(channel) / 255.0 / alpha).min(1.0);
        let colour = Color { red: straight(cell.bgra[2]), green: straight(cell.bgra[1]), blue: straight(cell.bgra[0]), alpha };
        let area = LogicalRect {
            left: cell.left as f32,
            top: cell.top as f32,
            right: (cell.right as f32 + thin).min(limit_right),
            bottom: (cell.bottom as f32 + thin).min(limit_bottom),
        };
        scope.fill_rectangle(area, colour)?;
    }
    Ok(())
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{BaseStill, paint_document};
    use crate::render::{Color, DocumentView, LogicalPoint, LogicalRect, RenderDevice};
    use crate::screen_tools::{Document, MarkKind, Pixel, StillPoint, StillRect};

    const KEY: u64 = 7;
    const SIDE: u32 = 32;

    fn rect(left: f32, top: f32, right: f32, bottom: f32) -> StillRect {
        StillRect { left, top, right, bottom }
    }

    fn ink(red: u8, green: u8, blue: u8) -> Pixel {
        Pixel { red, green, blue }
    }

    /// A still whose left half is white and right half black, uploaded under
    /// `KEY`; its pixels come back.
    fn still(device: &RenderDevice) -> Vec<u8> {
        let pixels = device
            .draw_pixels_sized(SIDE, SIDE, |context| {
                context.fill_rect(LogicalRect { left: 0.0, top: 0.0, right: 16.0, bottom: 32.0 }, Color::from_rgb8(255, 255, 255))?;
                context.fill_rect(LogicalRect { left: 16.0, top: 0.0, right: 32.0, bottom: 32.0 }, Color::from_rgb8(0, 0, 0))
            })
            .expect("a still");
        device.upload_big_image(KEY, &pixels).expect("uploaded");
        pixels.bytes().to_vec()
    }

    /// `document` over the still `bgra` under `view`, in a square of `side` pixels.
    fn paint(device: &RenderDevice, document: &Document, bgra: &[u8], view: DocumentView, side: u32) -> Vec<u8> {
        let base = BaseStill { key: KEY, size: (SIDE, SIDE), bgra };
        let drawn = device.draw_pixels(side, 96, |context| paint_document(context, document, base, view));
        drawn.expect("painted").bytes().to_vec()
    }

    /// The colour of the pixel at `x`, `y` of a picture `width` across, as `[blue, green, red]`.
    fn at(picture: &[u8], width: u32, (x, y): (u32, u32)) -> [u8; 3] {
        let start = ((y * width + x) * 4) as usize;
        [picture[start], picture[start + 1], picture[start + 2]]
    }

    fn document() -> Document {
        Document::new(SIDE, SIDE).expect("a document")
    }

    #[test]
    fn the_base_still_draws_alone_when_the_document_has_no_mark() {
        let device = RenderDevice::new().expect("a render device");
        let bgra = still(&device);
        assert_eq!(paint(&device, &document(), &bgra, DocumentView::IDENTITY, SIDE), bgra);
    }

    #[test]
    fn the_order_is_base_then_pixelation_then_marks_in_order_then_solid_blocks_whatever_was_added_first() {
        let device = RenderDevice::new().expect("a render device");
        let bgra = still(&device);
        let mut document = document();
        // A solid block first, then a rectangle over it, then the pixelation of
        // the whole still, which still lies under both.
        document.add(MarkKind::Solid { bounds: rect(2.0, 2.0, 10.0, 10.0) }, ink(10, 20, 30), 1.0).expect("solid");
        document.add(MarkKind::Rectangle { bounds: rect(4.0, 4.0, 28.0, 28.0) }, ink(255, 0, 0), 2.0).expect("rectangle");
        document.add(MarkKind::Mosaic { bounds: rect(0.0, 0.0, 32.0, 32.0), block: 20 }, ink(0, 0, 0), 1.0).expect("mosaic");
        let drawn = paint(&device, &document, &bgra, DocumentView::IDENTITY, SIDE);
        let pixel = |x, y| at(&drawn, SIDE, (x, y));
        assert_eq!(pixel(5, 5), [30, 20, 10], "the solid block is over the rectangle's corner");
        assert_eq!(pixel(5, 20), [0, 0, 255], "the rectangle's left edge, over the pixelation added after it");
        assert_eq!(pixel(26, 20), [0, 0, 255], "and its right edge");
        assert_eq!(pixel(3, 20), [204, 204, 204], "the pixelation: 16 of 20 columns white, over the white base");
        assert_eq!(pixel(12, 12), [204, 204, 204], "inside the rectangle, the pixelation too");
        assert_eq!(pixel(30, 10), [0, 0, 0], "a cell of black stays black");
    }

    #[test]
    fn a_pixelated_block_is_one_colour_and_leaves_the_base_outside_its_region() {
        let device = RenderDevice::new().expect("a render device");
        let bgra = still(&device);
        let mut document = document();
        document.add(MarkKind::Mosaic { bounds: rect(0.0, 0.0, 20.0, 20.0), block: 20 }, ink(0, 0, 0), 1.0).expect("mosaic");
        let drawn = paint(&device, &document, &bgra, DocumentView::IDENTITY, SIDE);
        assert_eq!(at(&drawn, SIDE, (3, 3)), [204, 204, 204]);
        assert_eq!(at(&drawn, SIDE, (18, 18)), [204, 204, 204], "one cell, one colour, however the base differs under it");
        assert_eq!(at(&drawn, SIDE, (10, 25)), [255, 255, 255], "below the region: the base");
        assert_eq!(at(&drawn, SIDE, (25, 3)), [0, 0, 0], "beside it: the base");
    }

    #[test]
    fn marks_scale_with_the_view_and_a_highlighter_lets_the_base_through() {
        let device = RenderDevice::new().expect("a render device");
        let bgra = still(&device);
        let mut document = document();
        let line = vec![StillPoint { x: 2.0, y: 8.0 }, StillPoint { x: 30.0, y: 8.0 }];
        document.add(MarkKind::Highlighter { points: line }, ink(255, 255, 0), 8.0).expect("highlighter");
        let view = DocumentView { origin: LogicalPoint { x: 0.0, y: 0.0 }, scale: 2.0 };
        let drawn = paint(&device, &document, &bgra, view, 64);
        // At twice the size the stroke lies on rows 8 to 24 of 64.
        let [blue, green, red] = at(&drawn, 64, (20, 16));
        assert!(red == 255 && green == 255 && (150..=156).contains(&blue), "yellow over white at 0.4 leaves blue at 153: {blue}");
        let [blue, green, red] = at(&drawn, 64, (50, 16));
        assert!(blue == 0 && (100..=104).contains(&green) && green == red, "yellow over black at 0.4 is 102: {green}");
        assert_eq!(at(&drawn, 64, (20, 30)), [255, 255, 255], "off the stroke, the base");
    }
}
