//! What a drawing tool paints with: the width each thickness gives a mark,
//! in still pixels, the ink the strip holds, and the mark a drag makes, as a
//! preview while it lasts and as what the document takes when it ends. The
//! strip's thicknesses are in the capture's DIPs, so a medium arrow weighs
//! the same on a 100 and a 200 percent screen: still pixels are the DIPs
//! times the scale the capture was taken at.

// -- Crate Imports --
use super::{EditorView, HideStyle};
use crate::config::EditorTool;
use crate::render::theme::ink_colours::ORANGE;
use crate::screen_tools::{BLOCK_SIZES, Mark, MarkId, MarkKind, Pixel, Refusal};

/// The widths of the three thicknesses, in DIPs: pen, arrow, rectangle and
/// ellipse; the highlighter; a step badge across its corners; and text.
const STROKE_WIDTHS: [f32; 3] = [2.0, 4.0, 8.0];
const HIGHLIGHTER_WIDTHS: [f32; 3] = [12.0, 20.0, 32.0];
const BADGE_ACROSS: [f32; 3] = [20.0, 28.0, 36.0];
const TEXT_SIZES: [f32; 3] = [14.0, 20.0, 32.0];

/// A hidden region has no ink: its block is black, and its width unused.
const HIDE_INK: Pixel = Pixel { red: 0, green: 0, blue: 0 };

/// Whether a press on the canvas with `tool` draws a mark.
pub fn draws(tool: EditorTool) -> bool {
    matches!(
        tool,
        EditorTool::Pen
            | EditorTool::Highlighter
            | EditorTool::Arrow
            | EditorTool::Rectangle
            | EditorTool::Ellipse
            | EditorTool::Step
            | EditorTool::Hide
    )
}

/// The width of a mark of `tool` at thickness `place` (0 thin to 2 thick)
/// from a capture taken at `scale`: a stroke's width, a badge's radius, a
/// text's size.
pub fn thickness_width(tool: EditorTool, place: usize, scale: f32) -> f32 {
    let place = place.min(2);
    match tool {
        EditorTool::Highlighter => HIGHLIGHTER_WIDTHS[place] * scale,
        EditorTool::Step => BADGE_ACROSS[place] / 2.0 * scale,
        EditorTool::Text => TEXT_SIZES[place] * scale,
        _ => STROKE_WIDTHS[place] * scale,
    }
}

/// A mark a drag finished, as the document takes it.
#[derive(Clone, Debug, PartialEq)]
pub struct NewMark {
    pub kind: MarkKind,
    pub ink: Pixel,
    pub width: f32,
}

/// A line the status bar shows after a drag that made no mark, until the
/// next drag starts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MarkNote {
    NoMoreMarks,
    NoMoreSteps,
    /// Cut would have taken the whole recording.
    CutAll,
}

impl EditorView {
    /// The document refused a mark: the status bar says so when the reason
    /// is a cap. Whether it has a line to show.
    pub fn refused(&mut self, refusal: Refusal) -> bool {
        self.note = match refusal {
            Refusal::Marks => Some(MarkNote::NoMoreMarks),
            Refusal::Steps => Some(MarkNote::NoMoreSteps),
            Refusal::EmptyCut => Some(MarkNote::CutAll),
            _ => None,
        };
        self.note.is_some()
    }

    /// The ink the armed tool draws with, resolved now so a later change of
    /// ink or theme never recolours a mark. A custom ink not picked yet is
    /// the brand orange.
    pub(super) fn drawing_ink(&self) -> Pixel {
        let ink = self.ink_colour(self.chosen_ink()).unwrap_or(ORANGE);
        Pixel { red: ink.red, green: ink.green, blue: ink.blue }
    }

    /// The armed tool's ink and width.
    pub(super) fn brush(&self) -> (Pixel, f32) {
        if self.tool == EditorTool::Hide {
            return (HIDE_INK, 1.0);
        }
        (self.drawing_ink(), thickness_width(self.tool, self.chosen_thickness(), self.capture_scale))
    }

    /// The cell size, in still pixels, a Hide drag pixelates in; none when
    /// the armed tool covers with a solid block.
    pub(super) fn pixelated_block(&self) -> Option<u32> {
        (self.tool == EditorTool::Hide && self.hide == HideStyle::Mosaic).then(|| BLOCK_SIZES[self.chosen_block().min(2)])
    }

