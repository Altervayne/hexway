//! The paths and text layouts of the marks, built once and kept between
//! frames: a freehand stroke's smoothed curve, an arrow's shaft and head, a
//! rectangle's outline, a step's hexagon, a text's plate and its laid out
//! text, and each step number at its size. A path depends on the mark and on
//! the width it paints at, which a device pixel puts a floor under, so an
//! entry holds until the mark is replaced or the zoom moves a device pixel's
//! size in still pixels. The layouts hold device text objects, so the cache
//! is dropped with the device: the next frame builds it again.

// -- Std Imports --
use std::collections::HashMap;
use std::sync::Arc;

// -- Crate Imports --
use crate::render::{LogicalPoint, MeasureContext, OwnedPath, SizedLayout, SizedText};
use crate::screen_tools::{Mark, MarkId, MarkKind, StillPoint, StillRect, arrow_head};

/// How much of a short arrow's length its head may take, and how far its
/// shaft reaches into the head so the two never part.
const HEAD_SHARE: f32 = 0.6;
const SHAFT_OVERLAP: f32 = 1.0;
/// A text's plate, in DIPs of the capture's screen: 6 by 3 of padding and
/// corners of 4, whatever the text's size.
const PLATE_ACROSS: f32 = 6.0;
const PLATE_DOWN: f32 = 3.0;
const PLATE_CORNER: f32 = 4.0;

/// What a mark strokes and what it fills, in still pixels, and a text's
/// laid out text. A kind drawn with a primitive has neither path, and a
/// stroke of one point has no stroke path.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MarkPaths {
    pub stroke: Option<OwnedPath>,
    pub fill: Option<OwnedPath>,
    pub text: Option<SizedLayout>,
}

pub fn point(at: StillPoint) -> LogicalPoint {
    LogicalPoint { x: at.x, y: at.y }
}

fn middle(first: StillPoint, second: StillPoint) -> StillPoint {
    StillPoint { x: (first.x + second.x) / 2.0, y: (first.y + second.y) / 2.0 }
}

impl MarkPaths {
    /// The paths of `mark` painted `width` still pixels wide, on a capture
    /// taken at `scale`.
    pub fn of(mark: &Mark, width: f32, scale: f32) -> MarkPaths {
        let fill = |path| MarkPaths { fill: Some(path), ..MarkPaths::default() };
        match &mark.kind {
            MarkKind::Pen { points } | MarkKind::Highlighter { points } => MarkPaths { stroke: smoothed(points), ..MarkPaths::default() },
            MarkKind::Arrow { from, to, line } => arrow((*from, *to, *line), width),
            MarkKind::Rectangle { bounds } => MarkPaths { stroke: outline(*bounds, width), ..MarkPaths::default() },
            MarkKind::Step { centre } => fill(badge(*centre, mark.width)),
            MarkKind::Text { bounds, plate: true, .. } => fill(plate(*bounds, scale)),
            _ => MarkPaths::default(),
        }
    }

    /// The paths with a text mark's text laid out by `measure`.
    pub fn laid_out(self, mark: &Mark, measure: &MeasureContext<'_>) -> MarkPaths {
        let MarkKind::Text { text, wrap, .. } = &mark.kind else {
            return self;
        };
        MarkPaths { text: measure.sized_layout(SizedText { text, size: mark.width, semibold: true, wrap: *wrap }), ..self }
    }
}

/// How far the first line of a text sits in from its mark's top-left, across
/// and down, on a capture taken at `scale`: the plate's padding, none without
/// a plate.
pub fn text_inset(scale: f32, plate: bool) -> (f32, f32) {
    if plate { (PLATE_ACROSS * scale, PLATE_DOWN * scale) } else { (0.0, 0.0) }
}

