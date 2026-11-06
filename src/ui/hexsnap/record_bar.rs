//! A recording's control bar, on a chip window that takes clicks and never
//! the focus, left out of captures: the bar popup family's plate, 44 DIP
//! tall. During the countdown it shows an idle dot, the seconds left and
//! Cancel; while the recorder starts, the word for it and Stop, since no
//! time may show before the first frame; while recording, the dot and the
//! time (the handle the bar is dragged by), the size, Pause or Resume, Stop,
//! the two sound mutes and Discard, and while paused the dot and the word
//! Paused in the paused colour; and Discard's confirm in its place. What
//! each part looks like is `record_bar_paint`'s.

// -- Crate Imports --
use super::record_bar_paint::{draw_plate, draw_piece};
use crate::config::BarStyle;
use crate::locale::Catalog;
use crate::render::theme::Palette;
use crate::render::{Error as RenderError, Glyph, LogicalPoint, LogicalRect, LogicalSize, RenderContext, TextStyle};
use crate::screen_tools::{Track, Tracks};
use crate::ui::PointerEvent;
use crate::ui::copy::{
    RECORD_CANCEL, RECORD_DISCARD, RECORD_DISCARD_ASK, RECORD_KEEP_RECORDING, RECORD_PAUSE, RECORD_PAUSED,
    RECORD_RECORDING_IN, RECORD_RESUME, RECORD_STARTING, RECORD_STOP,
};
use crate::ui::glyphs::glyph_tools::BIN;
use crate::ui::glyphs::status_glyphs::{PAUSE, PLAY};

/// The room round the plate its shadow is drawn in, the plate's height, its
/// padding left and right, and the room between parts.
pub const MARGIN: f32 = 8.0;
const HEIGHT: f32 = 44.0;
const PADDING: (f32, f32) = (12.0, 8.0);
const GAP: f32 = 8.0;
/// The status cell's narrowest, a button's height and padding, a mark's
/// side, a mute's side, the dot's side and a divider's height.
const STATUS_WIDTH: f32 = 120.0;
pub(super) const BUTTON_HEIGHT: f32 = 28.0;
const BUTTON_PADDING: f32 = 10.0;
pub(super) const MARK: f32 = 14.0;
const MUTE: f32 = 32.0;
pub(super) const DOT: f32 = 10.0;
pub(super) const DIVIDER: f32 = 20.0;

/// What the control bar shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RecordBarFace {
    /// The countdown, with the whole seconds left.
    Countdown { seconds: u32 },
    /// The recorder starts; no frame has come.
    Starting,
    /// Recording or paused: the time, the size, and the tracks and mutes.
    Recording { time: String, size: String, paused: bool, tracks: Tracks, muted: Tracks },
    /// Discard's confirm, its yes armed or not yet.
    Confirm { armed: bool },
}

/// What a click on the control bar asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RecordBarAction {
    Cancel,
    Stop,
    PauseOrResume,
    Mute(Track),
    Discard,
    DiscardYes,
    KeepRecording,
}

/// The dot's state.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Dot {
    Idle,
    Live,
    Paused,
}

/// The ink of words on the bar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Ink {
    Primary,
    Secondary,
    Paused,
}

/// What marks a button before its words.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Mark {
    None,
    Glyph(&'static Glyph),
    /// Stop's red square.
    Stop,
}

/// How a button looks at rest.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Tone {
    Plain,
    /// Stop, on the pressed plate.
    Firm,
    /// Discard, in a muted weight.
    Quiet,
    /// The confirm's Discard, dim until it is armed.
    Critical { armed: bool },
}

/// One part of the bar.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Piece {
    Dot(Dot),
    Words { text: String, style: TextStyle, ink: Ink },
    /// Room that holds the status cell at its narrowest.
    Room(f32),
    Divider,
    Button { action: RecordBarAction, mark: Mark, label: String, tone: Tone },
    /// A track's mute; a track not recorded is dim and takes no click.
    Mute { track: Track, recorded: bool, muted: bool },
}

