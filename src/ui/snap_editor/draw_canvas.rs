//! The canvas: the flat base surface the window is cleared to, with faint
//! dots on an 8 DIP pitch in Console, the still on a raised plate with an
//! outline one device pixel outside it and a shadow, the document painted over
//! it and clipped to it, the selection's frames and grips over it, the crop's
//! dim, frame and grips while Crop is armed, and scroll thumbs along the edges
//! the still overflows. With a crop applied only the cropped part shows. The
//! outline, the shadow and the chrome belong to the view, never to the image.

// -- Crate Imports --
use super::EditorView;
use super::crop_draw::draw_crop;
use super::paint::{BaseStill, Live, paint_scene};
use super::select_chrome::draw_chrome;
use super::video::paint_frame;
use crate::config::BarStyle;
use crate::render::theme::{InstrumentPalette, Palette};
use crate::render::{Error as RenderError, Fill,LogicalPoint, LogicalRect, RenderContext, Shadow, Shape};
use crate::screen_tools::Document;

/// The pitch of Console's dots, where the first sits from the canvas's
/// corner, and a dot's side.
const DOT_PITCH: f32 = 8.0;
const DOT_OFFSET: f32 = 3.0;
const DOT_SIDE: f32 = 1.0;
/// A scroll thumb's corner.
const THUMB_RADIUS: f32 = 2.0;

/// What the canvas shows: the document and the still under it.
#[derive(Clone, Copy, Debug)]
pub struct EditorScene<'a> {
    pub document: &'a Document,
    pub base: BaseStill<'a>,
}

fn inflated(rect: LogicalRect, by: f32) -> LogicalRect {
    LogicalRect { left: rect.left - by, top: rect.top - by, right: rect.right + by, bottom: rect.bottom + by }
}

