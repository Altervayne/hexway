//! The pictures of the Making room row: a small screen with its top bar, a
//! maximized window, and what the dock makes of it, in the colours of the look
//! in use. A picture that plays starts from a smaller window that then fills
//! the screen.

// -- Std Imports --
use std::time::Duration;

// -- Crate Imports --
use crate::config::{BarStyle, DockRoom};
use crate::render::theme::Palette;
use crate::render::{Color, Easing, Error as RenderError, Fill, LogicalRect, RenderContext, Shape};

pub(super) const PICTURE_HEIGHT: f32 = 92.0;
/// How long a picture plays.
pub(super) const PLAY: Duration = Duration::from_millis(1800);

const RADIUS: f32 = 6.0;
const TOP_BAR: f32 = 7.0;
/// The dock, and how far its foot stands above the screen's: at rest, with the
/// part that shows of one that moves aside, and out of sight.
const DOCK_WIDTH: f32 = 62.0;
const DOCK_HEIGHT: f32 = 18.0;
const DOCK_REST: f32 = 4.0;
const DOCK_ASIDE: f32 = -9.0;
const DOCK_GONE: f32 = -20.0;
/// How far above the screen's foot a window stops over a dock that stays; over
/// one that spreads out it stands on the dock.
const STAYS_ROOM: f32 = 25.0;
/// How far a dock spread out reaches past the screen, where its border goes.
const PAST: f32 = 1.0;
const LINE_WIDTH: f32 = 44.0;
/// The shares of a play: the window grows, the dock is gone, it peeks again.
const GROWS: f32 = 0.35;
const GONE: f32 = 0.6;
const PEEKS: f32 = 0.78;
/// The apps on the dock.
const APPS: [Color; 4] = [
    Color::from_rgb8(0xF2, 0xB3, 0x3D),
    Color::from_rgb8(0x2B, 0x86, 0xE3),
    Color::from_rgb8(0x8A, 0x5C, 0xF0),
    Color::from_rgb8(0xEA, 0x5A, 0x3D),
];
/// The window's lines of text: how far down, and their share of its width.
const TEXT: [(f32, f32); 4] = [(8.0, 0.34), (16.0, 0.62), (24.0, 0.55), (32.0, 0.18)];

fn between(from: f32, to: f32, share: f32) -> f32 {
    from + (to - from) * share
}

/// How far from `start` to `end` of a play `played` is, eased.
fn eased(played: f32, start: f32, end: f32) -> f32 {
    Easing::Decelerate.progress((played - start) / (end - start))
}

/// How far the dock has gone at `played` from its plate to a bar from side to
/// side.
pub(super) fn dock_spread(way: DockRoom, played: f32) -> f32 {
    if way == DockRoom::SpreadsOut { eased(played, GROWS, 1.0) } else { 0.0 }
}

/// How far the dock's foot stands above the screen's at `played`.
pub(super) fn dock_foot(way: DockRoom, played: f32) -> f32 {
    match way {
        DockRoom::SpreadsOut => between(DOCK_REST, 0.0, dock_spread(way, played)),
        DockRoom::MovesAside if played < GONE => between(DOCK_REST, DOCK_GONE, eased(played, GROWS, GONE)),
        DockRoom::MovesAside => between(DOCK_GONE, DOCK_ASIDE, eased(played, PEEKS, 1.0)),
        _ => DOCK_REST,
    }
}