/// A text's plate: `bounds` with its corners rounded, on a capture taken at
/// `scale`.
fn plate(bounds: StillRect, scale: f32) -> OwnedPath {
    let corner = (PLATE_CORNER * scale).min(bounds.width() / 2.0).min(bounds.height() / 2.0);
    let at = |x: f32, y: f32| LogicalPoint { x, y };
    let StillRect { left, top, right, bottom } = bounds;
    let mut path = OwnedPath::new();
    path.move_to(at(left + corner, top))
        .line_to(at(right - corner, top))
        .quad_to(at(right, top), at(right, top + corner))
        .line_to(at(right, bottom - corner))
        .quad_to(at(right, bottom), at(right - corner, bottom))
        .line_to(at(left + corner, bottom))
        .quad_to(at(left, bottom), at(left, bottom - corner))
        .line_to(at(left, top + corner))
        .quad_to(at(left, top), at(left + corner, top))
        .close();
    path
}

/// A freehand stroke through `points`: each sample steers a curve that passes
/// the middle of the samples either side of it. Fewer than two have no path.
fn smoothed(points: &[StillPoint]) -> Option<OwnedPath> {
    let [first, second, ..] = points else {
        return None;
    };
    let mut path = OwnedPath::new();
    path.move_to(point(*first)).line_to(point(middle(*first, *second)));
    for window in points.windows(3) {
        path.quad_to(point(window[1]), point(middle(window[1], window[2])));
    }
    path.line_to(point(points[points.len() - 1]));
    Some(path)
}

/// A shaft from `from` and, unless it is a plain line, a head on `to`. The
/// head takes at most `HEAD_SHARE` of a short arrow's length and keeps its
/// proportions; the shaft ends just inside the head's base.
fn arrow((from, to, line): (StillPoint, StillPoint, bool), width: f32) -> MarkPaths {
    let mut shaft = OwnedPath::new();
    shaft.move_to(point(from));
    let Some([tip, left, right]) = arrow_head(from, to, width).filter(|_| !line) else {
        shaft.line_to(point(to));
        return MarkPaths { stroke: Some(shaft), ..MarkPaths::default() };
    };
    let length = (to.x - from.x).hypot(to.y - from.y);
    let share = (HEAD_SHARE * length / (3.0 * width + 8.0)).min(1.0);
    let shrunk = |wing: StillPoint| StillPoint { x: tip.x + (wing.x - tip.x) * share, y: tip.y + (wing.y - tip.y) * share };
    let (left, right) = (shrunk(left), shrunk(right));
    let base = middle(left, right);
    let reach = (tip.x - base.x).hypot(tip.y - base.y).max(f32::EPSILON);
    let end = StillPoint { x: base.x + (tip.x - base.x) / reach * SHAFT_OVERLAP, y: base.y + (tip.y - base.y) / reach * SHAFT_OVERLAP };
    shaft.line_to(point(end));
    let mut triangle = OwnedPath::new();
    triangle.move_to(point(tip)).line_to(point(left)).line_to(point(right)).close();
    MarkPaths { stroke: Some(shaft), fill: Some(triangle), text: None }
}

/// A rectangle's outline with its outer edge on `bounds` and square corners:
/// the stroke's centre line, half a width in. One the stroke fills has none.
fn outline(bounds: StillRect, width: f32) -> Option<OwnedPath> {
    if bounds.width() <= width || bounds.height() <= width {
        return None;
    }
    let half = width / 2.0;
    let corner = |x: f32, y: f32| LogicalPoint { x, y };
    let mut path = OwnedPath::new();
    path.move_to(corner(bounds.left + half, bounds.top + half))
        .line_to(corner(bounds.right - half, bounds.top + half))
        .line_to(corner(bounds.right - half, bounds.bottom - half))
        .line_to(corner(bounds.left + half, bounds.bottom - half))
        .close();
    Some(path)
}

/// A step's badge: a flat-top hexagon of the circumradius `radius`.
fn badge(centre: StillPoint, radius: f32) -> OwnedPath {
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
    path
}

// #########
// # Cache #
// #########

/// A mark's paths with the mark and the scales they were built for: a
/// device pixel and a DIP of the capture's screen, in still pixels.
#[derive(Clone, Debug)]
struct Entry {
    mark: Arc<Mark>,
    scales: (u32, u32),
    round: u64,
    paths: MarkPaths,
}

