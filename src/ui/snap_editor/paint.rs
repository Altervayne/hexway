//! The one routine that paints a document, for the canvas and for an export
//! alike: the base still, then the pixelated regions, then every other mark in
//! the document's order, then the solid blocks over all of them. Marks lie in
//! still pixels and the view says how many DIPs a still pixel takes, so the
//! same marks come out the same at any zoom. It draws into a context it is
//! handed and names neither a window nor the device. The canvas also keeps
//! the marks' paths between frames and paints the mark a drag is making.

// -- Crate Imports --
use super::paint_cache::{MarkPaths, PathCache, point};
use crate::render::{
    Color, DocumentView, Error as RenderError, LogicalPoint, LogicalRect, LogicalSize, PathCap, PathFinish, PathJoin,
    RenderContext, Sampling,
};
use crate::screen_tools::{Document, Mark, MarkId, MarkKind, StillPoint, StillRect, blocks};

/// The opacity of a highlighter's stroke.
const HIGHLIGHT_ALPHA: f32 = 0.40;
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

/// What a canvas paints beside the document: the cache of the marks' paths,
/// and the marks a drag is changing or making, which the document does not
/// hold yet. One with a document mark's id is painted in its place; one with
/// the id 0 is new and lies over the others.
pub struct Live<'a> {
    pub paths: &'a mut PathCache,
    pub previews: &'a [Mark],
}

/// Paint `document` over `base` under `view`: the still's point `0,0` at
/// `view.origin`, a still pixel `view.scale` DIPs across. A mark never takes
/// less than a device pixel. Nothing is kept from one call to the next.
#[cfg_attr(not(test), expect(dead_code, reason = "no export of a document is made yet"))]
pub fn paint_document(
    context: &mut RenderContext<'_>,
    document: &Document,
    base: BaseStill<'_>,
    view: DocumentView,
) -> Result<(), RenderError> {
    paint_scene(context, document, base, view, Live { paths: &mut PathCache::default(), previews: &[] })
}

/// `paint_document` with the paths kept in `live` and its previews in place,
/// as the canvas paints between frames.
pub fn paint_scene(
    context: &mut RenderContext<'_>,
    document: &Document,
    base: BaseStill<'_>,
    view: DocumentView,
    live: Live<'_>,
) -> Result<(), RenderError> {
    let device_pixel = context.dpi_scale().device_pixel();
    let (zoom, thin) = (view.scale / device_pixel, device_pixel / view.scale);
    let whole = LogicalRect { left: 0.0, top: 0.0, right: base.size.0 as f32, bottom: base.size.1 as f32 };
    let Live { paths, previews } = live;
    paths.begin();
    let painted = context.with_document(view, |scope| {
        scope.draw_image_scaled(base.key, whole, whole, Sampling::at_zoom(zoom))?;
        let fresh = |mark: &Mark| MarkPaths::of(mark, mark.width.max(thin));
        for wanted in 0..3 {
            for mark in document.marks().iter().filter(|mark| layer(mark) == wanted) {
                match previews.iter().find(|preview| preview.id == mark.id) {
                    Some(changed) => paint_mark(scope, changed, &fresh(changed), (base, thin))?,
                    None => paint_mark(scope, mark, paths.paths(mark, thin), (base, thin))?,
                }
            }
            // A mark in the making lies over the others, under the solid blocks.
            for making in previews.iter().filter(|preview| preview.id == MarkId(0) && wanted == 1) {
                paint_mark(scope, making, &fresh(making), (base, thin))?;
            }
        }
        Ok(())
    });
    paths.end();
    painted
}

fn rect(bounds: StillRect) -> LogicalRect {
    LogicalRect { left: bounds.left, top: bounds.top, right: bounds.right, bottom: bounds.bottom }
}

fn finish(cap: PathCap, join: PathJoin) -> PathFinish {
    PathFinish { cap, join, miter_limit: MITRE_LIMIT }
}