/// Draw `way` in `view`, `played` of the way through, 1 being the still picture.
pub(super) fn draw_picture(
    context: &mut RenderContext<'_>,
    palette: &Palette,
    (view, style): (LogicalRect, BarStyle),
    way: DockRoom,
    played: f32,
) -> Result<(), RenderError> {
    let plate = |bounds: LogicalRect, radius: f32| match style {
        BarStyle::Premium => Shape::RoundedRect { bounds, radius },
        BarStyle::Console => Shape::Rect(bounds),
    };
    // The screen's ground: the accent, quiet, over the window's.
    let ground = Fill::VerticalGradient {
        top: palette.accent.with_alpha(0.45),
        bottom: palette.accent.with_alpha(0.18),
    };
    context.fill_shape(&plate(view, RADIUS), Fill::Solid(palette.surface_control))?;
    context.fill_shape(&plate(view, RADIUS), ground)?;
    context.with_clip(view, |context| {
        if way == DockRoom::AlwaysHides {
            let left = (view.left + view.right - LINE_WIDTH) / 2.0;
            let line = LogicalRect { left, top: view.bottom - 2.0, right: left + LINE_WIDTH, bottom: view.bottom };
            context.fill_shape(&Shape::Rect(line), Fill::Solid(palette.accent))?;
        } else {
            draw_window(context, palette, view, (way, played))?;
            draw_dock(context, palette, view, (dock_foot(way, played), dock_spread(way, played)), &plate)?;
        }
        let bar = LogicalRect { bottom: view.top + TOP_BAR, ..view };
        context.fill_shape(&Shape::Rect(bar), Fill::Solid(palette.surface_base))
    })
}

fn draw_window(
    context: &mut RenderContext<'_>,
    palette: &Palette,
    view: LogicalRect,
    (way, played): (DockRoom, f32),
) -> Result<(), RenderError> {
    let grown = eased(played, GROWS, 1.0);
    let foot = match way {
        DockRoom::Stays => STAYS_ROOM,
        DockRoom::SpreadsOut => DOCK_HEIGHT,
        DockRoom::MovesAside | DockRoom::AlwaysHides => 0.0,
    };
    let side = between(view.width() * 0.22, 0.0, grown);
    let window = LogicalRect {
        left: view.left + side,
        top: view.top + between(16.0, TOP_BAR, grown),
        right: view.right - side,
        bottom: view.bottom - between(34.0, foot, grown),
    };
    context.fill_shape(&Shape::Rect(window), Fill::Solid(palette.surface_raised))?;
    let caption = LogicalRect { bottom: window.top + TOP_BAR, ..window };
    context.fill_shape(&Shape::Rect(caption), Fill::Solid(palette.surface_control))?;
    context.with_clip(window, |context| {
        for (down, share) in TEXT {
            let top = caption.bottom + down;
            let left = window.left + 12.0;
            let bounds = LogicalRect { left, top, right: left + window.width() * share, bottom: top + 3.0 };
            let ink = palette.text_secondary.with_alpha(palette.text_secondary.alpha * 0.55);
            context.fill_shape(&Shape::RoundedRect { bounds, radius: 1.5 }, Fill::Solid(ink))?;
        }
        Ok(())
    })
}

fn draw_dock(
    context: &mut RenderContext<'_>,
    palette: &Palette,
    view: LogicalRect,
    (foot, spread): (f32, f32),
    plate: &dyn Fn(LogicalRect, f32) -> Shape,
) -> Result<(), RenderError> {
    let left = (view.left + view.right - DOCK_WIDTH) / 2.0;
    let bottom = view.bottom - foot;
    let dock = LogicalRect {
        left: between(left, view.left - PAST, spread),
        top: bottom - DOCK_HEIGHT,
        right: between(left + DOCK_WIDTH, view.right + PAST, spread),
        bottom: bottom + PAST * spread,
    };
    let radius = between(5.0, 0.0, spread);
    context.fill_shape(&plate(dock, radius), Fill::Solid(palette.surface_raised))?;
    context.outline_shape(&plate(dock, radius), palette.stroke_strong)?;
    let first = left + (DOCK_WIDTH - 49.0) / 2.0;
    for (index, app) in APPS.into_iter().enumerate() {
        let left = first + index as f32 * 13.0;
        let bounds = LogicalRect { left, top: dock.top + 4.0, right: left + 10.0, bottom: dock.top + 14.0 };
        context.fill_shape(&plate(bounds, 2.5), Fill::Solid(app))?;
    }
    Ok(())
}
