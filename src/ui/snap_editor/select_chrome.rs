//! The chrome of a selection, drawn over the marks in the window's DIPs and
//! never in the image: a one device pixel accent frame 2 DIPs outside each
//! selected mark, the grips of a lone selected mark (a 10 DIP disc of the base
//! surface under an 8 DIP one of the text colour, the lit grip 12 under an
//! accent one), and the marquee a sweep makes. An arrow shows its two ends
//! alone, with no frame. Over a recording that plays only the marquee shows.

// -- Crate Imports --
use super::EditorView;
use super::select::Drag;
use crate::config::EditorTool;
use crate::render::theme::Palette;
use crate::render::{DocumentView, Error as RenderError, Fill, LogicalPoint, LogicalRect, LogicalSize, RenderContext, Shape};
use crate::screen_tools::{Document, Handle, Mark, MarkId, MarkKind, StillPoint, StillRect, handles};

/// How far a frame and a box's grips lie outside the mark.
const OUTSET: f32 = 2.0;
/// The radii of a grip's two discs, at rest and lit; the upper one is as large
/// lit.
const UNDER: f32 = 5.0;
const UNDER_LIT: f32 = 6.0;
const OVER: f32 = 4.0;

/// A grip of the lone selected mark, where it sits in still pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Grip {
    pub handle: Handle,
    pub at: StillPoint,
    pub lit: bool,
}

/// What a selection draws, in still pixels.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Chrome {
    pub frames: Vec<StillRect>,
    pub grips: Vec<Grip>,
    pub marquee: Option<StillRect>,
}

impl EditorView {
    /// The chrome of the selection: each mark as `live` has it, else as the
    /// `document` does. A grip is lit under the pointer and while it pulls.
    /// A recording that plays shows no frame and no grip over its picture.
    pub(super) fn chrome(&self, document: &Document, live: &[Mark]) -> Chrome {
        if self.playback().is_some_and(|(playing, _)| playing) {
            return Chrome { marquee: self.marquee(), ..Chrome::default() };
        }
        let shown = |id: MarkId| live.iter().find(|mark| mark.id == id).or_else(|| document.mark(id).map(|mark| mark.as_ref()));
        let marks: Vec<&Mark> = self.selection.iter().filter_map(|id| shown(*id)).filter(|mark| self.shows(mark)).collect();
        let lit = match self.drag {
            Some(Drag::Resize { id, handle, .. } | Drag::Wrap { id, handle, .. }) => Some((id, handle)),
            _ => self.grip,
        };
        let lone = marks.len() == 1;
        let frames = marks.iter().filter(|mark| !(lone && matches!(mark.kind, MarkKind::Arrow { .. }))).map(|mark| mark.bounds()).collect();
        // A mark just drawn under a drawing tool shows its frame and no grips.
        let grips = match marks.as_slice() {
            [mark] if self.tool == EditorTool::Select => handles(mark)
                .into_iter()
                .filter(|(handle, _)| self.grip_shown(mark, *handle))
                .map(|(handle, at)| Grip { handle, at, lit: lit == Some((mark.id, handle)) })
                .collect(),
            _ => Vec::new(),
        };
        Chrome { frames, grips, marquee: self.marquee() }
    }
}

/// Which way a grip sits off the mark it holds: out of its corner or side.
fn outward(handle: Handle) -> (f32, f32) {
    let across = match handle {
        Handle::TopLeft | Handle::Left | Handle::BottomLeft => -OUTSET,
        Handle::TopRight | Handle::Right | Handle::BottomRight => OUTSET,
        _ => 0.0,
    };
    let down = match handle {
        Handle::TopLeft | Handle::Top | Handle::TopRight => -OUTSET,
        Handle::BottomLeft | Handle::Bottom | Handle::BottomRight => OUTSET,
        _ => 0.0,
    };
    (across, down)
}

/// `rect` of the still in the window's DIPs, for a document laid out as `view`.
pub(super) fn in_dips(view: DocumentView, rect: StillRect) -> LogicalRect {
    let dips = |at: StillPoint| LogicalPoint { x: view.origin.x + at.x * view.scale, y: view.origin.y + at.y * view.scale };
    let (first, second) = (dips(StillPoint { x: rect.left, y: rect.top }), dips(StillPoint { x: rect.right, y: rect.bottom }));
    LogicalRect { left: first.x, top: first.y, right: second.x, bottom: second.y }
}