/// Paint one mark with its `paths`; `thin` is a device pixel in still pixels.
fn paint_mark(
    scope: &mut RenderContext<'_>,
    mark: &Mark,
    paths: &MarkPaths,
    (base, thin): (BaseStill<'_>, f32),
) -> Result<(), RenderError> {
    let ink = Color::from_rgb8(mark.ink.red, mark.ink.green, mark.ink.blue);
    let width = mark.width.max(thin);
    match &mark.kind {
        MarkKind::Pen { points } => paint_stroke(scope, (points, paths), width, ink, finish(PathCap::Round, PathJoin::Round)),
        MarkKind::Highlighter { points } => {
            let wash = ink.with_alpha(HIGHLIGHT_ALPHA);
            paint_stroke(scope, (points, paths), width, wash, finish(PathCap::Square, PathJoin::Round))
        }
        MarkKind::Arrow { .. } => {
            if let Some(shaft) = &paths.stroke {
                scope.stroke_path(shaft, width, ink, finish(PathCap::Flat, PathJoin::Miter))?;
            }
            paths.fill.as_ref().map_or(Ok(()), |head| scope.fill_path(head, ink))
        }
        MarkKind::Rectangle { bounds } => match &paths.stroke {
            Some(outline) => scope.stroke_path(outline, width, ink, finish(PathCap::Flat, PathJoin::Miter)),
            // The stroke fills it: a solid block.
            None => scope.fill_rectangle(rect(*bounds), ink),
        },
        MarkKind::Ellipse { bounds } => {
            // Like a rectangle, the stroke lies inside the bounds; one that fills it is a solid ellipse.
            let centre = LogicalPoint { x: (bounds.left + bounds.right) / 2.0, y: (bounds.top + bounds.bottom) / 2.0 };
            let (across, down) = ((bounds.width() - width) / 2.0, (bounds.height() - width) / 2.0);
            if across <= 0.0 || down <= 0.0 {
                let radii = LogicalSize { width: bounds.width() / 2.0, height: bounds.height() / 2.0 };
                return scope.fill_ellipse(centre, radii, ink);
            }
            scope.stroke_ellipse(centre, LogicalSize { width: across, height: down }, width, ink)
        }
        MarkKind::Step { .. } => paths.fill.as_ref().map_or(Ok(()), |badge| scope.fill_path(badge, ink)),
        MarkKind::Solid { bounds } => scope.fill_rectangle(rect(*bounds), ink),
        MarkKind::Mosaic { bounds, block } => paint_mosaic(scope, base, (*bounds, *block), thin),
        // The canvas has no sized text, so a text mark has no glyphs here.
        MarkKind::Text { .. } => Ok(()),
    }
}

/// A freehand stroke along its smoothed path; one point is a disc.
fn paint_stroke(
    scope: &mut RenderContext<'_>,
    (points, paths): (&[StillPoint], &MarkPaths),
    width: f32,
    ink: Color,
    finish: PathFinish,
) -> Result<(), RenderError> {
    match &paths.stroke {
        Some(path) => scope.stroke_path(path, width, ink, finish),
        None => {
            let radius = LogicalSize { width: width / 2.0, height: width / 2.0 };
            points.first().map_or(Ok(()), |only| scope.fill_ellipse(point(*only), radius, ink))
        }
    }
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
    use super::{BaseStill, Live, paint_document, paint_scene};
    use crate::render::{Color, DocumentView, LogicalPoint, LogicalRect, RenderDevice};
    use crate::screen_tools::{Document, Mark, MarkId, MarkKind, Pixel, StillPoint, StillRect};
    use crate::ui::snap_editor::paint_cache::PathCache;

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
    fn a_preview_with_a_mark_s_id_is_painted_in_its_place_and_one_with_the_id_0_lies_over_the_others() {
        let device = RenderDevice::new().expect("a render device");
        let bgra = still(&device);
        let mut document = document();
        let id = document.add(MarkKind::Solid { bounds: rect(2.0, 2.0, 10.0, 10.0) }, ink(10, 20, 30), 1.0).expect("solid");
        let moved = document.mark(id).expect("kept").moved(16.0, 16.0);
        let fresh = Mark::new(MarkId(0), MarkKind::Rectangle { bounds: rect(4.0, 20.0, 28.0, 30.0) }, ink(255, 0, 0), 2.0);
        let previews = [moved, fresh];
        let base = BaseStill { key: KEY, size: (SIDE, SIDE), bgra: &bgra };
        let live = Live { paths: &mut PathCache::default(), previews: &previews };
        let drawn = device.draw_pixels(SIDE, 96, |context| paint_scene(context, &document, base, DocumentView::IDENTITY, live));
        let drawn = drawn.expect("painted").bytes().to_vec();
        assert_eq!(at(&drawn, SIDE, (5, 5)), [255, 255, 255], "where the block was: the base shows");
        assert_eq!(at(&drawn, SIDE, (22, 12)), [0, 0, 0], "above the moved block: the base");
        assert_eq!(at(&drawn, SIDE, (22, 21)), [30, 20, 10], "the moved block");
        assert_eq!(at(&drawn, SIDE, (4, 25)), [0, 0, 255], "the new rectangle's edge");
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
    fn an_ellipse_s_stroke_stays_inside_its_bounds_and_one_the_stroke_fills_is_solid() {
        let device = RenderDevice::new().expect("a render device");
        let bgra = still(&device);
        let mut document = document();
        document.add(MarkKind::Ellipse { bounds: rect(2.0, 2.0, 30.0, 18.0) }, ink(255, 0, 0), 4.0).expect("ellipse");
        document.add(MarkKind::Ellipse { bounds: rect(4.0, 24.0, 10.0, 30.0) }, ink(255, 0, 0), 6.0).expect("small ellipse");
        let drawn = paint(&device, &document, &bgra, DocumentView::IDENTITY, SIDE);
        let pixel = |x, y| at(&drawn, SIDE, (x, y));
        assert_eq!(pixel(3, 10), [0, 0, 255], "the left of the ring, 2 to 6 in");
        assert_eq!(pixel(15, 3), [0, 0, 255], "and its top");
        assert_eq!(pixel(1, 10), [255, 255, 255], "nothing outside the bounds");
        assert_eq!(pixel(15, 1), [255, 255, 255]);
        assert_eq!(pixel(8, 10), [255, 255, 255], "the hole shows the base");
        assert_eq!(pixel(7, 27), [0, 0, 255], "an ellipse the stroke fills is solid");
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
