//! Which parts of a centred group glide between the layout a bar showed and
//! the one it lands on, and how: Start and every button slide from where they
//! stood, a button that arrives fades in where it lands and one that leaves
//! fades out where it stood, and so do the hairlines. An island or a plate
//! that keeps its length slides whole; one that changes length glides both
//! ends as two halves of one body, cut so that they always overlap, and so
//! never reaches past what it holds. Each part is a painted layer: painted
//! layers slide and fade but never stretch, so text never smears.

// -- Crate Imports --
use crate::render::{Easing, LayerKey, LayerMotion, LogicalPoint, LogicalRect, LogicalSize, Timing};
use crate::ui::bar::layout::{BarLayout, Container, ContainerKind, PlacedElement, Separator, WidgetPath};
use crate::ui::bar::spec::ModuleKind;

/// The glide, and how a part arrives and leaves.
pub(super) const GLIDE: Timing = Timing::new(150, Easing::Decelerate);
const FADE: Timing = Timing::new(150, Easing::Linear);
/// The first glide layer's key, and the most parts a glide moves; a group
/// with more lands at once.
const GLIDE_KEY: u32 = 100;
const MOST_PARTS: usize = 96;
/// How far past its rect an element's layer reaches: the console logo's
/// glow, and a pixel round anything else for its edge.
const GLOW_ROOM: f32 = 8.0;
const EDGE_ROOM: f32 = 1.0;
/// How far an island's or a plate's rounded, pointed or cut end reaches in.
const END_CAP: f32 = 12.0;

fn end_cap(container: Container) -> f32 {
    match container.kind {
        ContainerKind::DockPlate(dock) => dock.radius(),
        _ => END_CAP,
    }
}

/// What a glide layer shows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum PartContent {
    /// A container's body, cut to its layer.
    Container(Container),
    Separator(Separator),
    /// An element where the bar lands it.
    Element(PlacedElement),
    /// An element that left, where it stood, and the kind of container it
    /// stood in.
    Leaving(PlacedElement, ContainerKind),
}

/// One layer of a glide.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct GlidePart {
    pub(super) key: LayerKey,
    pub(super) content: PartContent,
    pub(super) bounds: LogicalRect,
    /// Its resting opacity, and how it gets there from where it stood.
    pub(super) opacity: f32,
    pub(super) motion: LayerMotion,
}

/// A centred group's parts in one layout.
struct Group<'a> {
    elements: Vec<&'a PlacedElement>,
    /// Its islands or plates, along the bar, the one holding Start first.
    containers: Vec<Container>,
    separators: Vec<Separator>,
}

fn is_member(element: &PlacedElement) -> bool {
    matches!(element.kind, ModuleKind::StartButton | ModuleKind::WindowList)
}

/// Whether `layout`'s container at `index` holds the centred group.
pub(super) fn holds_group(layout: &BarLayout, index: usize) -> bool {
    layout.containers[index].kind != ContainerKind::Strip
        && layout.elements.iter().any(|element| is_member(element) && element.container == index)
}

/// Whether `separator` is one of `layout`'s group's hairlines.
pub(super) fn parts_group(layout: &BarLayout, separator: &Separator) -> bool {
    layout.group.is_some_and(|group| {
        separator.center.x > group.start && separator.center.x < group.start + group.length
    })
}

fn group_of(layout: &BarLayout) -> Group<'_> {
    let mut indices: Vec<usize> = (0..layout.containers.len()).filter(|index| holds_group(layout, *index)).collect();
    let holds_start = |index: &usize| {
        layout.elements.iter().any(|element| element.kind == ModuleKind::StartButton && element.container == *index)
    };
    indices.sort_by_key(|index| !holds_start(index));
    Group {
        elements: layout.elements.iter().filter(|element| is_member(element)).collect(),
        containers: indices.into_iter().map(|index| layout.containers[index]).collect(),
        separators: layout.separators.iter().filter(|separator| parts_group(layout, separator)).copied().collect(),
    }
}

/// A slide from `offset` to rest of a part whose content is `core`, never
/// reaching past `run`, the stretch the group lives in: so no frame of the
/// glide covers a side zone. A plate spread past both its ends is on no such
/// bar, and slides as it is asked.
fn slide(offset: f32, core: LogicalRect, run: (f32, f32)) -> LayerMotion {
    let spread = core.left < run.0 && core.right > run.1;
    let offset = if spread { offset } else { offset.min(run.1 - core.right).max(run.0 - core.left) };
    LayerMotion::From { opacity: 1.0, offset: LogicalPoint { x: offset, y: 0.0 }, timing: GLIDE }
}

fn fade() -> LayerMotion {
    LayerMotion::From { opacity: 0.0, offset: LogicalPoint { x: 0.0, y: 0.0 }, timing: FADE }
}

fn fade_out() -> LayerMotion {
    LayerMotion::From { opacity: 1.0, offset: LogicalPoint { x: 0.0, y: 0.0 }, timing: FADE }
}

fn grown(rect: LogicalRect, by: f32, bar: LogicalSize) -> LogicalRect {
    LogicalRect {
        left: (rect.left - by).max(0.0),
        top: (rect.top - by).max(0.0),
        right: (rect.right + by).min(bar.width),
        bottom: (rect.bottom + by).min(bar.height),
    }
}