/// The paths of every mark the last frame painted, by mark id, and the step
/// numbers it painted, by number and size. An entry is good while the
/// document still holds the very mark it was built from (an edit makes a new
/// one under the same id) and a device pixel is the same size in still
/// pixels; a frame drops what it did not paint.
#[derive(Clone, Debug, Default)]
pub struct PathCache {
    entries: HashMap<MarkId, Entry>,
    numbers: HashMap<(u32, u32), (SizedLayout, u64)>,
    round: u64,
}

impl PathCache {
    /// A frame starts.
    pub fn begin(&mut self) {
        self.round += 1;
    }

    /// The paths of `mark` where a device pixel is `thin` still pixels, on a
    /// capture taken at `scale`, its text laid out by `measure`: built when
    /// the mark is new to the cache, was replaced, or a scale moved.
    pub fn paths(&mut self, mark: &Arc<Mark>, (thin, scale): (f32, f32), measure: &MeasureContext<'_>) -> &MarkPaths {
        let (round, scales) = (self.round, (thin.to_bits(), scale.to_bits()));
        let build = || {
            let paths = MarkPaths::of(mark, mark.width.max(thin), scale).laid_out(mark, measure);
            Entry { mark: Arc::clone(mark), scales, round, paths }
        };
        let entry = self.entries.entry(mark.id).or_insert_with(build);
        if !Arc::ptr_eq(&entry.mark, mark) || entry.scales != scales {
            *entry = build();
        }
        entry.round = round;
        &entry.paths
    }

    /// The step number `number` laid out at `size`, made the first frame
    /// that paints it; none when laying out fails.
    pub fn number(&mut self, number: u32, size: f32, measure: &MeasureContext<'_>) -> Option<SizedLayout> {
        let (round, key) = (self.round, (number, size.to_bits()));
        if let Some((layout, painted)) = self.numbers.get_mut(&key) {
            *painted = round;
            return Some(layout.clone());
        }
        let text = number.to_string();
        let layout = measure.sized_layout(SizedText { text: &text, size, semibold: true, wrap: None })?;
        self.numbers.insert(key, (layout.clone(), round));
        Some(layout)
    }

    /// The frame is painted: what it left unpainted goes.
    pub fn end(&mut self) {
        let round = self.round;
        self.entries.retain(|_, entry| entry.round == round);
        self.numbers.retain(|_, (_, painted)| *painted == round);
    }