impl EditorView {
    /// Draw the canvas in `canvas`, after taking it as the zoom's room.
    pub(super) fn draw_canvas(
        &mut self,
        context: &mut RenderContext<'_>,
        (palette, instrument, style): (&Palette, &InstrumentPalette, BarStyle),
        canvas: LogicalRect,
        scene: &EditorScene<'_>,
    ) -> Result<(), RenderError> {
        self.zoom.set_canvas(canvas);
        self.show_area();
        let scale = context.dpi_scale();
        let (placement, still) = (self.zoom.placement(), scale.snap_rect(self.zoom.still_rect()));
        let thumbs = self.zoom.thumbs();
        let previews = self.live_marks(scene.document);
        let chrome = self.chrome(scene.document, &previews);
        let cropping = self.crop_chrome();
        let (frame, at_ms) = (self.frame_size(), self.now_ms());
        // With a crop applied no unseen mark's chrome shows: it stops at the still.
        let clip = if self.cropped() { still } else { canvas };
        let paths = &mut self.paths;
        context.with_clip(canvas, |context| {
            if style == BarStyle::Console {
                // Dots round the still only: it covers the rest.
                let grid = (LogicalPoint { x: canvas.left + DOT_OFFSET, y: canvas.top + DOT_OFFSET }, DOT_PITCH, DOT_SIDE);
                let bands = [
                    LogicalRect { bottom: still.top, ..canvas },
                    LogicalRect { top: still.bottom, ..canvas },
                    LogicalRect { top: still.top, right: still.left, bottom: still.bottom, ..canvas },
                    LogicalRect { left: still.right, top: still.top, bottom: still.bottom, ..canvas },
                ];
                for band in bands {
                    context.fill_dots(band, grid, palette.texture_dot)?;
                }
            }
            let plate = Shape::Rect(still);
            let shadow = Shadow { offset: LogicalPoint { x: 0.0, y: 4.0 }, blur: 16.0, color: palette.shadow_key };
            context.draw_shadow_in_clips(&[plate], shadow)?;
            context.fill_shape(&plate, Fill::Solid(palette.surface_raised))?;
            let live = Live { paths, previews: &previews, at_ms, frame };
            // A video's frame goes under the marks, scaled over the whole picture.
            context.with_clip(still, |context| {
                let base = paint_frame(context, (scene.base, frame), placement)?;
                paint_scene(context, scene.document, base, placement, live)
            })?;
            context.outline_shape(&Shape::Rect(inflated(still, scale.device_pixel())), palette.stroke_strong)?;
            context.with_clip(clip, |context| draw_chrome(context, palette, placement, &chrome))?;
            if let Some((rect, size)) = cropping {
                draw_crop(context, (instrument, style), (placement, still, canvas), (rect, size))?;
            }
            for thumb in [thumbs.vertical, thumbs.horizontal].into_iter().flatten() {
                context.fill_shape(&Shape::RoundedRect { bounds: thumb, radius: THUMB_RADIUS }, Fill::Solid(palette.stroke_strong))?;
            }
            Ok(())
        })
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::EditorScene;
    use crate::config::{BarStyle, EditorState};
    use crate::render::theme::{InstrumentPalette, Palette};
    use crate::render::{Color, DocumentView, LogicalRect, RenderDevice};
    use crate::screen_tools::{Document, MarkKind, Pixel, StillPoint, StillRect};
    use crate::ui::snap_editor::paint::{BaseStill, paint_document};
    use crate::ui::snap_editor::EditorView;

    const KEY: u64 = 3;
    const STILL: (u32, u32) = (96, 64);
    const SIDE: u32 = 300;

    fn ink(red: u8, green: u8, blue: u8) -> Pixel {
        Pixel { red, green, blue }
    }

    /// A still of coloured stripes, uploaded under `KEY`, and a document with
    /// a mark of most kinds over it.
    fn scene_parts(device: &RenderDevice) -> (Vec<u8>, Document) {
        let pixels = device
            .draw_pixels_sized(STILL.0, STILL.1, |context| {
                for stripe in 0..8u8 {
                    let left = f32::from(stripe) * 12.0;
                    let colour = Color::from_rgb8(30 * stripe, 255 - 30 * stripe, 90 + 10 * stripe);
                    context.fill_rect(LogicalRect { left, top: 0.0, right: left + 12.0, bottom: 64.0 }, colour)?;
                }
                Ok(())
            })
            .expect("a still");
        device.upload_big_image(KEY, &pixels).expect("uploaded");
        let mut document = Document::new(STILL.0, STILL.1).expect("a document");
        let rect = |left, top, right, bottom| StillRect { left, top, right, bottom };
        let kinds = [
            MarkKind::Rectangle { bounds: rect(6.0, 6.0, 50.0, 30.0) },
            MarkKind::Ellipse { bounds: rect(40.0, 20.0, 90.0, 60.0) },
            MarkKind::Arrow { from: StillPoint { x: 8.0, y: 56.0 }, to: StillPoint { x: 60.0, y: 36.0 }, line: false },
            MarkKind::Pen { points: vec![StillPoint { x: 4.0, y: 4.0 }, StillPoint { x: 30.0, y: 14.0 }, StillPoint { x: 70.0, y: 8.0 }] },
            MarkKind::Highlighter { points: vec![StillPoint { x: 10.0, y: 40.0 }, StillPoint { x: 80.0, y: 44.0 }] },
            MarkKind::Step { centre: StillPoint { x: 80.0, y: 12.0 } },
            MarkKind::Mosaic { bounds: rect(20.0, 10.0, 70.0, 50.0), block: 8 },
            MarkKind::Solid { bounds: rect(2.0, 50.0, 14.0, 62.0) },
        ];
        for (index, kind) in kinds.into_iter().enumerate() {
            let width = if matches!(kind, MarkKind::Highlighter { .. }) { 10.0 } else { 3.0 };
            document.add(kind, ink(220, 40 + index as u8 * 20, 30), width).expect("a mark");
        }
        (pixels.bytes().to_vec(), document)
    }

    fn view() -> EditorView {
        EditorView::restored(&EditorState::default(), STILL, 96, true)
    }

    const WHOLE: LogicalRect = LogicalRect { left: 0.0, top: 0.0, right: SIDE as f32, bottom: SIDE as f32 };

    /// The canvas drawn alone in `area` of a `SIDE` square at 96 DPI.
    fn canvas_in(device: &RenderDevice, (style, area): (BarStyle, LogicalRect), view: &mut EditorView, parts: &(Vec<u8>, Document)) -> Vec<u8> {
        let base = BaseStill { key: KEY, size: STILL, bgra: &parts.0, scale: 1.0 };
        let scene = EditorScene { document: &parts.1, base };
        let drawn = device.draw_pixels(SIDE, 96, |context| view.draw_canvas(context, (&Palette::CORRIDOR, &InstrumentPalette::new(Palette::CORRIDOR), style), area, &scene));
        drawn.expect("the canvas").bytes().to_vec()
    }

    fn canvas(device: &RenderDevice, style: BarStyle, view: &mut EditorView, parts: &(Vec<u8>, Document)) -> Vec<u8> {
        canvas_in(device, (style, WHOLE), view, parts)
    }

    fn at(picture: &[u8], x: u32, y: u32) -> [u8; 4] {
        let start = ((y * SIDE + x) * 4) as usize;
        [picture[start], picture[start + 1], picture[start + 2], picture[start + 3]]
    }

    #[test]
    fn the_canvas_at_100_percent_is_the_export_pixel_for_pixel_within_the_tiling_tolerance() {
        let device = RenderDevice::new().expect("a render device");
        let parts = scene_parts(&device);
        let mut view = view();
        let drawn = canvas(&device, BarStyle::Premium, &mut view, &parts);
        assert_eq!(view.zoom.percent(), 100);
        let still = view.zoom.still_rect();
        let (left, top) = (still.left as u32, still.top as u32);
        let base = BaseStill { key: KEY, size: STILL, bgra: &parts.0, scale: 1.0 };
        let export = device
            .draw_pixels_sized(STILL.0, STILL.1, |context| paint_document(context, &parts.1, base, DocumentView::IDENTITY))
            .expect("the export");
        // One renderer and one tile: the canvas and the export agree to one level.
        let mut differing = 0;
        let mut largest = 0;
        for y in 0..STILL.1 {
            for x in 0..STILL.0 {
                let on_canvas = at(&drawn, left + x, top + y);
                let start = ((y * STILL.0 + x) * 4) as usize;
                let exported = &export.bytes()[start..start + 4];
                let most = on_canvas.iter().zip(exported).map(|(first, second)| first.abs_diff(*second)).max().unwrap_or(0);
                differing += usize::from(most > 1);
                largest = largest.max(most);
            }
        }
        assert_eq!(differing, 0, "{differing} of {} pixels differ by more than a level", STILL.0 * STILL.1);
        assert!(largest <= 1, "a pixel differs by {largest}");
    }

    #[test]
    fn the_still_stands_on_the_canvas_with_an_outline_outside_it_and_nothing_of_either_in_the_image() {
        let device = RenderDevice::new().expect("a render device");
        let parts = scene_parts(&device);
        let mut view = view();
        let drawn = canvas(&device, BarStyle::Premium, &mut view, &parts);
        let still = view.zoom.still_rect();
        let (left, top) = (still.left as u32, still.top as u32);
        let outline = at(&drawn, left - 1, top + 5);
        assert!(outline[3] > 0, "the outline's pixel is drawn: {outline:?}");
        assert_eq!(at(&drawn, left, top + 5)[3], 255, "the image starts at the still's corner and covers its plate");
        assert_ne!(at(&drawn, left, top + 5), outline, "the image's own first column is not the outline");
        assert_eq!(at(&drawn, 2, 2), [0, 0, 0, 0], "Premium has no dots, and the shadow is far from the corner");
    }

    #[test]
    fn console_adds_its_dots_round_the_still_and_never_over_it() {
        let device = RenderDevice::new().expect("a render device");
        let parts = scene_parts(&device);
        let (mut premium, mut console) = (view(), view());
        let flat = canvas(&device, BarStyle::Premium, &mut premium, &parts);
        let dotted = canvas(&device, BarStyle::Console, &mut console, &parts);
        assert_eq!(at(&flat, 3, 3), [0, 0, 0, 0]);
        assert!(at(&dotted, 3, 3)[3] > 0, "a dot 3 in from the canvas's corner");
        assert_eq!(at(&dotted, 4, 3), [0, 0, 0, 0], "and none beside it");
        assert_eq!(at(&dotted, 11, 3), at(&dotted, 3, 3), "the next one, 8 on");
        let still = console.zoom.still_rect();
        let inside = (still.left as u32 + 3, still.top as u32 + 3);
        assert_eq!(at(&dotted, inside.0, inside.1), at(&flat, inside.0, inside.1), "no dot over the image");
    }

    #[test]
    fn a_zoomed_still_fills_its_canvas_and_never_draws_past_it_and_shows_its_thumbs() {
        let device = RenderDevice::new().expect("a render device");
        let parts = scene_parts(&device);
        let room = LogicalRect { left: 50.0, top: 50.0, right: 250.0, bottom: 250.0 };
        let mut view = view();
        view.zoom.set_canvas(room);
        view.zoom.zoom_to(8.0, None);
        let drawn = canvas_in(&device, (BarStyle::Premium, room), &mut view, &parts);
        assert_eq!(view.zoom.percent(), 800);
        assert_eq!(at(&drawn, 150, 150)[3], 255, "the still fills the room");
        assert_eq!(at(&drawn, 55, 55)[3], 255, "to its corner");
        assert_eq!(at(&drawn, 40, 150), [0, 0, 0, 0], "and no further: the room clips the shadow and the image");
        assert_eq!(at(&drawn, 150, 260), [0, 0, 0, 0]);
        let thumbs = view.zoom.thumbs();
        let (vertical, horizontal) = (thumbs.vertical.expect("vertical"), thumbs.horizontal.expect("horizontal"));
        assert_eq!((vertical.right, horizontal.bottom), (246.0, 246.0), "4 in from the room's edges");
    }
}
