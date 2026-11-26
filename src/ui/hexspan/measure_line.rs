//! Hexspan's marks over a frozen screen. A level or upright measurement is a
//! halo hairline along its pixels with an end cap on the pixel just past
//! each end, so its end pixels stay in view; a cap is 12 DIP, 16 where its
//! end snapped, an odd count of device pixels so it centres on the core. A
//! slanted line is drawn smooth, caps and all. The edges a line's ends
//! snapped to show along their length in the accent, a box's border lies
//! just outside the pixels it measures, and while Line or Box aims, guides
//! cross at the pointer, stopping 8 DIP short of it. Each measurement's
//! label is placed by its kind and kept on the screen.

// -- Crate Imports --
use crate::config::BarStyle;
use crate::render::theme::{HALO_ALPHA, InstrumentPalette};
use crate::render::{Error as RenderError, LogicalPoint, LogicalRect, LogicalSize, RenderContext};
use crate::screen_tools::{Axis, LineMeasure, SnappedEdge, VirtualPoint, VirtualRect};
use crate::ui::instruments::frame_space::FrameSpace;
use crate::ui::instruments::halo_line::{Flanks, halo_column, halo_row};
use crate::ui::instruments::placement::{kept_inside, over_corner};
use crate::ui::instruments::readout::{ReadoutLines, draw_readout, readout_size};

/// A label's distance from what it reads, and the room it keeps from the
/// screen's edges.
const LABEL_GAP: f32 = 8.0;
const LABEL_MARGIN: f32 = 6.0;
/// The gap between a box's border and its label.
const BOX_LABEL_GAP: f32 = 6.0;

/// Where the marks go and how they look: the overlay's pixels, the screen
/// on the desktop and in DIPs, the palette and the style.
#[derive(Clone, Copy)]
pub(super) struct MarkKit<'a> {
    pub(super) space: FrameSpace,
    pub(super) bounds: VirtualRect,
    pub(super) screen: LogicalRect,
    pub(super) palette: &'a InstrumentPalette,
    pub(super) style: BarStyle,
}

/// Half a cap's length in device pixels, leaving out its middle one.
fn cap_half(space: FrameSpace, snapped: bool) -> i32 {
    let length = space.pixels_of(if snapped { 16.0 } else { 12.0 });
    let odd = if length % 2 == 0 { length + 1 } else { length };
    (odd - 1) / 2
}

/// A level measurement on row `y` over columns `from` to `to`, with caps;
/// `snapped` says which ends snapped.
pub(super) fn measure_row(
    context: &mut RenderContext<'_>,
    kit: MarkKit<'_>,
    (from, to): (i32, i32),
    y: i32,
    snapped: (bool, bool),
) -> Result<(), RenderError> {
    let pen = (kit.space, kit.palette);
    let core = (kit.palette.accent, Flanks::Both);
    if to > from {
        halo_row(context, pen, (from, to), y, core)?;
    }
    let (first, last) = (cap_half(kit.space, snapped.0), cap_half(kit.space, snapped.1));
    halo_column(context, pen, from - 1, (y - first, y + first), core)?;
    halo_column(context, pen, to + 1, (y - last, y + last), core)
}

/// An upright measurement on column `x` over rows `from` to `to`, with caps.
pub(super) fn measure_column(
    context: &mut RenderContext<'_>,
    kit: MarkKit<'_>,
    x: i32,
    (from, to): (i32, i32),
    snapped: (bool, bool),
) -> Result<(), RenderError> {
    let pen = (kit.space, kit.palette);
    let core = (kit.palette.accent, Flanks::Both);
    if to > from {
        halo_column(context, pen, x, (from, to), core)?;
    }
    let (first, last) = (cap_half(kit.space, snapped.0), cap_half(kit.space, snapped.1));
    halo_row(context, pen, (x - first, x + first), from - 1, core)?;
    halo_row(context, pen, (x - last, x + last), to + 1, core)
}

/// A line, the edges its ends snapped to, and its label, whose plate comes
/// back.
pub(super) fn draw_line_measure(
    context: &mut RenderContext<'_>,
    kit: MarkKit<'_>,
    (line, edges): (LineMeasure, &[SnappedEdge]),
    lines: &ReadoutLines,
) -> Result<LogicalRect, RenderError> {
    let pen = (kit.space, kit.palette);
    for edge in edges {
        let core = (kit.palette.accent, Flanks::Both);
        match edge.axis {
            Axis::Horizontal => halo_column(context, pen, edge.outside, (edge.run.start, edge.run.end), core)?,
            Axis::Vertical => halo_row(context, pen, (edge.run.start, edge.run.end), edge.outside, core)?,
        }
    }
    let (from, to) = (line.from.point, line.to.point);
    let ends = if (from.x, from.y) <= (to.x, to.y) { (line.from, line.to) } else { (line.to, line.from) };
    if from.y == to.y {
        let snapped = (ends.0.snapped_x.is_some(), ends.1.snapped_x.is_some());
        measure_row(context, kit, (ends.0.point.x, ends.1.point.x), from.y, snapped)?;
    } else if from.x == to.x {
        let snapped = (ends.0.snapped_y.is_some(), ends.1.snapped_y.is_some());
        measure_column(context, kit, from.x, (ends.0.point.y, ends.1.point.y), snapped)?;
    } else {
        draw_slanted(context, kit, line)?;
    }
    let size = readout_size(context, lines, kit.style);
    let origin = kept_inside(line_label(kit, line, size), size, kit.screen, LABEL_MARGIN);
    draw_readout(context, (kit.palette, kit.style), lines, origin)
}

