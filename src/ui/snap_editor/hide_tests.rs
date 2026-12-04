//! Hide in the editor: the drag that makes a solid block or a pixelated
//! region with the strip's style and block size, and the pixelation's preview
//! lying under the strokes while it is dragged, as it will once added.

// -- Crate Imports --
use super::paint::{BaseStill, Live, paint_scene};
use super::paint_cache::PathCache;
use super::{EditorTarget, EditorView, HideStyle};
use crate::config::{EditorState, EditorTool};
use crate::render::{Color, DocumentView, LogicalPoint, LogicalRect, RenderDevice};
use crate::screen_tools::{Document, Mark, MarkId, MarkKind, Pixel, StillPoint, StillRect};

const KEY: u64 = 31;
const SIDE: u32 = 64;
const RED: Pixel = Pixel { red: 255, green: 0, blue: 0 };

fn rect(left: f32, top: f32, right: f32, bottom: f32) -> StillRect {
    StillRect { left, top, right, bottom }
}

#[test]
fn a_mosaic_in_the_making_paints_under_the_strokes_as_it_will_once_added() {
    let device = RenderDevice::new().expect("a render device");
    let pixels = device
        .draw_pixels_sized(SIDE, SIDE, |context| {
            context.fill_rect(LogicalRect { left: 0.0, top: 0.0, right: SIDE as f32, bottom: SIDE as f32 }, Color::from_rgb8(255, 255, 255))
        })
        .expect("a still");
    device.upload_big_image(KEY, &pixels).expect("uploaded");
    let mut document = Document::new(SIDE, SIDE).expect("a document");
    let line = vec![StillPoint { x: 4.0, y: 32.0 }, StillPoint { x: 60.0, y: 32.0 }];
    document.add(MarkKind::Pen { points: line }, RED, 8.0).expect("stroke");
    let preview = Mark::new(MarkId(0), MarkKind::Mosaic { bounds: rect(0.0, 0.0, 64.0, 64.0), block: 20 }, RED, 1.0);
    let previews = [preview];
    let base = BaseStill { key: KEY, size: (SIDE, SIDE), bgra: pixels.bytes(), scale: 1.0 };
    let live = Live { paths: &mut PathCache::default(), previews: &previews, at_ms: None };
    let drawn = device.draw_pixels(SIDE, 96, |context| paint_scene(context, &document, base, DocumentView::IDENTITY, live));
    let drawn = drawn.expect("painted");
    let start = ((32 * SIDE + 30) * 4) as usize;
    assert_eq!(drawn.bytes()[start..start + 3], [0, 0, 255], "the stroke is over the pixelation in the making");
}

/// A 400 x 300 still at 100 percent in the canvas, its middle (200, 150) under (526.5, 346.5).
fn hiding(style: HideStyle) -> EditorView {
    let mut view = EditorView::restored(&EditorState::default(), (400, 300), 96, true);
    view.zoom.set_canvas(LogicalRect { left: 53.0, top: 85.0, right: 1000.0, bottom: 608.0 });
    view.tool = EditorTool::Hide;
    view.hide = style;
    view
}

fn over(x: f32, y: f32) -> LogicalPoint {
    LogicalPoint { x: 526.5 + x - 200.0, y: 346.5 + y - 150.0 }
}

#[test]
fn a_hide_drag_adds_a_black_solid_block_and_selects_it() {
    let mut view = hiding(HideStyle::Solid);
    let mut document = Document::new(400, 300).expect("a document");
    assert!(view.begin_mark(over(100.0, 50.0)));
    view.drag_mark(over(180.0, 90.0), false);
    let made = view.end_mark(over(180.0, 90.0), false).expect("a block");
    assert_eq!((made.kind.clone(), made.ink), (MarkKind::Solid { bounds: rect(100.0, 50.0, 180.0, 90.0) }, Pixel { red: 0, green: 0, blue: 0 }));
    view.add_mark(&mut document, made);
    assert_eq!((document.marks().len(), view.selection().len(), view.tool), (1, 1, EditorTool::Hide), "the tool stays armed");
}

#[test]
fn a_mosaic_drag_takes_the_block_size_the_strip_holds() {
    for (place, block) in [(0, 8), (1, 12), (2, 20)] {
        let mut view = hiding(HideStyle::Mosaic);
        view.press(Some(EditorTarget::Block(place)));
        view.release(Some(EditorTarget::Block(place)));
        view.begin_mark(over(100.0, 50.0));
        let made = view.end_mark(over(180.0, 90.0), false).expect("a region");
        assert_eq!(made.kind, MarkKind::Mosaic { bounds: rect(100.0, 50.0, 180.0, 90.0), block }, "block place {place}");
    }
    let mut view = hiding(HideStyle::Mosaic);
    view.begin_mark(over(100.0, 50.0));
    assert!(view.end_mark(over(100.5, 50.5), false).is_none(), "a click hides nothing");
}
