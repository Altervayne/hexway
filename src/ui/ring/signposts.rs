//! A signpost's own drawing: what its plate shows, the icon first and the name
//! beside it, whether that is cut there, and the spoke from the hub. Which
//! size a plate has comes from its face as the ring opens.

// -- Crate Imports --
use super::layout::{Content, NAME_LINES, WHY_PITCH};
use super::name_fit::{Fitted, fit_name};
use super::plate::{PlateState, faded};
use super::{ICON_SIDE, RingFace, RingStage};
use crate::render::theme::Palette;
use crate::render::{Error as RenderError, LogicalPoint, LogicalRect, RenderContext};
use crate::ring::{Cell, Form, Plate, Point, SPOKE_START, Shape as RingShape};

/// The room at a plate's sides, and between its icon and its name.
const PADDING: f32 = 10.0;
const ICON_GAP: f32 = 8.0;
/// The mark of a second ring: its side, its room at the plate's end, and the
/// room kept between it and the name.
const CHEVRON: f32 = 12.0;
const CHEVRON_ROOM: f32 = 6.0;
const CHEVRON_GAP: f32 = 4.0;
const NAME_PITCH: f32 = 16.0;
/// The least pitch two lines stand at, in a plate drawn small.
const TIGHT_PITCH: f32 = 14.0;
/// The size of a plate's name, `TextStyle::PlateName`'s.
pub(super) const PLATE_NAME_SIZE: f32 = 13.0;

/// What a ring drawn as `shape` is made of, given the faces it opens with: the
/// first ring's, and those of the second ring each slot opens.
pub(crate) fn ring_form(shape: RingShape, first: &[Option<RingFace>], second: &[Vec<Option<RingFace>>]) -> Form {
    let plates = |faces: &[Option<RingFace>]| -> Vec<Plate> {
        let plate = |face: &Option<RingFace>| face.as_ref().map_or(Plate::of("", false), |face| Plate::of(&face.name, face.why.is_some()));
        faces.iter().map(plate).collect()
    };
    match shape {
        RingShape::Comb => Form::Comb,
        RingShape::Signposts => Form::Signposts { first: plates(first), second: second.iter().map(|faces| plates(faces)).collect() },
    }
}

/// The box of what a plate says after its icon, or of all it says.
pub(super) fn words_box(plate: LogicalRect, icon: bool, opens: bool) -> LogicalRect {
    let before = if icon { ICON_SIDE + ICON_GAP } else { 0.0 };
    let after = if opens { CHEVRON_ROOM + CHEVRON + CHEVRON_GAP } else { PADDING };
    LogicalRect { left: plate.left + PADDING + before, right: plate.right - after, ..plate }
}

/// An item's icon at its plate's start, its name in as many lines as the plate
/// has room for, and its reason under it.
pub(super) fn content(measure: &dyn Fn(&str) -> f32, face: &RingFace, stage: &RingStage, cell: &Cell) -> Content {
    let plate = stage.rect(cell.content);
    let middle = (plate.top + plate.bottom) / 2.0;
    let words = words_box(plate, true, face.opens);
    let reason = if face.why.is_some() { WHY_PITCH } else { 0.0 };
    let room = ((plate.height() - reason) / TIGHT_PITCH) as usize;
    let most = room.clamp(1, NAME_LINES);
    let Fitted { lines: names, size: name_size } = fit_name(measure, &face.name, PLATE_NAME_SIZE, most, &|_, _| words.width());
    let pitch = NAME_PITCH.min((plate.height() - reason) / names.len() as f32);
    let mut top = middle - (pitch * names.len() as f32 + reason) / 2.0;
    let mut row = |height: f32| {
        let bounds = LogicalRect { top, bottom: top + height, ..words };
        top += height;
        bounds
    };
    let names = names.into_iter().map(|line| (line, row(pitch))).collect();
    let why = face.why.clone().map(|why| (why, row(WHY_PITCH)));
    let left = plate.left + PADDING;
    let icon = LogicalRect { left, top: middle - ICON_SIDE / 2.0, right: left + ICON_SIDE, bottom: middle + ICON_SIDE / 2.0 };
    let end = plate.right - CHEVRON_ROOM;
    let chevron = LogicalRect { left: end - CHEVRON, top: middle - CHEVRON / 2.0, right: end, bottom: middle + CHEVRON / 2.0 };
    Content { icon, names, name_size, why, chevron }
}

/// Whether a line of `boxes` does not fit where it is drawn.
pub(super) fn is_cut(name_width: &dyn Fn(&str) -> f32, why_width: &dyn Fn(&str) -> f32, boxes: &Content) -> bool {
    boxes.names.iter().any(|(line, bounds)| name_width(line) > bounds.width())
        || boxes.why.iter().any(|(line, bounds)| why_width(line) > bounds.width())
}

/// The spoke from the hub to a filled slot's plate, at `alpha`.
pub(super) fn draw_spoke(
    context: &mut RenderContext<'_>,
    palette: &Palette,
    stage: &RingStage,
    cell: &Cell,
    state: PlateState,
    alpha: f32,
) -> Result<(), RenderError> {
    let (width, color) = match state {
        PlateState::Empty => return Ok(()),
        PlateState::Lit => (2.0, palette.accent),
        PlateState::Rest | PlateState::Off { .. } => (1.0, palette.stroke_strong),
    };
    let Some(end) = cell.spoke else {
        return Ok(());
    };
    let [from, to]: [LogicalPoint; 2] = [Point::polar(cell.angle, SPOKE_START), end].map(|at| stage.point(at));
    context.draw_line(from, to, width, faded(color, alpha))
}
