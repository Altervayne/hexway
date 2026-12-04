//! The one routine that paints a document, for the canvas and for an export
//! alike: the base still, then the pixelated regions, then every other mark in
//! the document's order, then the solid blocks over all of them. Marks lie in
//! still pixels and the view says how many DIPs a still pixel takes, so the
//! same marks come out the same at any zoom. It draws into a context it is
//! handed and names neither a window nor the device. The canvas also keeps
//! the marks' paths between frames and paints the mark a drag is making. An
//! export of a recording paints the marks alone, with no base, only those
//! showing at a moment of the recording.

// -- Std Imports --
use std::sync::Arc;

// -- Crate Imports --
use super::paint_cache::{MarkPaths, PathCache, point, text_inset};
use crate::render::theme::{Palette, Rgb8, contrast_ratio, label_colour_on};
use crate::render::{
    Color, DocumentView, Error as RenderError, LogicalPoint, LogicalRect, LogicalSize, PathCap, PathFinish, PathJoin,
    RenderContext, Sampling, SizedLayout,
};
use crate::screen_tools::{Document, Mark, MarkId, MarkKind, StillPoint, StillRect, blocks};

/// The opacity of a highlighter's stroke.
const HIGHLIGHT_ALPHA: f32 = 0.40;
/// The miter limit of a rectangle's corners.
const MITRE_LIMIT: f32 = 4.0;
/// A step's number, in radii of its badge: 0.52 of the badge across, and
/// smaller with three digits.
const NUMBER_SIZE: f32 = 1.04;
const LONG_NUMBER_SIZE: f32 = 0.72;

/// The still the marks lie on: its key on the device, its size, its
/// premultiplied BGRA pixels, which a pixelated region averages, and its
/// still pixels to a DIP of the screen it was taken on, which a text's plate
/// is measured in.
#[derive(Clone, Copy, Debug)]
pub struct BaseStill<'a> {
    pub key: u64,
    pub size: (u32, u32),
    pub bgra: &'a [u8],
    pub scale: f32,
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
    /// The moment of a recording the canvas shows: a mark that does not show
    /// then is left out. None paints every mark, as a still does.
    pub at_ms: Option<u64>,
}

/// What the marks are painted over.
#[derive(Clone, Copy)]
enum Ground<'a> {
    /// A still, drawn first, whose pixels a pixelated region averages.
    Still(BaseStill<'a>),
    /// Nothing: only the marks showing at `source_ms` of a recording, a
    /// pixelated region left out for want of pixels; `scale` as a still's.
    Clear { scale: f32, source_ms: u64 },
}

/// Paint `document` over `base` under `view`: the still's point `0,0` at
/// `view.origin`, a still pixel `view.scale` DIPs across. A mark never takes
/// less than a device pixel. Nothing is kept from one call to the next.
pub fn paint_document(
    context: &mut RenderContext<'_>,
    document: &Document,
    base: BaseStill<'_>,
    view: DocumentView,
) -> Result<(), RenderError> {
    paint_scene(context, document, base, view, Live { paths: &mut PathCache::default(), previews: &[], at_ms: None })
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
    paint_over(context, document.marks(), Ground::Still(base), view, live)
}

/// Paint only those of `marks`, in a document's order, that show at
/// `source_ms` of a recording, with nothing under them, as `paint_document`
/// paints them: the marks an export lays over its frames. `scale` is a
/// still pixel to a DIP of the screen the recording was made on.
pub fn paint_marks(context: &mut RenderContext<'_>, marks: &[Arc<Mark>], view: DocumentView, scale: f32, source_ms: u64) -> Result<(), RenderError> {
    let live = Live { paths: &mut PathCache::default(), previews: &[], at_ms: None };
    paint_over(context, marks, Ground::Clear { scale, source_ms }, view, live)
}