    /// Drop every path and layout, as a new device does.
    pub fn clear(&mut self) {
        self.entries.clear();
        self.numbers.clear();
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::{MarkPaths, PathCache};
    use crate::render::{MeasureContext, RenderDevice};
    use crate::screen_tools::{Mark, MarkId, MarkKind, Pixel, StillPoint, StillRect};

    const INK: Pixel = Pixel { red: 1, green: 2, blue: 3 };

    fn point(x: f32, y: f32) -> StillPoint {
        StillPoint { x, y }
    }

    fn pen(id: u32, last: f32) -> Arc<Mark> {
        Arc::new(Mark::new(MarkId(id), MarkKind::Pen { points: vec![point(0.0, 0.0), point(5.0, 5.0), point(last, 0.0)] }, INK, 2.0))
    }

    fn text(id: u32, words: &str) -> Arc<Mark> {
        let bounds = StillRect { left: 10.0, top: 10.0, right: 90.0, bottom: 40.0 };
        Arc::new(Mark::new(MarkId(id), MarkKind::Text { bounds, text: words.to_owned(), plate: true, wrap: None }, INK, 20.0))
    }

    fn frame(cache: &mut PathCache, marks: &[&Arc<Mark>], thin: f32, measure: &MeasureContext<'_>) -> Vec<MarkPaths> {
        cache.begin();
        let paths = marks.iter().map(|mark| cache.paths(mark, (thin, 1.0), measure).clone()).collect();
        cache.end();
        paths
    }

    #[test]
    fn a_mark_keeps_its_paths_until_it_is_replaced_or_the_scale_moves() {
        let device = RenderDevice::new().expect("a render device");
        let measure = device.text_core().measure_context();
        let mut cache = PathCache::default();
        let first = pen(1, 10.0);
        let built = frame(&mut cache, &[&first], 1.0, &measure);
        assert!(built[0].stroke.is_some() && built[0].fill.is_none() && built[0].text.is_none());
        assert_eq!(frame(&mut cache, &[&first], 1.0, &measure)[0], built[0], "the same mark reads the same paths");
        let edited = pen(1, 40.0);
        assert_ne!(frame(&mut cache, &[&edited], 1.0, &measure)[0], built[0], "an edit under the same id builds again");
        let bounds = StillRect { left: 0.0, top: 0.0, right: 30.0, bottom: 30.0 };
        let box_mark = Arc::new(Mark::new(MarkId(2), MarkKind::Rectangle { bounds }, INK, 1.0));
        let fine = frame(&mut cache, &[&box_mark], 1.0, &measure);
        assert_ne!(frame(&mut cache, &[&box_mark], 4.0, &measure), fine, "a device pixel of 4 widens the outline's inset");
    }

    #[test]
    fn a_text_s_layout_and_a_step_number_are_laid_out_once_and_kept_until_replaced_or_dropped() {
        let device = RenderDevice::new().expect("a render device");
        let measure = device.text_core().measure_context();
        let mut cache = PathCache::default();
        let words = text(1, "Total");
        let first = frame(&mut cache, &[&words], 1.0, &measure);
        let layout = first[0].text.clone().expect("laid out");
        assert!(first[0].fill.is_some(), "on its plate");
        assert_eq!(frame(&mut cache, &[&words], 1.0, &measure)[0].text, Some(layout.clone()), "the very layout, not a new one");
        assert_ne!(frame(&mut cache, &[&text(1, "Total")], 1.0, &measure)[0].text, Some(layout), "a new mark lays out again");
        cache.begin();
        let three = cache.number(3, 14.0, &measure).expect("laid out");
        assert_eq!(cache.number(3, 14.0, &measure), Some(three.clone()), "kept by number and size");
        assert_ne!(cache.number(3, 20.0, &measure), Some(three.clone()));
        cache.end();
        cache.begin();
        cache.end();
        assert!(cache.numbers.is_empty(), "a frame with no steps drops them");
        cache.number(4, 14.0, &measure);
        cache.clear();
        assert!(cache.numbers.is_empty() && cache.entries.is_empty(), "a new device drops them all");
    }

    #[test]
    fn a_frame_drops_the_marks_it_did_not_paint_and_clear_drops_all() {
        let device = RenderDevice::new().expect("a render device");
        let measure = device.text_core().measure_context();
        let mut cache = PathCache::default();
        let (first, second) = (pen(1, 10.0), pen(2, 12.0));
        frame(&mut cache, &[&first, &second], 1.0, &measure);
        assert_eq!(cache.entries.len(), 2);
        frame(&mut cache, &[&second], 1.0, &measure);
        assert_eq!(cache.entries.len(), 1);
        cache.clear();
        assert!(cache.entries.is_empty());
    }

    #[test]
    fn a_rectangle_the_stroke_fills_and_a_single_point_have_no_stroke_path() {
        let thick = Mark::new(MarkId(3), MarkKind::Rectangle { bounds: StillRect { left: 0.0, top: 0.0, right: 4.0, bottom: 30.0 } }, INK, 4.0);
        assert_eq!(MarkPaths::of(&thick, 4.0, 1.0), MarkPaths::default());
        let dot = Mark::new(MarkId(4), MarkKind::Pen { points: vec![point(3.0, 3.0)] }, INK, 4.0);
        assert_eq!(MarkPaths::of(&dot, 4.0, 1.0), MarkPaths::default());
        let arrow = Mark::new(MarkId(5), MarkKind::Arrow { from: point(0.0, 0.0), to: point(40.0, 0.0), line: false }, INK, 4.0);
        let (headed, plain) = (MarkPaths::of(&arrow, 4.0, 1.0), MarkPaths::of(&Mark { kind: MarkKind::Arrow { from: point(0.0, 0.0), to: point(40.0, 0.0), line: true }, ..arrow.clone() }, 4.0, 1.0));
        assert!(headed.stroke.is_some() && headed.fill.is_some());
        assert!(plain.stroke.is_some() && plain.fill.is_none(), "a line has no head");
    }
}
