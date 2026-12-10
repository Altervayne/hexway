//! The marks an export lays over its frames, painted once for each stretch
//! of output that shows the same marks, through the editor's own paint
//! (`paint_marks`, which paints as `paint_document` does, with no base), on
//! the export thread's render device. One still pixel is one output pixel,
//! and each plate covers only the part of the output its marks reach, a
//! margin around them for the edges' smoothing, so a plate costs little
//! however large the video. A pixelated region is no part of a plate: each
//! stretch hands its regions, in the document's order, to the export, which
//! works them out from every frame's own pixels under the plate.

// -- Std Imports --
use std::sync::Arc;

// -- Crate Imports --
use crate::platform::{ExportMosaic, ExportPlate};
use crate::render::{DocumentView, Error as RenderError, LogicalPoint, RenderDevice};
use crate::screen_tools::{ExportPlan, Mark, MarkId, MarkKind};
use crate::ui::paint_marks;

/// Still pixels a plate reaches past its marks' bounds.
const MARGIN: f32 = 4.0;

/// The plates of `plan` for `marks`, a still pixel to a DIP of the screen
/// the recording was made on being `scale`, painted on `device`.
pub(super) fn paint_plates(device: &RenderDevice, plan: &ExportPlan, marks: &[Arc<Mark>], scale: f32) -> Result<Vec<ExportPlate>, RenderError> {
    let mut plates = Vec::with_capacity(plan.plates.len());
    for span in &plan.plates {
        let Some([left, top, width, height]) = covered(marks, &span.marks, plan.area) else {
            continue;
        };
        let origin = LogicalPoint { x: -((plan.area[0] + left) as f32), y: -((plan.area[1] + top) as f32) };
        let view = DocumentView { origin, ..DocumentView::IDENTITY };
        let pixels = device.draw_pixels_sized(width, height, |context| paint_marks(context, marks, view, scale, span.source_ms))?;
        plates.push(ExportPlate { start: span.start, end: span.end, left, top, pixels });
    }
    Ok(plates)
}

/// The pixelated regions of `plan` for `marks` over a picture `picture`
/// large: for each stretch, each region showing over it, in the document's
/// order, its area held to the picture. Stretches never overlap, so the
/// regions over a frame are one stretch's, in order.
pub(super) fn export_mosaics(plan: &ExportPlan, marks: &[Arc<Mark>], (width, height): (u32, u32)) -> Vec<ExportMosaic> {
    let mut mosaics = Vec::new();
    for span in &plan.plates {
        for mark in marks.iter().filter(|mark| span.marks.contains(&mark.id)) {
            let MarkKind::Mosaic { bounds, block } = mark.kind else {
                continue;
            };
            let (left, top) = (bounds.left.floor().max(0.0) as u32, bounds.top.floor().max(0.0) as u32);
            let (right, bottom) = ((bounds.right.ceil().max(0.0) as u32).min(width), (bounds.bottom.ceil().max(0.0) as u32).min(height));
            if left < right && top < bottom {
                mosaics.push(ExportMosaic { start: span.start, end: span.end, area: [left, top, right - left, bottom - top], block });
            }
        }
    }
    mosaics
}