/// Where a line's label of `size` goes: above a level line, right of an
/// upright one, and beside a slanted one's midpoint on its upper side.
fn line_label(kit: MarkKit<'_>, line: LineMeasure, size: LogicalSize) -> LogicalPoint {
    let (from, to) = (line.from.point, line.to.point);
    let (start, end) = (kit.space.centre(from), kit.space.centre(to));
    let middle = LogicalPoint { x: (start.x + end.x) / 2.0, y: (start.y + end.y) / 2.0 };
    let pixel = kit.space.pixel();
    if from.y == to.y {
        let top = kit.space.corner(from).y - 2.0 * pixel - LABEL_GAP * 2.0 - size.height;
        return LogicalPoint { x: middle.x - size.width / 2.0, y: top };
    }
    if from.x == to.x {
        return LogicalPoint { x: middle.x + 2.0 * pixel + LABEL_GAP, y: middle.y - size.height / 2.0 };
    }
    let (across, down) = (end.x - start.x, end.y - start.y);
    let length = across.hypot(down);
    let (mut up_x, mut up_y) = (down / length, -across / length);
    if up_y > 0.0 {
        (up_x, up_y) = (-up_x, -up_y);
    }
    let reach = LABEL_GAP + up_x.abs() * size.width / 2.0 + up_y.abs() * size.height / 2.0;
    LogicalPoint {
        x: middle.x + up_x * reach - size.width / 2.0,
        y: middle.y + up_y * reach - size.height / 2.0,
    }
}

/// A slanted line and its caps, smooth: a halo three device pixels wide,
/// then the one device pixel core.
fn draw_slanted(context: &mut RenderContext<'_>, kit: MarkKit<'_>, line: LineMeasure) -> Result<(), RenderError> {
    let (start, end) = (kit.space.centre(line.from.point), kit.space.centre(line.to.point));
    let angle = (end.y - start.y).atan2(end.x - start.x);
    let (normal_x, normal_y) = (-angle.sin(), angle.cos());
    let pixel = kit.space.pixel();
    let halo = kit.palette.surface_base.with_alpha(HALO_ALPHA);
    for (ink, width) in [(halo, 3.0 * pixel), (kit.palette.accent, pixel)] {
        context.draw_line(start, end, width, ink)?;
        for (at, snapped) in [(start, line.from.is_snapped()), (end, line.to.is_snapped())] {
            let reach = if snapped { 8.0 } else { 6.0 };
            let from = LogicalPoint { x: at.x - normal_x * reach, y: at.y - normal_y * reach };
            let to = LogicalPoint { x: at.x + normal_x * reach, y: at.y + normal_y * reach };
            context.draw_line(from, to, width, ink)?;
        }
    }
    Ok(())
}

/// A box's border, just outside `area`, and its label over its corner,
/// whose plate comes back.
pub(super) fn draw_box_measure(
    context: &mut RenderContext<'_>,
    kit: MarkKit<'_>,
    area: VirtualRect,
    lines: &ReadoutLines,
) -> Result<LogicalRect, RenderError> {
    let pen = (kit.space, kit.palette);
    let accent = kit.palette.accent;
    let (left, top, right, bottom) = (area.left - 1, area.top - 1, area.right, area.bottom);
    halo_row(context, pen, (left, right), top, (accent, Flanks::Before))?;
    halo_row(context, pen, (left, right), bottom, (accent, Flanks::After))?;
    halo_column(context, pen, left, (top, bottom), (accent, Flanks::Before))?;
    halo_column(context, pen, right, (top, bottom), (accent, Flanks::After))?;
    let size = readout_size(context, lines, kit.style);
    let framed = kit.space.rect(left, top - 1, right + 1, bottom + 2);
    let origin = over_corner(framed, size, BOX_LABEL_GAP, kit.screen);
    let origin = kept_inside(origin, size, kit.screen, LABEL_MARGIN);
    draw_readout(context, (kit.palette, kit.style), lines, origin)
}

/// The guides through the pointer's pixel, across the screen.
pub(super) fn draw_guides(context: &mut RenderContext<'_>, kit: MarkKit<'_>, at: VirtualPoint) -> Result<(), RenderError> {
    let pen = (kit.space, kit.palette);
    let core = (kit.palette.text_primary, Flanks::Both);
    let gap = kit.space.pixels_of(LABEL_GAP);
    let bounds = kit.bounds;
    if at.x - gap > bounds.left {
        halo_row(context, pen, (bounds.left, at.x - gap - 1), at.y, core)?;
    }
    if at.x + gap + 1 < bounds.right {
        halo_row(context, pen, (at.x + gap + 1, bounds.right - 1), at.y, core)?;
    }
    if at.y - gap > bounds.top {
        halo_column(context, pen, at.x, (bounds.top, at.y - gap - 1), core)?;
    }
    if at.y + gap + 1 < bounds.bottom {
        halo_column(context, pen, at.x, (at.y + gap + 1, bounds.bottom - 1), core)?;
    }
    Ok(())
}
