//! Hide in the editor: the drag that makes a solid block or a pixelated
//! region with the strip's style and block size, and the pixelation's preview
//! lying under the strokes while it is dragged, as it will once added. Over a
//! recording a hide shows from the playhead for 3 s, as a text mark does,
//! and is neither drawn nor hit outside that span; its mosaic is read from
//! the frame shown, decoded smaller than the picture, on the picture's grid.

// -- Crate Imports --
use super::paint::{BaseStill, Live, paint_scene};
use super::paint_cache::PathCache;
use super::{EditorTarget, EditorView, HideStyle, VideoAsk, VideoView};
use crate::config::{EditorState, EditorTool};
use crate::render::{Color, DocumentView, LogicalPoint, LogicalRect, RenderDevice};
use crate::screen_tools::{Document, Hit, Mark, MarkId, MarkKind, Pixel, StillPoint, StillRect, TimeSpan};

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
    let live = Live { paths: &mut PathCache::default(), previews: &previews, at_ms: None, frame: None };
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

/// A 400 x 300 recording lasting 10 s, laid out as `hiding`, with Hide armed
/// in `style` and the playhead at `playhead_ms`, playing or not.
fn hiding_video(style: HideStyle, (playhead_ms, playing): (u64, bool)) -> (EditorView, Document) {
    let mut view = EditorView::restored_video(&EditorState::default(), (400, 300), 96, VideoView::editing((200, 150), false, true));
    view.zoom.set_canvas(LogicalRect { left: 53.0, top: 85.0, right: 1000.0, bottom: 608.0 });
    view.set_playback((playhead_ms, playing, false), None);
    assert!(view.arm(EditorTool::Hide), "the video's rail offers Hide");
    view.hide = style;
    (view, Document::new_video(400, 300, 10_000).expect("a video"))
}

/// Drag a hide from (100, 50) to (180, 90) of the still and add it.
fn hide_drawn(view: &mut EditorView, document: &mut Document) -> MarkId {
    view.begin_mark(over(100.0, 50.0));
    let made = view.end_mark(over(180.0, 90.0), false).expect("a hide");
    view.add_mark(document, made);
    document.marks().last().expect("added").id
}

#[test]
fn a_hide_over_a_recording_shows_from_the_playhead_for_3_s_held_to_the_end_and_maps_across_a_cut() {
    for style in [HideStyle::Solid, HideStyle::Mosaic] {
        let (mut view, mut document) = hiding_video(style, (2_000, false));
        let id = hide_drawn(&mut view, &mut document);
        let span = TimeSpan::new(2_000, 5_000, 10_000);
        assert_eq!(document.mark(id).expect("kept").span, span, "{style:?}");
        let (mut late, mut late_document) = hiding_video(style, (9_000, false));
        let clamped = hide_drawn(&mut late, &mut late_document);
        assert_eq!(late_document.mark(clamped).expect("kept").span, TimeSpan::new(9_000, 10_000, 10_000), "{style:?}: held to the end");
        document.cut(1_000, 2_500).expect("a cut");
        assert_eq!(document.mark(id).expect("kept").span, span, "a cut never rewrites the span");
        let kept = document.kept().expect("a video");
        assert_eq!(kept.map_span(span.expect("a span")), [TimeSpan { start_ms: 1_000, end_ms: 3_500 }], "{style:?}: its kept part on the output");
    }
}

#[test]
fn a_hide_drawn_while_playing_pauses_first_and_undo_takes_it_back() {
    let (mut view, mut document) = hiding_video(HideStyle::Mosaic, (2_000, true));
    assert_eq!(view.take_video_asks(), [VideoAsk::Pause], "arming Hide pauses");
    let id = hide_drawn(&mut view, &mut document);
    assert_eq!(view.take_video_asks(), [VideoAsk::Pause], "an edit pauses first");
    assert!(matches!(document.mark(id).expect("added").kind, MarkKind::Mosaic { .. }));
    assert!(document.undo() && document.marks().is_empty());
}

#[test]
fn a_hide_outside_its_span_is_neither_hit_nor_drawn() {
    let (mut view, mut document) = hiding_video(HideStyle::Solid, (2_000, false));
    let id = hide_drawn(&mut view, &mut document);
    assert_eq!(view.pick(&document, over(140.0, 70.0)), Some(Hit::Body(id)), "inside its span");
    view.set_playback((6_000, false, false), None);
    assert_eq!(view.pick(&document, over(140.0, 70.0)), None, "after its span");
    view.set_playback((1_999, false, false), None);
    assert_eq!(view.pick(&document, over(140.0, 70.0)), None, "before its span");
    let device = RenderDevice::new().expect("a render device");
    let base = BaseStill { key: u64::MAX, size: (400, 300), bgra: &[], scale: 1.0 };
    let painted = |at_ms: u64| {
        let drawn = device.draw_pixels_sized(400, 300, |context| {
            let live = Live { paths: &mut PathCache::default(), previews: &[], at_ms: Some(at_ms), frame: Some((200, 150)) };
            paint_scene(context, &document, base, DocumentView::IDENTITY, live)
        });
        let drawn = drawn.expect("painted");
        let start = ((70 * 400 + 140) * 4) as usize;
        drawn.bytes()[start + 3]
    };
    assert_eq!((painted(3_000), painted(6_000)), (255, 0), "drawn inside its span only");
}

#[test]
fn a_mosaic_over_a_recording_averages_the_frame_shown_on_the_picture_s_grid() {
    // A 64 x 64 picture whose frame is decoded at 32 x 32, grey 4 x + y.
    let frame: Vec<u8> = (0..32u32).flat_map(|y| (0..32u32).flat_map(move |x| [(4 * x + y) as u8, (4 * x + y) as u8, (4 * x + y) as u8, 255])).collect();
    let mut document = Document::new_video(64, 64, 10_000).expect("a video");
    let span = TimeSpan::new(0, 3_000, 10_000);
    document.add_with_span(MarkKind::Mosaic { bounds: rect(0.0, 0.0, 64.0, 64.0), block: 8 }, Pixel { red: 0, green: 0, blue: 0 }, 1.0, span).expect("a mosaic");
    let device = RenderDevice::new().expect("a render device");
    let base = BaseStill { key: u64::MAX, size: (64, 64), bgra: &frame, scale: 1.0 };
    let drawn = device.draw_pixels(64, 96, |context| {
        let live = Live { paths: &mut PathCache::default(), previews: &[], at_ms: Some(1_000), frame: Some((32, 32)) };
        paint_scene(context, &document, base, DocumentView::IDENTITY, live)
    });
    let drawn = drawn.expect("painted");
    let grey = |x: u32, y: u32| drawn.bytes()[((y * 64 + x) * 4) as usize];
    // Still cell x 8..16, y 0..8 is frame x 4..8, y 0..4: 4 x 5.5 + 1.5 is 23.5, rounds to 24.
    assert_eq!((grey(9, 1), grey(14, 6)), (24, 24));
    // Still cell x 0..8, y 8..16 is frame x 0..4, y 4..8: 4 x 1.5 + 5.5 is 11.5, rounds to 12.
    assert_eq!(grey(3, 12), 12);
}