fn paint_over(context: &mut RenderContext<'_>, marks: &[Arc<Mark>], ground: Ground<'_>, view: DocumentView, live: Live<'_>) -> Result<(), RenderError> {
    let device_pixel = context.dpi_scale().device_pixel();
    let (zoom, thin) = (view.scale / device_pixel, device_pixel / view.scale);
    let base = match ground {
        Ground::Still(base) => base,
        Ground::Clear { scale, .. } => BaseStill { key: 0, size: (0, 0), bgra: &[], scale },
    };
    let Live { paths, previews, at_ms } = live;
    let shown = |mark: &Mark| match ground {
        Ground::Still(_) => at_ms.is_none_or(|ms| mark.shows_at(ms)),
        Ground::Clear { source_ms, .. } => mark.shows_at(source_ms) && layer(mark) != 0,
    };
    let whole = LogicalRect { left: 0.0, top: 0.0, right: base.size.0 as f32, bottom: base.size.1 as f32 };
    paths.begin();
    let painted = context.with_document(view, |scope| {
        if let Ground::Still(_) = ground {
            scope.draw_image_scaled(base.key, whole, whole, Sampling::at_zoom(zoom))?;
        }
        let fresh = |scope: &RenderContext<'_>, mark: &Mark| {
            MarkPaths::of(mark, mark.width.max(thin), base.scale).laid_out(mark, &scope.measure_context())
        };
        // A step's number is its place among the steps in the document's order.
        let label = |paths: &mut PathCache, scope: &RenderContext<'_>, mark: &Mark, number: u32| {
            let share = if number > 99 { LONG_NUMBER_SIZE } else { NUMBER_SIZE };
            if mark.is_step() { paths.number(number, mark.width * share, &scope.measure_context()) } else { None }
        };
        let mut steps = 0;
        for wanted in 0..3 {
            for mark in marks.iter().filter(|mark| layer(mark) == wanted) {
                steps += u32::from(mark.is_step());
                if !shown(mark) {
                    continue;
                }
                let number = label(paths, scope, mark, steps);
                match previews.iter().find(|preview| preview.id == mark.id) {
                    Some(changed) => {
                        let built = fresh(scope, changed);
                        paint_mark(scope, changed, &built, (base, thin, number.as_ref()))?;
                    }
                    None => {
                        let built = paths.paths(mark, (thin, base.scale), &scope.measure_context());
                        paint_mark(scope, mark, built, (base, thin, number.as_ref()))?;
                    }
                }
            }
            // A mark in the making lies over the others of its layer.
            for making in previews.iter().filter(|preview| preview.id == MarkId(0) && wanted == layer(preview)) {
                let (built, number) = (fresh(scope, making), label(paths, scope, making, steps + 1));
                paint_mark(scope, making, &built, (base, thin, number.as_ref()))?;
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

/// The colour text takes on a plate of `ink`: the palette's text or its
/// surface, whichever reads on it, else whichever reads better.
pub(super) fn label_on(ink: Color) -> Color {
    let palette = &Palette::CORRIDOR;
    label_colour_on(ink, palette).unwrap_or_else(|| {
        let ratio = |text: Color| contrast_ratio(Rgb8::from_color(ink), Rgb8::from_color(text));
        if ratio(palette.text_primary) >= ratio(palette.surface_base) { palette.text_primary } else { palette.surface_base }
    })
}

/// Paint one mark with its `paths`; `thin` is a device pixel in still pixels,
/// and `number` a step's number laid out.
fn paint_mark(
    scope: &mut RenderContext<'_>,
    mark: &Mark,
    paths: &MarkPaths,
    (base, thin, number): (BaseStill<'_>, f32, Option<&SizedLayout>),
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
        MarkKind::Step { centre } => {
            if let Some(badge) = &paths.fill {
                scope.fill_path(badge, ink)?;
            }
            number.map_or(Ok(()), |number| paint_number(scope, *centre, number, ink))
        }
        MarkKind::Solid { bounds } => scope.fill_rectangle(rect(*bounds), ink),
        MarkKind::Mosaic { bounds, block } => paint_mosaic(scope, base, (*bounds, *block), thin),
        MarkKind::Text { bounds, plate, .. } => {
            if let Some(back) = &paths.fill {
                scope.fill_path(back, ink)?;
            }
            let (across, down) = text_inset(base.scale, *plate);
            let colour = if *plate { label_on(ink) } else { ink };
            let at = LogicalPoint { x: bounds.left + across, y: bounds.top + down };
            paths.text.as_ref().map_or(Ok(()), |layout| scope.draw_sized_layout(layout, at, colour))
        }
    }
}

/// A step's `number`, centred on its badge about `centre`.
fn paint_number(scope: &mut RenderContext<'_>, centre: StillPoint, number: &SizedLayout, ink: Color) -> Result<(), RenderError> {
    let extent = number.extent;
    let at = LogicalPoint { x: centre.x - extent.width / 2.0, y: centre.y - extent.height / 2.0 };
    scope.draw_sized_layout(number, at, label_on(ink))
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
    use super::{BaseStill, Live, paint_document, paint_marks, paint_scene};
    use crate::render::{Color, DocumentView, LogicalPoint, LogicalRect, RenderDevice};
    use crate::screen_tools::{Document, Mark, MarkId, MarkKind, Pixel, StillPoint, StillRect, TimeSpan};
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
        paint_taken_at(device, document, (bgra, 1.0), view, side)
    }

    /// `paint` of a still taken at `scale`.
    fn paint_taken_at(device: &RenderDevice, document: &Document, (bgra, scale): (&[u8], f32), view: DocumentView, side: u32) -> Vec<u8> {
        let base = BaseStill { key: KEY, size: (SIDE, SIDE), bgra, scale };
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
        let base = BaseStill { key: KEY, size: (SIDE, SIDE), bgra: &bgra, scale: 1.0 };
        let live = Live { paths: &mut PathCache::default(), previews: &previews, at_ms: None };
        let drawn = device.draw_pixels(SIDE, 96, |context| paint_scene(context, &document, base, DocumentView::IDENTITY, live));
        let drawn = drawn.expect("painted").bytes().to_vec();
        assert_eq!(at(&drawn, SIDE, (5, 5)), [255, 255, 255], "where the block was: the base shows");
        assert_eq!(at(&drawn, SIDE, (22, 12)), [0, 0, 0], "above the moved block: the base");
        assert_eq!(at(&drawn, SIDE, (22, 21)), [30, 20, 10], "the moved block");
        assert_eq!(at(&drawn, SIDE, (4, 25)), [0, 0, 255], "the new rectangle's edge");
    }

    #[test]
    fn the_canvas_over_a_recording_leaves_out_a_mark_outside_its_span_and_a_still_shows_every_mark() {
        let device = RenderDevice::new().expect("a render device");
        let bgra = still(&device);
        let mut document = document();
        let (early, late) = (TimeSpan::new(0, 100, 1000), TimeSpan::new(100, 200, 1000));
        document.add_with_span(MarkKind::Solid { bounds: rect(2.0, 2.0, 10.0, 10.0) }, ink(10, 20, 30), 1.0, early).expect("early");
        document.add_with_span(MarkKind::Solid { bounds: rect(20.0, 2.0, 30.0, 10.0) }, ink(200, 0, 0), 1.0, late).expect("late");
        let base = BaseStill { key: KEY, size: (SIDE, SIDE), bgra: &bgra, scale: 1.0 };
        let painted = |at_ms| {
            let live = Live { paths: &mut PathCache::default(), previews: &[], at_ms };
            let drawn = device.draw_pixels(SIDE, 96, |context| paint_scene(context, &document, base, DocumentView::IDENTITY, live));
            drawn.expect("painted").bytes().to_vec()
        };
        let (first, second, every) = (painted(Some(50)), painted(Some(150)), painted(None));
        assert_eq!((at(&first, SIDE, (5, 5)), at(&first, SIDE, (25, 5))), ([30, 20, 10], [0, 0, 0]), "only the early one");
        assert_eq!((at(&second, SIDE, (5, 5)), at(&second, SIDE, (25, 5))), ([255, 255, 255], [0, 0, 200]), "only the late one");
        assert_eq!((at(&every, SIDE, (5, 5)), at(&every, SIDE, (25, 5))), ([30, 20, 10], [0, 0, 200]), "no moment: every mark");
    }

    #[test]
    fn marks_alone_paint_on_nothing_and_only_those_showing_at_the_moment() {
        let device = RenderDevice::new().expect("a render device");
        let mut document = document();
        let (early, late) = (TimeSpan::new(0, 100, 1000), TimeSpan::new(100, 200, 1000));
        document.add_with_span(MarkKind::Solid { bounds: rect(2.0, 2.0, 10.0, 10.0) }, ink(10, 20, 30), 1.0, early).expect("early");
        document.add_with_span(MarkKind::Solid { bounds: rect(20.0, 2.0, 30.0, 10.0) }, ink(200, 0, 0), 1.0, late).expect("late");
        let painted = |ms: u64| {
            let drawn = device.draw_pixels(SIDE, 96, |context| paint_marks(context, document.marks(), DocumentView::IDENTITY, 1.0, ms));
            drawn.expect("painted").bytes().to_vec()
        };
        let pixel = |picture: &[u8], (x, y): (u32, u32)| {
            let start = ((y * SIDE + x) * 4) as usize;
            [picture[start], picture[start + 1], picture[start + 2], picture[start + 3]]
        };
        let at_50 = painted(50);
        assert_eq!(pixel(&at_50, (5, 5)), [30, 20, 10, 255], "the early block shows");
        assert_eq!(pixel(&at_50, (25, 5))[3], 0, "the late one does not yet");
        assert_eq!(pixel(&at_50, (15, 20)), [0, 0, 0, 0], "nothing is drawn under the marks");
        let at_150 = painted(150);
        assert_eq!(pixel(&at_150, (5, 5))[3], 0, "the early block has ended");
        assert_eq!(pixel(&at_150, (25, 5)), [0, 0, 200, 255]);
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

    #[test]
    fn a_step_badge_shows_its_place_among_the_steps_in_a_colour_unlike_its_ink() {
        let device = RenderDevice::new().expect("a render device");
        let bgra = still(&device);
        let blue = ink(30, 80, 200);
        let badge = |document: &mut Document| document.add(MarkKind::Step { centre: StillPoint { x: 16.0, y: 16.0 } }, blue, 14.0).expect("a step");
        let mut first = document();
        badge(&mut first);
        let mut second = document();
        second.add(MarkKind::Step { centre: StillPoint { x: 3.0, y: 3.0 } }, blue, 3.0).expect("an earlier step");
        badge(&mut second);
        let patch = |document: &Document| {
            let drawn = paint(&device, document, &bgra, DocumentView::IDENTITY, SIDE);
            (10..23).flat_map(|y| (11..21).map(move |x| (x, y))).map(|place| at(&drawn, SIDE, place)).collect::<Vec<[u8; 3]>>()
        };
        let (one, two) = (patch(&first), patch(&second));
        let unlike_ink = |patch: &[[u8; 3]]| patch.iter().filter(|pixel| pixel.iter().zip([200, 80, 30]).any(|(got, ink)| got.abs_diff(ink) > 60)).count();
        assert!(unlike_ink(&one) > 10 && unlike_ink(&two) > 10, "a number is drawn on each badge: {} {}", unlike_ink(&one), unlike_ink(&two));
        assert_ne!(one, two, "the second badge in order shows 2, not 1");
    }

    #[test]
    fn text_sits_6_by_3_capture_dips_into_its_plate_in_a_readable_colour_and_bare_text_is_drawn_in_its_ink() {
        let device = RenderDevice::new().expect("a render device");
        let bgra = still(&device);
        let blue = ink(30, 80, 200);
        let text = |plate: bool| MarkKind::Text { bounds: rect(1.0, 4.0, 31.0, 28.0), text: "W\nW".to_owned(), plate, wrap: None };
        let mut plated = document();
        plated.add(text(true), blue, 8.0).expect("text on a plate");
        let mut bare = document();
        bare.add(text(false), blue, 8.0).expect("bare text");
        let on_plate = paint(&device, &plated, &bgra, DocumentView::IDENTITY, SIDE);
        let (doubled, alone) = (paint_taken_at(&device, &plated, (&bgra, 2.0), DocumentView::IDENTITY, SIDE), paint(&device, &bare, &bgra, DocumentView::IDENTITY, SIDE));
        // Clear of the plate's rounded corners, 8 still pixels round at 200 percent.
        let area = || (5..27).flat_map(|y| (6..31).map(move |x| (x, y)));
        assert_eq!(at(&on_plate, SIDE, (28, 16)), [200, 80, 30], "the plate fills the bounds in the ink");
        assert_eq!(at(&alone, SIDE, (28, 16)), [0, 0, 0], "no plate: the base's black half past the text");
        let bluish = |pixel: [u8; 3]| u16::from(pixel[0]) > u16::from(pixel[2]) + 60;
        let light = |pixel: [u8; 3]| pixel.iter().all(|channel| *channel > 120) && !bluish(pixel);
        let first_x = |picture: &[u8]| area().filter(|place| light(at(picture, SIDE, *place))).map(|(x, _)| x).min().expect("the label colour shows");
        let first_y = |picture: &[u8]| area().filter(|place| light(at(picture, SIDE, *place))).map(|(_, y)| y).min().expect("the label colour shows");
        assert!((7..=8).contains(&first_x(&on_plate)), "6 in from the plate's left edge at 1: {}", first_x(&on_plate));
        assert_eq!(first_x(&doubled) - first_x(&on_plate), 6, "12 still pixels in on a capture at 200 percent");
        assert_eq!(first_y(&doubled) - first_y(&on_plate), 3, "and 6 down instead of 3");
        assert!(area().any(|place| bluish(at(&alone, SIDE, place))), "bare text is drawn in its ink");
    }
}