/// The parts of `face`, worded.
fn pieces(face: &RecordBarFace, catalog: &Catalog) -> Vec<Piece> {
    let words = |text: String, style, ink| Piece::Words { text, style, ink };
    let button = |action, mark, key, tone| Piece::Button { action, mark, label: catalog.text(key).to_owned(), tone };
    match face {
        RecordBarFace::Countdown { seconds } => vec![
            Piece::Dot(Dot::Idle),
            words(catalog.fill(RECORD_RECORDING_IN, [&seconds.to_string()]), TextStyle::BodyStrong, Ink::Primary),
            button(RecordBarAction::Cancel, Mark::None, RECORD_CANCEL, Tone::Plain),
        ],
        RecordBarFace::Starting => vec![
            Piece::Dot(Dot::Idle),
            words(catalog.text(RECORD_STARTING).to_owned(), TextStyle::BodyStrong, Ink::Secondary),
            button(RecordBarAction::Stop, Mark::Stop, RECORD_STOP, Tone::Firm),
        ],
        RecordBarFace::Recording { time, size, paused, tracks, muted } => {
            let mut parts = vec![
                Piece::Dot(if *paused { Dot::Paused } else { Dot::Live }),
                words(time.clone(), TextStyle::BarValue, Ink::Primary),
                words(size.clone(), TextStyle::Caption, Ink::Secondary),
            ];
            if *paused {
                parts.push(words(catalog.text(RECORD_PAUSED).to_owned(), TextStyle::Label, Ink::Paused));
            }
            let (pause_mark, pause_key) = if *paused { (&PLAY, RECORD_RESUME) } else { (&PAUSE, RECORD_PAUSE) };
            parts.extend([
                Piece::Divider,
                button(RecordBarAction::PauseOrResume, Mark::Glyph(pause_mark), pause_key, Tone::Plain),
                button(RecordBarAction::Stop, Mark::Stop, RECORD_STOP, Tone::Firm),
                Piece::Divider,
                Piece::Mute { track: Track::Microphone, recorded: tracks.microphone, muted: muted.microphone },
                Piece::Mute { track: Track::SystemSound, recorded: tracks.system_sound, muted: muted.system_sound },
                Piece::Divider,
                button(RecordBarAction::Discard, Mark::Glyph(&BIN), RECORD_DISCARD, Tone::Quiet),
            ]);
            parts
        }
        RecordBarFace::Confirm { armed } => vec![
            words(catalog.text(RECORD_DISCARD_ASK).to_owned(), TextStyle::BodyStrong, Ink::Primary),
            button(RecordBarAction::DiscardYes, Mark::Glyph(&BIN), RECORD_DISCARD, Tone::Critical { armed: *armed }),
            button(RecordBarAction::KeepRecording, Mark::None, RECORD_KEEP_RECORDING, Tone::Plain),
        ],
    }
}

/// A part's width, by `measure`.
fn width_of(piece: &Piece, measure: &dyn Fn(&str, TextStyle) -> f32) -> f32 {
    match piece {
        Piece::Dot(_) => DOT,
        Piece::Words { text, style, .. } => measure(text, *style).ceil(),
        Piece::Room(width) => *width,
        Piece::Divider => 1.0,
        Piece::Button { mark, label, .. } => {
            let mark = if *mark == Mark::None { 0.0 } else { MARK + 6.0 };
            BUTTON_PADDING * 2.0 + mark + measure(label, TextStyle::Body).ceil()
        }
        Piece::Mute { .. } => MUTE,
    }
}

/// The parts of `face` and where each goes on a plate starting at `left`,
/// with the status cell held at its narrowest, and the plate's width.
fn laid(face: &RecordBarFace, catalog: &Catalog, measure: &dyn Fn(&str, TextStyle) -> f32) -> (Vec<(f32, f32, Piece)>, f32) {
    let mut parts = pieces(face, catalog);
    if let Some(divider) = parts.iter().position(|piece| *piece == Piece::Divider) {
        let status: f32 = parts[..divider].iter().map(|piece| width_of(piece, measure)).sum::<f32>() + GAP * (divider - 1) as f32;
        if status < STATUS_WIDTH {
            parts.insert(divider, Piece::Room(STATUS_WIDTH - status - GAP));
        }
    }
    let mut left = PADDING.0;
    let mut placed = Vec::with_capacity(parts.len());
    for piece in parts {
        let width = width_of(&piece, measure);
        placed.push((left, width, piece));
        left += width + GAP;
    }
    (placed, left - GAP + PADDING.1)
}

/// The window's size for `face`, its margin included.
pub fn record_bar_size(face: &RecordBarFace, catalog: &Catalog, measure: &dyn Fn(&str, TextStyle) -> f32) -> LogicalSize {
    let (_, width) = laid(face, catalog, measure);
    LogicalSize { width: width + MARGIN * 2.0, height: HEIGHT + MARGIN * 2.0 }
}

/// The control bar's pointer state and where its buttons and handle were
/// drawn.
#[derive(Debug, Default)]
pub struct RecordBar {
    hits: Vec<(LogicalRect, RecordBarAction)>,
    /// The status cell, which drags the bar.
    handle: Option<LogicalRect>,
    hover: Option<RecordBarAction>,
    pressed: Option<RecordBarAction>,
}

