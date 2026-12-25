//! The media controls on the bar: Windows' current session's art and words,
//! then previous, play and pause, and next, which act on the bar itself with
//! no panel and no focus. Playing, pause sits on a held plate; paused, play
//! stands plain and neutral, since a paused player can sit for minutes and
//! the bar's one orange at rest is the mark's line. A button the player
//! reports unavailable is drawn disabled. Words fill the title area as the
//! fit allows: two lines on a docked 48 bar, one line elsewhere, the artist
//! only when both fit whole, and none once the bar is tight. The progress
//! line is drawn by the bar along its screen edge.

// Submodules.
mod art;
mod parts;
mod progress;
mod vertical;

// -- Std Imports --
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Instant;

// -- Crate Imports --
use crate::render::theme::Palette;
use crate::render::{
    Error as RenderError, Fill, LogicalRect, RenderContext, Shape, TextAlignment, TextStyle,
};
use crate::ui::bar::{BarLook, BarSpec, MediaFit, WidgetFrame};
use crate::ui::glyphs::status_glyphs::{NEXT, PAUSE, PLAY, PREVIOUS};
use crate::ui::status::{MediaShown, Playback};
use crate::ui::widget::{Widget, WidgetAction};

pub(in crate::ui) use art::{art_key, draw_art};
pub use parts::MediaPart;
pub(in crate::ui) use parts::{ChipParts, chip_parts};
pub(in crate::ui) use progress::{draw_progress, fill_length, fill_moved};

/// The gap between the art and the words.
const ART_GAP: f32 = 8.0;
/// The transport glyphs' side on the bar.
const BUTTON_GLYPH: f32 = 16.0;

/// What the media controls share with their bar: the session shown, the
/// part under the pointer and the part pressed, and the progress line's fill
/// as last drawn.
#[derive(Default)]
pub(in crate::ui) struct MediaChipState {
    pub(in crate::ui) shown: Option<MediaShown>,
    pub(in crate::ui) hovered: Option<MediaPart>,
    pub(in crate::ui) pressed: Option<MediaPart>,
    pub(in crate::ui) drawn_fill: Cell<Option<f32>>,
    /// Motion is off: the progress line stands where the player last
    /// reported, moving only on what it reports.
    pub(in crate::ui) still: Cell<bool>,
}

impl MediaChipState {
    /// The moment the progress line is drawn for: now, or with motion off
    /// the moment the player last reported.
    pub(in crate::ui) fn moment(&self) -> Instant {
        match self.shown.as_ref().and_then(|shown| shown.timeline) {
            Some(anchor) if self.still.get() => anchor.at,
            _ => Instant::now(),
        }
    }

    /// Whether the player takes `part` now.
    pub(in crate::ui) fn allows(&self, part: MediaPart) -> bool {
        let Some(shown) = &self.shown else {
            return false;
        };
        match part {
            MediaPart::Title => true,
            MediaPart::Previous => shown.transport.previous,
            MediaPart::Next => shown.transport.next,
            MediaPart::PlayPause => shown.transport.toggles(shown.playback),
        }
    }
}

pub(in crate::ui) struct MediaChip {
    state: Rc<RefCell<MediaChipState>>,
}

impl MediaChip {
    pub(in crate::ui) fn new(state: Rc<RefCell<MediaChipState>>) -> MediaChip {
        MediaChip { state }
    }
}

impl Widget for MediaChip {
    fn is_interactive(&self) -> bool {
        true
    }

    fn on_click(&self) -> WidgetAction {
        WidgetAction::OpenMedia
    }

    fn draw(&self, context: &mut RenderContext<'_>, frame: &WidgetFrame<'_>) -> Result<(), RenderError> {
        let spec = frame.look.spec;
        let palette = frame.look.palette;
        let state = self.state.borrow();
        let parts = chip_parts(spec, frame.bounds, frame.media_fit);
        draw_art(context, parts.art, state.shown.as_ref(), palette, spec.is_console())?;
        if spec.is_wide() {
            vertical::draw_wide_words(context, &parts, frame.media_fit, &state, palette)?;
        } else if !spec.is_slim() && frame.media_fit == MediaFit::Full {
            draw_words(context, spec, &parts, &state, palette)?;
        }
        draw_buttons(context, frame.look, &parts, &state)?;
        if spec.is_slim() || spec.is_wide() {
            vertical::draw_inner_progress(context, spec, frame.bounds, frame.media_fit, &state, palette, state.moment())?;
        }
        Ok(())
    }
}