    /// `kind` with the armed tool's ink and width.
    #[cfg(test)]
    pub(super) fn made(&self, kind: MarkKind) -> NewMark {
        let (ink, width) = self.brush();
        NewMark { kind, ink, width }
    }

    /// The mark the drag in progress makes as it stands, for the canvas to
    /// paint over the others. It is no document mark: its id is never used.
    pub fn preview(&self) -> Option<Mark> {
        let made = self.gesture.as_ref()?.made()?;
        Some(Mark::new(MarkId(0), made.kind, made.ink, made.width))
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{draws, thickness_width};
    use crate::config::{EditorInk, EditorState, EditorTool, HexColour, HighlighterInk};
    use crate::render::{Color, DocumentView, LogicalRect, RenderDevice};
    use crate::screen_tools::{Document, MarkKind, Pixel, StillPoint};
    use crate::ui::snap_editor::EditorView;
    use crate::ui::snap_editor::paint::{BaseStill, paint_document};

    const KEY: u64 = 11;
    const SIDE: u32 = 64;

    fn point(x: f32, y: f32) -> StillPoint {
        StillPoint { x, y }
    }

    fn view_at(dpi: u32, tool: EditorTool) -> EditorView {
        let mut view = EditorView::restored(&EditorState::default(), (SIDE, SIDE), dpi, true);
        view.tool = tool;
        view
    }

    /// A still whose left half is `left` and right half `right`, uploaded
    /// under `KEY`; its pixels come back.
    fn still(device: &RenderDevice, (left, right): (Color, Color)) -> Vec<u8> {
        let half = SIDE as f32 / 2.0;
        let pixels = device
            .draw_pixels_sized(SIDE, SIDE, |context| {
                context.fill_rect(LogicalRect { left: 0.0, top: 0.0, right: half, bottom: SIDE as f32 }, left)?;
                context.fill_rect(LogicalRect { left: half, top: 0.0, right: SIDE as f32, bottom: SIDE as f32 }, right)
            })
            .expect("a still");
        device.upload_big_image(KEY, &pixels).expect("uploaded");
        pixels.bytes().to_vec()
    }

    /// `document` painted over `bgra` at the identity view.
    fn paint(device: &RenderDevice, document: &Document, bgra: &[u8]) -> Vec<u8> {
        let base = BaseStill { key: KEY, size: (SIDE, SIDE), bgra, scale: 1.0 };
        let drawn = device.draw_pixels(SIDE, 96, |context| paint_document(context, document, base, DocumentView::IDENTITY));
        drawn.expect("painted").bytes().to_vec()
    }

    fn at(picture: &[u8], (x, y): (u32, u32)) -> [u8; 3] {
        let start = ((y * SIDE + x) * 4) as usize;
        [picture[start], picture[start + 1], picture[start + 2]]
    }

    #[test]
    fn widths_follow_the_thickness_and_the_capture_s_scale() {
        for (tool, at_one) in [
            (EditorTool::Pen, [2.0, 4.0, 8.0]),
            (EditorTool::Arrow, [2.0, 4.0, 8.0]),
            (EditorTool::Highlighter, [12.0, 20.0, 32.0]),
            (EditorTool::Step, [10.0, 14.0, 18.0]),
            (EditorTool::Text, [14.0, 20.0, 32.0]),
        ] {
            for (place, wanted) in at_one.into_iter().enumerate() {
                assert_eq!(thickness_width(tool, place, 1.0), wanted, "{tool:?} {place}");
                assert_eq!(thickness_width(tool, place, 1.5), wanted * 1.5, "{tool:?} {place} at 150 percent");
            }
        }
        assert_eq!(thickness_width(EditorTool::Pen, 9, 1.0), 8.0, "a place past the thick one is the thick one");
    }

    #[test]
    fn only_the_six_drawing_tools_and_hide_draw() {
        let drawing = [
            EditorTool::Pen,
            EditorTool::Highlighter,
            EditorTool::Arrow,
            EditorTool::Rectangle,
            EditorTool::Ellipse,
            EditorTool::Step,
            EditorTool::Hide,
        ];
        assert!(drawing.into_iter().all(draws));
        assert!(![EditorTool::Select, EditorTool::Text, EditorTool::Crop].into_iter().any(draws));
    }

    #[test]
    fn a_mark_takes_the_tool_s_own_ink_and_the_family_s_thickness() {
        let mut view = view_at(144, EditorTool::Pen);
        let pen = view.made(MarkKind::Pen { points: vec![point(0.0, 0.0)] });
        assert_eq!((pen.ink, pen.width), (Pixel { red: 0xF2, green: 0x8C, blue: 0x28 }, 6.0), "orange, medium 4 DIPs at 150 percent");
        view.tool = EditorTool::Highlighter;
        view.highlighter_ink = HighlighterInk::Pink;
        let marker = view.made(MarkKind::Highlighter { points: vec![point(0.0, 0.0)] });
        assert_eq!((marker.ink, marker.width), (Pixel { red: 0xF0, green: 0x6B, blue: 0xA8 }, 30.0), "the highlighter's own ink and width");
        view.tool = EditorTool::Step;
        assert_eq!(view.made(MarkKind::Step { centre: point(0.0, 0.0) }).width, 21.0, "a badge 28 DIPs across: radius 14, times 1.5");
        view.tool = EditorTool::Arrow;
        view.ink = EditorInk::Custom;
        assert_eq!(view.made(MarkKind::Pen { points: vec![] }).ink, Pixel { red: 0xF2, green: 0x8C, blue: 0x28 }, "no custom ink picked yet");
        view.custom_ink = HexColour::parse("#3CC4D8");
        assert_eq!(view.made(MarkKind::Pen { points: vec![] }).ink, Pixel { red: 0x3C, green: 0xC4, blue: 0xD8 });
    }

    #[test]
    fn a_highlighter_lets_a_light_and_a_dark_still_through_and_ends_in_square_caps() {
        let device = RenderDevice::new().expect("a render device");
        let bgra = still(&device, (Color::from_rgb8(255, 255, 255), Color::from_rgb8(0, 0, 0)));
        let view = view_at(96, EditorTool::Highlighter);
        let line = |from: f32, to: f32| view.made(MarkKind::Highlighter { points: vec![point(from, 32.0), point(to, 32.0)] });
        let (first, second) = (line(4.0, 20.0), line(44.0, 60.0));
        let mut document = Document::new(SIDE, SIDE).expect("a document");
        for made in [&first, &second] {
            document.add(made.kind.clone(), made.ink, made.width).expect("added");
        }
        let drawn = paint(&device, &document, &bgra);
        // Yellow F5C518 at 0.40: over white (251, 232, 163), over black (98, 79, 10).
        let near = |got: [u8; 3], wanted: [u8; 3]| got.iter().zip(wanted).all(|(got, wanted)| got.abs_diff(wanted) <= 2);
        assert!(near(at(&drawn, (16, 32)), [163, 232, 251]), "over white: {:?}", at(&drawn, (16, 32)));
        assert!(near(at(&drawn, (48, 32)), [10, 79, 98]), "over black: {:?}", at(&drawn, (48, 32)));
        assert_eq!(at(&drawn, (16, 20)), [255, 255, 255], "above a band 20 across");
        assert!(near(at(&drawn, (29, 22)), [163, 232, 251]), "a square cap reaches the corner a round one would miss");
        assert_eq!(at(&drawn, (36, 32)), at(&drawn, (48, 32)), "the second stroke is one colour along its run");
    }

    #[test]
    fn a_pen_stroke_is_as_wide_as_the_thickness_asks_at_100_and_at_150_percent() {
        let device = RenderDevice::new().expect("a render device");
        let bgra = still(&device, (Color::from_rgb8(255, 255, 255), Color::from_rgb8(255, 255, 255)));
        for (dpi, columns) in [(96, 4), (144, 6)] {
            let view = view_at(dpi, EditorTool::Pen);
            let made = view.made(MarkKind::Pen { points: vec![point(30.0, 8.0), point(30.0, 56.0)] });
            let mut document = Document::new(SIDE, SIDE).expect("a document");
            document.add(made.kind, made.ink, made.width).expect("added");
            let drawn = paint(&device, &document, &bgra);
            let inked = (0..SIDE).filter(|x| at(&drawn, (*x, 32)) != [255, 255, 255]).count();
            assert_eq!(inked, columns, "dpi {dpi}");
        }
    }
}