impl RecordBar {
    /// Draw `face` filling the window; every click's place is kept for
    /// `on_pointer`.
    pub fn draw(
        &mut self,
        context: &mut RenderContext<'_>,
        (palette, style): (&Palette, BarStyle),
        face: &RecordBarFace,
        catalog: &Catalog,
    ) -> Result<(), RenderError> {
        let measure = |text: &str, style: TextStyle| context.measure_text(text, style).width;
        let (parts, width) = laid(face, catalog, &measure);
        let plate = LogicalRect { left: MARGIN, top: MARGIN, right: MARGIN + width, bottom: MARGIN + HEIGHT };
        draw_plate(context, (palette, style), plate)?;
        (self.hits, self.handle) = (Vec::new(), None);
        let middle = (plate.top + plate.bottom) / 2.0;
        for (left, part_width, piece) in &parts {
            let height = match piece {
                Piece::Button { .. } => BUTTON_HEIGHT,
                Piece::Mute { .. } => MUTE,
                _ => HEIGHT,
            };
            let (part_left, half) = (plate.left + left, height / 2.0);
            let bounds = LogicalRect { left: part_left, top: middle - half, right: part_left + part_width, bottom: middle + half };
            let action = match piece {
                Piece::Button { action, .. } => Some(*action),
                Piece::Mute { track, recorded: true, .. } => Some(RecordBarAction::Mute(*track)),
                _ => None,
            };
            let lit = action.is_some_and(|action| self.hover == Some(action));
            let pressed = action.is_some_and(|action| self.pressed == Some(action));
            draw_piece(context, (palette, style), (bounds, piece), (lit, pressed))?;
            if let Some(action) = action {
                self.hits.push((bounds, action));
            }
        }
        if matches!(face, RecordBarFace::Recording { .. }) {
            let divider = parts.iter().find(|(_, _, piece)| *piece == Piece::Divider).map_or(plate.right, |(left, ..)| plate.left + left);
            self.handle = Some(LogicalRect { right: divider, ..plate });
        }
        Ok(())
    }

    /// A pointer event in the window's DIPs: whether to draw again, and the
    /// action a click completed.
    pub fn on_pointer(&mut self, event: PointerEvent) -> (bool, Option<RecordBarAction>) {
        let before = (self.hover, self.pressed);
        let mut chosen = None;
        match event {
            PointerEvent::Moved { position } => self.hover = self.hit(position),
            PointerEvent::Exited => (self.hover, self.pressed) = (None, None),
            PointerEvent::Pressed { position } => self.pressed = self.hit(position),
            PointerEvent::Released { position } => {
                let hit = self.hit(position);
                if hit.is_some() && hit == self.pressed.take() {
                    chosen = hit;
                }
            }
        }
        ((self.hover, self.pressed) != before, chosen)
    }

    /// Whether a press at `position` takes the bar's handle, to drag it.
    pub fn grabs(&self, position: LogicalPoint) -> bool {
        self.handle.is_some_and(|handle| handle.contains(position))
    }

    fn hit(&self, position: LogicalPoint) -> Option<RecordBarAction> {
        self.hits.iter().find(|(bounds, _)| bounds.contains(position)).map(|(_, action)| *action)
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{Piece, RecordBarAction, RecordBarFace, STATUS_WIDTH, laid, pieces};
    use crate::locale::Catalog;
    use crate::render::TextStyle;
    use crate::screen_tools::{Track, Tracks};

    fn recording(paused: bool) -> RecordBarFace {
        let tracks = Tracks { microphone: true, system_sound: false };
        RecordBarFace::Recording { time: "00:12".to_owned(), size: "48 MB".to_owned(), paused, tracks, muted: Tracks::default() }
    }

    fn actions(face: &RecordBarFace) -> Vec<RecordBarAction> {
        let parts = pieces(face, Catalog::english());
        parts.iter().filter_map(|piece| match piece {
            Piece::Button { action, .. } => Some(*action),
            Piece::Mute { track, recorded: true, .. } => Some(RecordBarAction::Mute(*track)),
            _ => None,
        }).collect()
    }

    #[test]
    fn each_face_offers_only_what_its_stage_can_do() {
        assert_eq!(actions(&RecordBarFace::Countdown { seconds: 3 }), [RecordBarAction::Cancel]);
        assert_eq!(actions(&RecordBarFace::Starting), [RecordBarAction::Stop], "no time and no pause before the first frame");
        let live = [RecordBarAction::PauseOrResume, RecordBarAction::Stop, RecordBarAction::Mute(Track::Microphone), RecordBarAction::Discard];
        assert_eq!(actions(&recording(false)), live, "a track not recorded has no mute");
        assert_eq!(actions(&recording(true)), live);
        assert_eq!(actions(&RecordBarFace::Confirm { armed: false }), [RecordBarAction::DiscardYes, RecordBarAction::KeepRecording]);
    }

    #[test]
    fn paused_says_so_in_words_and_the_status_cell_keeps_its_width() {
        let parts = pieces(&recording(true), Catalog::english());
        assert!(parts.iter().any(|piece| matches!(piece, Piece::Words { text, .. } if text == "Paused")));
        let narrow = |_: &str, _: TextStyle| 10.0;
        let (placed, _) = laid(&recording(false), Catalog::english(), &narrow);
        let divider = placed.iter().find(|(_, _, piece)| *piece == Piece::Divider).expect("a divider");
        assert_eq!(divider.0, 12.0 + STATUS_WIDTH + 8.0, "the cell holds 120 DIP before its divider");
    }
}