/// The part of an output of `area` that the marks of `marks` named in
/// `shown` cover, with the margin, from the output's corner: left, top,
/// width and height. None when it lies outside the output or only
/// pixelated regions show, which no plate paints.
fn covered(marks: &[Arc<Mark>], shown: &[MarkId], area: [u32; 4]) -> Option<[u32; 4]> {
    let painted = |mark: &&Arc<Mark>| shown.contains(&mark.id) && !matches!(mark.kind, MarkKind::Mosaic { .. });
    let bounds = marks.iter().filter(painted).map(|mark| mark.bounds());
    let (left, top, right, bottom) = bounds.fold(None, |reach: Option<(f32, f32, f32, f32)>, mark| {
        let (left, top, right, bottom) = reach.unwrap_or((mark.left, mark.top, mark.right, mark.bottom));
        Some((left.min(mark.left), top.min(mark.top), right.max(mark.right), bottom.max(mark.bottom)))
    })?;
    let [origin_x, origin_y, width, height] = area.map(|side| side as f32);
    let from = |edge: f32, origin: f32| (edge - MARGIN - origin).floor().max(0.0);
    let to = |edge: f32, origin: f32, side: f32| (edge + MARGIN - origin).ceil().min(side);
    let (from_x, from_y) = (from(left, origin_x), from(top, origin_y));
    let (to_x, to_y) = (to(right, origin_x, width), to(bottom, origin_y, height));
    (to_x > from_x && to_y > from_y).then_some([from_x as u32, from_y as u32, (to_x - from_x) as u32, (to_y - from_y) as u32])
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::{covered, export_mosaics, paint_plates};
    use crate::platform::ExportMosaic;
    use crate::render::RenderDevice;
    use crate::screen_tools::{ExportPlan, KeptRanges, Mark, MarkId, MarkKind, Pixel, StillRect, TimeSpan, VirtualRect, blocks};

    fn text(id: u32, bounds: StillRect, span: Option<TimeSpan>) -> Arc<Mark> {
        let kind = MarkKind::Text { bounds, text: "Ag".to_owned(), plate: true, wrap: None };
        let mut mark = Mark::new(MarkId(id), kind, Pixel { red: 30, green: 80, blue: 200 }, 16.0);
        mark.span = span;
        Arc::new(mark)
    }

    fn rect(left: f32, top: f32, right: f32, bottom: f32) -> StillRect {
        StillRect { left, top, right, bottom }
    }

    #[test]
    fn a_plate_covers_its_marks_and_a_margin_inside_the_output() {
        let marks = [text(1, rect(110.0, 120.0, 150.0, 140.0), None), text(2, rect(300.0, 10.0, 320.0, 30.0), None)];
        let area = [100, 100, 400, 300];
        assert_eq!(covered(&marks, &[MarkId(1)], area), Some([6, 16, 48, 28]));
        assert_eq!(covered(&marks, &[MarkId(1), MarkId(2)], area), Some([6, 0, 218, 44]), "cut at the output's top");
        assert_eq!(covered(&marks, &[MarkId(2)], [0, 100, 400, 300]), None, "above the output");
        assert_eq!(covered(&marks, &[], area), None);
    }

    #[test]
    fn each_stretch_s_plate_holds_its_own_marks_painted_where_they_lie_on_the_output() {
        let device = RenderDevice::new().expect("a render device");
        let kept = KeptRanges::whole(10_000).expect("a recording");
        let marks = [text(1, rect(110.0, 120.0, 150.0, 140.0), TimeSpan::new(0, 4000, 10_000)), text(2, rect(200.0, 200.0, 260.0, 230.0), TimeSpan::new(5000, 9000, 10_000))];
        let crop = VirtualRect { left: 100, top: 100, right: 500, bottom: 400 };
        let plan = ExportPlan::new(&kept, (1920, 1080), Some(crop), 6_000_000, &marks).expect("a plan");
        let plates = paint_plates(&device, &plan, &marks, 1.0).expect("painted");
        assert_eq!(plates.len(), 2);
        assert_eq!((plates[0].start, plates[0].end, plates[0].left, plates[0].top), (0, 40_000_000, 6, 16));
        assert_eq!((plates[1].start, plates[1].end, plates[1].left, plates[1].top), (50_000_000, 90_000_000, 96, 96));
        let pixel = |index: usize, (x, y): (u32, u32)| {
            let pixels = &plates[index].pixels;
            let start = ((y * pixels.width() + x) * 4) as usize;
            <[u8; 4]>::try_from(&pixels.bytes()[start..start + 4]).expect("a pixel")
        };
        assert_eq!(pixel(0, (0, 0))[3], 0, "the margin is clear");
        assert_eq!(pixel(0, (40, 14)), [200, 80, 30, 255], "the plate's ink, past its text");
        assert_eq!(pixel(1, (7, 19)), [200, 80, 30, 255], "the second mark's plate, before its text");
    }

    /// A hide of `kind` in black, as the Hide tool makes it, over `span`.
    fn hide(id: u32, kind: MarkKind, span: Option<TimeSpan>) -> Arc<Mark> {
        let mut mark = Mark::new(MarkId(id), kind, Pixel { red: 0, green: 0, blue: 0 }, 1.0);
        mark.span = span;
        Arc::new(mark)
    }

    #[test]
    fn a_solid_hide_rides_on_the_plate_in_black_and_a_mosaic_goes_to_the_export_for_each_stretch() {
        let device = RenderDevice::new().expect("a render device");
        let kept = KeptRanges::whole(10_000).expect("a recording");
        let solid = hide(1, MarkKind::Solid { bounds: rect(120.0, 120.0, 160.0, 140.0) }, TimeSpan::new(0, 4000, 10_000));
        let mosaic = hide(2, MarkKind::Mosaic { bounds: rect(110.5, 130.2, 200.0, 180.0), block: 12 }, TimeSpan::new(2000, 6000, 10_000));
        let marks = [solid, mosaic];
        let crop = VirtualRect { left: 100, top: 100, right: 500, bottom: 400 };
        let plan = ExportPlan::new(&kept, (1920, 1080), Some(crop), 6_000_000, &marks).expect("a plan");
        let listed: Vec<(i64, i64, Vec<MarkId>)> = plan.plates.iter().map(|span| (span.start, span.end, span.marks.clone())).collect();
        let stretch = |from: i64, to: i64, ids: &[u32]| (from * 10_000, to * 10_000, ids.iter().map(|id| MarkId(*id)).collect::<Vec<_>>());
        assert_eq!(listed, [stretch(0, 2000, &[1]), stretch(2000, 4000, &[1, 2]), stretch(4000, 6000, &[2])], "the plan lists the hides per stretch");
        let region = |start: i64, end: i64| ExportMosaic { start: start * 10_000, end: end * 10_000, area: [110, 130, 90, 50], block: 12 };
        assert_eq!(export_mosaics(&plan, &marks, (1920, 1080)), [region(2000, 4000), region(4000, 6000)], "in picture pixels, held whole");
        assert_eq!(export_mosaics(&plan, &marks, (150, 150)), [ExportMosaic { area: [110, 130, 40, 20], ..region(2000, 4000) }, ExportMosaic { area: [110, 130, 40, 20], ..region(4000, 6000) }]);
        assert_eq!(covered(&marks, &[MarkId(2)], plan.area), None, "a mosaic alone has no plate");
        let plates = paint_plates(&device, &plan, &marks, 1.0).expect("painted");
        assert_eq!(plates.len(), 2, "the stretch with only the mosaic has none");
        assert_eq!((plates[1].left, plates[1].top, plates[1].pixels.width()), (16, 16, 48), "the mosaic adds nothing to a plate");
        let pixels = &plates[0].pixels;
        let start = ((14 * pixels.width() + 24) * 4) as usize;
        assert_eq!(pixels.bytes()[start..start + 4], [0, 0, 0, 255], "the solid hide is opaque black");
    }

    #[test]
    fn the_export_s_mosaic_of_a_gradient_gives_the_still_editor_s_cells() {
        let (width, height, block) = (64u32, 48u32, 12u32);
        let frame: Vec<u8> = (0..height).flat_map(|y| (0..width).flat_map(move |x| [(3 * x) as u8, (5 * y) as u8, (x + y) as u8, 255])).collect();
        let area = [13, 7, 37, 29];
        // The cells the area touches run from grid line 12 to 60 across and 0 to 36 down.
        let reach = [12u32, 0, 48, 36];
        let pitch = reach[2] as usize * 4;
        let mut read: Vec<u8> = (0..reach[3]).flat_map(|y| {
            let start = ((y * width + reach[0]) * 4) as usize;
            frame[start..start + pitch].to_vec()
        }).collect();
        ExportMosaic { start: 0, end: 1, area, block }.pixelate(&mut read, pitch, reach);
        let cells = blocks(&frame, width, height, rect(13.0, 7.0, 50.0, 36.0), block);
        assert_eq!(cells.len(), 4 * 3);
        for y in 0..reach[3] {
            for x in reach[0]..reach[0] + reach[2] {
                let start = (y * reach[2] + x - reach[0]) as usize * 4;
                let got = &read[start..start + 4];
                match cells.iter().find(|cell| (cell.left..cell.right).contains(&x) && (cell.top..cell.bottom).contains(&y)) {
                    Some(cell) => assert_eq!(got, cell.bgra, "({x}, {y}) shows its cell's mean"),
                    None => assert_eq!(got, &frame[((y * width + x) * 4) as usize..][..4], "({x}, {y}) is outside the area: untouched"),
                }
            }
        }
    }
}