/// The parts that glide from `from` to `to` on a bar `bar` large, or `None`
/// when the group stands where it stood, or has too many parts to glide.
pub(super) fn glide_parts(from: &BarLayout, to: &BarLayout, bar: LogicalSize) -> Option<Vec<GlidePart>> {
    let (old, new) = (group_of(from), group_of(to));
    let unmoved = old.containers == new.containers
        && old.separators == new.separators
        && old.elements.len() == new.elements.len()
        && old.elements.iter().zip(&new.elements).all(|(was, is)| was.path == is.path && was.visual == is.visual);
    if unmoved {
        return None;
    }
    // The run the group lands in: a side zone that grew into the group's old
    // place is already drawn there.
    let run = to.group.map_or((0.0, bar.width), |group| (group.run.start, group.run.end));
    let mut parts: Vec<(PartContent, LogicalRect, f32, LayerMotion)> = Vec::new();
    // The Start island leads both lists; the others pair from the end, where
    // the windows' island always is.
    let pairs = old.containers.len().max(new.containers.len());
    for place in 0..pairs {
        let pick = |list: &[Container]| match place {
            0 => list.first().copied(),
            _ => list.len().checked_sub(pairs - place).filter(|index| *index > 0).and_then(|index| list.get(index).copied()),
        };
        match (pick(&old.containers), pick(&new.containers)) {
            (Some(was), Some(is)) => parts.extend(container_glide(was, is, bar, run)),
            (None, Some(is)) => parts.push((PartContent::Container(is), grown(is.bounds, EDGE_ROOM, bar), 1.0, fade())),
            (Some(was), None) => parts.push((PartContent::Container(was), grown(was.bounds, EDGE_ROOM, bar), 0.0, fade_out())),
            (None, None) => {}
        }
    }
    for place in 0..old.separators.len().max(new.separators.len()) {
        let around = |separator: Separator| LogicalRect {
            left: separator.center.x - 2.0,
            top: separator.center.y - separator.length / 2.0,
            right: separator.center.x + 2.0,
            bottom: separator.center.y + separator.length / 2.0,
        };
        match (old.separators.get(place), new.separators.get(place)) {
            (Some(was), Some(is)) => {
                let line = LogicalRect { left: is.center.x, right: is.center.x, ..around(*is) };
                parts.push((PartContent::Separator(*is), around(*is), 1.0, slide(was.center.x - is.center.x, line, run)));
            }
            (None, Some(is)) => parts.push((PartContent::Separator(*is), around(*is), 1.0, fade())),
            (Some(was), None) => parts.push((PartContent::Separator(*was), around(*was), 0.0, fade_out())),
            (None, None) => {}
        }
    }
    let room = |element: &PlacedElement| {
        let by = if element.kind == ModuleKind::StartButton { GLOW_ROOM } else { EDGE_ROOM };
        grown(element.visual, by, bar)
    };
    let found = |list: &[&PlacedElement], path: WidgetPath| list.iter().find(|element| element.path == path).map(|element| element.visual);
    for is in &new.elements {
        let motion = match found(&old.elements, is.path) {
            Some(was) => slide(was.left - is.visual.left, is.visual, run),
            None => fade(),
        };
        parts.push((PartContent::Element(**is), room(is), 1.0, motion));
    }
    for was in old.elements.iter().filter(|was| found(&new.elements, was.path).is_none()) {
        let kind = from.containers[was.container].kind;
        parts.push((PartContent::Leaving(**was, kind), room(was), 0.0, fade_out()));
    }
    if parts.len() > MOST_PARTS {
        return None;
    }
    let numbered = parts.into_iter().enumerate().map(|(index, (content, bounds, opacity, motion))| GlidePart {
        key: LayerKey(GLIDE_KEY + index as u32),
        content,
        bounds,
        opacity,
        motion,
    });
    Some(numbered.collect())
}

/// One container gliding from `was` to `is`: whole when its length holds,
/// else as a head and a tail that overlap however far apart their ends move.
/// A change too large for two halves to cover without one showing the
/// other's end crossfades the two lengths in place.
fn container_glide(
    was: Container,
    is: Container,
    bar: LogicalSize,
    run: (f32, f32),
) -> Vec<(PartContent, LogicalRect, f32, LayerMotion)> {
    let (from_start, from_end) = (was.bounds.left - is.bounds.left, was.bounds.right - is.bounds.right);
    let whole = grown(is.bounds, EDGE_ROOM, bar);
    if (from_start - from_end).abs() < 0.5 {
        return vec![(PartContent::Container(is), whole, 1.0, slide(from_start, is.bounds, run))];
    }
    let middle = (is.bounds.left + is.bounds.right) / 2.0;
    let overlap = (from_end - from_start).abs() / 2.0 + EDGE_ROOM;
    if overlap * 2.0 > is.bounds.width() - end_cap(is) * 2.0 {
        return vec![
            (PartContent::Container(was), grown(was.bounds, EDGE_ROOM, bar), 0.0, fade_out()),
            (PartContent::Container(is), whole, 1.0, fade()),
        ];
    }
    let head = LogicalRect { right: (middle + overlap).min(whole.right), ..whole };
    let tail = LogicalRect { left: (middle - overlap).max(whole.left), ..whole };
    let head_core = LogicalRect { right: head.right.min(is.bounds.right), ..is.bounds };
    let tail_core = LogicalRect { left: tail.left.max(is.bounds.left), ..is.bounds };
    vec![
        (PartContent::Container(is), head, 1.0, slide(from_start, head_core, run)),
        (PartContent::Container(is), tail, 1.0, slide(from_end, tail_core, run)),
    ]
}
