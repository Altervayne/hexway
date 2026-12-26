//! The pictures of the Making room row: a small screen with its top bar, a
//! maximized window, and what the dock makes of it, in the look in use over the
//! scene every picture stands on. A picture that plays starts from a smaller
//! window that then fills the screen.

// -- Std Imports --
use std::time::Duration;

// -- Crate Imports --
use super::pictures::{Look, Sketch, TOP};
use crate::config::DockRoom;
use crate::render::theme::Palette;
use crate::render::{Easing, Error as RenderError};

/// How long a picture plays.
pub(super) const PLAY: Duration = Duration::from_millis(1800);

/// A window's caption.
const CAPTION: f32 = 8.0;
/// The dock, and how far its foot stands above the screen's: at rest, with the
/// part that shows of one that moves aside, and out of sight.
const DOCK_HEIGHT: f32 = 20.0;
const DOCK_REST: f32 = 4.0;
const DOCK_ASIDE: f32 = -11.0;
const DOCK_GONE: f32 = -22.0;
/// How far above the screen's foot a window stops over a dock that stays; over
/// one that spreads out it stands on the dock.
const STAYS_ROOM: f32 = 27.0;
/// How far a dock spread out reaches past the screen, where its border goes.
const PAST: f32 = 1.0;
const LINE_WIDTH: f32 = 44.0;
/// The shares of a play: the window grows, the dock is gone, it peeks again.
const GROWS: f32 = 0.35;
const GONE: f32 = 0.6;
const PEEKS: f32 = 0.78;
/// The apps on the dock, an app's side, from one to the next, and the dock's
/// padding.
const APPS: usize = 4;
const APP: f32 = 10.0;
const APP_STEP: f32 = 13.0;
const PADDING: f32 = 5.0;
/// The window's lines of text: how far down, and their share of its width.
const TEXT: [(f32, f32); 4] = [(16.0, 0.34), (24.0, 0.62), (32.0, 0.55), (40.0, 0.18)];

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

/// Draw `way` over the scene, `played` of the way through, 1 being the still
/// picture, for `look` in dock form.
pub(super) fn draw_room(sketch: &mut Sketch<'_, '_>, look: &Look, (width, height): (f32, f32), (way, played): (DockRoom, f32)) -> Result<(), RenderError> {
    if way == DockRoom::AlwaysHides {
        sketch.fill(((width - LINE_WIDTH) / 2.0, height - 2.0, LINE_WIDTH, 2.0), 0.0, look.palette().accent)?;
    } else {
        draw_window(sketch, look.panel(), (width, height), (way, played))?;
        draw_dock(sketch, look, (width, height), (dock_foot(way, played), dock_spread(way, played)))?;
    }
    sketch.top_bar(look, width)
}

fn draw_window(
    sketch: &mut Sketch<'_, '_>,
    palette: &Palette,
    (width, height): (f32, f32),
    (way, played): (DockRoom, f32),
) -> Result<(), RenderError> {
    let grown = eased(played, GROWS, 1.0);
    let foot = match way {
        DockRoom::Stays => STAYS_ROOM,
        DockRoom::SpreadsOut => DOCK_HEIGHT,
        DockRoom::MovesAside | DockRoom::AlwaysHides => 0.0,
    };
    let side = between(width * 0.22, 0.0, grown);
    let top = between(20.0, TOP, grown);
    let bottom = height - between(34.0, foot, grown);
    let wide = width - 2.0 * side;
    sketch.fill((side, top, wide, bottom - top), 0.0, palette.surface_raised)?;
    sketch.fill((side, top, wide, CAPTION), 0.0, palette.surface_control)?;
    sketch.clipped((side, top, wide, bottom - top), |sketch| {
        for (down, share) in TEXT {
            sketch.fill((side + 12.0, top + down, wide * share, 3.0), 1.5, palette.text_secondary)?;
        }
        Ok(())
    })
}

fn draw_dock(sketch: &mut Sketch<'_, '_>, look: &Look, (width, height): (f32, f32), (foot, spread): (f32, f32)) -> Result<(), RenderError> {
    let tiles = APPS + usize::from(!look.is_cornered());
    let dock_width = 2.0 * PADDING + tiles as f32 * APP_STEP - (APP_STEP - APP);
    let left = ((width - dock_width) / 2.0).round();
    let top = height - foot - DOCK_HEIGHT;
    let from = between(left, -PAST, spread);
    let dock = (from, top, between(left + dock_width, width + PAST, spread) - from, DOCK_HEIGHT + PAST * spread);
    sketch.plate(look.palette(), look.style(), dock, between(6.0, 0.0, spread))?;
    let mut x = left + PADDING;
    if !look.is_cornered() {
        sketch.start_tile(look, (x, top + PADDING), APP)?;
        x += APP_STEP;
    }
    for index in 0..APPS {
        sketch.app(index, (x + index as f32 * APP_STEP, top + PADDING), APP)?;
    }
    Ok(())
}