/// Draw `chrome` over a document laid out as `view`.
pub(super) fn draw_chrome(context: &mut RenderContext<'_>, palette: &Palette, view: DocumentView, chrome: &Chrome) -> Result<(), RenderError> {
    let dips = |at: StillPoint| LogicalPoint { x: view.origin.x + at.x * view.scale, y: view.origin.y + at.y * view.scale };
    let area = |rect: StillRect| in_dips(view, rect);
    if let Some(sweep) = chrome.marquee.map(area) {
        context.fill_shape(&Shape::Rect(sweep), Fill::Solid(palette.accent_wash))?;
        context.outline_shape(&Shape::Rect(sweep), palette.accent)?;
    }
    for frame in chrome.frames.iter().map(|frame| area(*frame)) {
        let outside = LogicalRect { left: frame.left - OUTSET, top: frame.top - OUTSET, right: frame.right + OUTSET, bottom: frame.bottom + OUTSET };
        context.outline_shape(&Shape::Rect(outside), palette.accent)?;
    }
    for grip in &chrome.grips {
        let (across, down) = outward(grip.handle);
        let place = dips(grip.at);
        let centre = LogicalPoint { x: place.x + across, y: place.y + down };
        let disc = |radius: f32| LogicalSize { width: radius, height: radius };
        let (under, over) = if grip.lit { (UNDER_LIT, palette.accent) } else { (UNDER, palette.text_primary) };
        context.fill_ellipse(centre, disc(under), palette.surface_base)?;
        context.fill_ellipse(centre, disc(OVER), over)?;
    }
    Ok(())
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{Chrome, Grip, draw_chrome, outward};
    use crate::render::theme::Palette;
    use crate::render::{Color, DocumentView, LogicalPoint, RenderDevice};
    use crate::screen_tools::{Handle, StillPoint, StillRect};

    const SIDE: u32 = 60;

    fn palette_pixel(colour: Color) -> [u8; 3] {
        let channel = |value: f32| (value * 255.0).round() as u8;
        [channel(colour.blue), channel(colour.green), channel(colour.red)]
    }

    fn pixel(picture: &[u8], x: u32, y: u32) -> [u8; 3] {
        let start = ((y * SIDE + x) * 4) as usize;
        [picture[start], picture[start + 1], picture[start + 2]]
    }

    #[test]
    fn a_grip_sits_two_dips_outside_its_corner_and_an_arrow_s_ends_and_the_middles_sit_on_the_mark() {
        assert_eq!(outward(Handle::TopLeft), (-2.0, -2.0));
        assert_eq!(outward(Handle::Right), (2.0, 0.0));
        assert_eq!(outward(Handle::Bottom), (0.0, 2.0));
        assert_eq!(outward(Handle::Start), (0.0, 0.0));
    }

    #[test]
    fn a_grip_is_a_text_coloured_disc_and_turns_accent_when_lit_the_frame_stands_outside_the_mark() {
        let device = RenderDevice::new().expect("a render device");
        let palette = &Palette::CORRIDOR;
        let view = DocumentView { origin: LogicalPoint { x: 10.0, y: 10.0 }, scale: 1.0 };
        let grip = |lit| Grip { handle: Handle::Start, at: StillPoint { x: 30.0, y: 30.0 }, lit };
        let draw = |chrome: Chrome| {
            let drawn = device.draw_pixels(SIDE, 96, |context| draw_chrome(context, palette, view, &chrome));
            drawn.expect("drawn").bytes().to_vec()
        };
        let at_rest = draw(Chrome { grips: vec![grip(false)], ..Chrome::default() });
        assert_eq!(pixel(&at_rest, 40, 40), palette_pixel(palette.text_primary));
        let lit = draw(Chrome { grips: vec![grip(true)], ..Chrome::default() });
        assert_eq!(pixel(&lit, 40, 40), palette_pixel(palette.accent));
        let frames = draw(Chrome { frames: vec![StillRect { left: 20.0, top: 20.0, right: 40.0, bottom: 40.0 }], ..Chrome::default() });
        assert_eq!(pixel(&frames, 40, 40), [0, 0, 0], "the inside of the frame stays clear");
        assert_eq!(pixel(&frames, 32, 28), palette_pixel(palette.accent), "the frame's top edge, at 10 + 20 - 2");
    }
}