/// The title and the artist in the title area, after the art.
fn draw_words(
    context: &mut RenderContext<'_>,
    spec: &BarSpec,
    parts: &ChipParts,
    state: &MediaChipState,
    palette: &Palette,
) -> Result<(), RenderError> {
    let Some(shown) = &state.shown else {
        return Ok(());
    };
    let room = LogicalRect {
        left: parts.art.right + ART_GAP,
        right: parts.title.right - ART_GAP,
        ..parts.title
    };
    let middle = (room.top + room.bottom) / 2.0;
    let (title, artist) = (shown.title.as_str(), shown.artist.as_str());
    if !spec.is_islands() && room.height() >= 40.0 {
        let line = |top: f32, height: f32| LogicalRect { top, bottom: top + height, ..room };
        context.draw_text(title, TextStyle::BodyStrong, line(middle - 18.0, 20.0), palette.text_primary, TextAlignment::Leading)?;
        return context.draw_text(artist, TextStyle::Caption, line(middle + 2.0, 16.0), palette.text_secondary, TextAlignment::Leading);
    }
    let title_width = context.measure_text(title, TextStyle::BodyStrong).width.ceil();
    let rest = format!(" - {artist}");
    let rest_width = context.measure_text(&rest, TextStyle::Caption).width.ceil();
    let both = !artist.is_empty() && title_width + rest_width <= room.width();
    context.draw_text(title, TextStyle::BodyStrong, room, palette.text_primary, TextAlignment::Leading)?;
    if both {
        let after = LogicalRect {
            left: room.left + title_width,
            ..room
        };
        context.draw_text(&rest, TextStyle::Caption, after, palette.text_secondary, TextAlignment::Leading)?;
    }
    Ok(())
}

/// Previous, play or pause, and next: the playing state on a held plate,
/// the pressed part on the pressed plate, an unavailable button disabled.
fn draw_buttons(
    context: &mut RenderContext<'_>,
    look: &BarLook<'_>,
    parts: &ChipParts,
    state: &MediaChipState,
) -> Result<(), RenderError> {
    let (spec, palette) = (look.spec, look.palette);
    let Some(shown) = &state.shown else {
        return Ok(());
    };
    let playing = shown.playback == Playback::Playing;
    let buttons = [
        (MediaPart::Previous, &PREVIOUS),
        (MediaPart::PlayPause, if playing { &PAUSE } else { &PLAY }),
        (MediaPart::Next, &NEXT),
    ];
    for (part, glyph) in buttons {
        let Some(rect) = parts.rect_of(part) else {
            continue;
        };
        let enabled = state.allows(part);
        let plate = if enabled && state.pressed == Some(part) {
            Some(look.pressed_plate())
        } else if part == MediaPart::PlayPause && playing {
            Some(look.held_plate())
        } else {
            None
        };
        if let Some(colour) = plate {
            context.fill_shape(&button_plate(spec, rect), Fill::Solid(colour))?;
        }
        let inset = (rect.width() - BUTTON_GLYPH) / 2.0;
        let glyph_box = LogicalRect {
            left: rect.left + inset,
            top: rect.top + inset,
            right: rect.right - inset,
            bottom: rect.bottom - inset,
        };
        let colour = if enabled { palette.text_primary } else { palette.text_disabled };
        context.fill_glyph(glyph, glyph_box, colour)?;
    }
    Ok(())
}

/// A transport button's plate: rounded, or chamfered on console.
pub(in crate::ui) fn button_plate(spec: &BarSpec, bounds: LogicalRect) -> Shape {
    if spec.is_console() {
        Shape::Chamfer { bounds, cut: 2.0 }
    } else {
        Shape::RoundedRect { bounds, radius: 6.0 }
    }
}
