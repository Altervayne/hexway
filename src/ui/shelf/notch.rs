//! The notch as the pointer and time move it: at rest a swell with its cells,
//! flat with the bar over a maximized window, while the pointer rests on it a
//! little deeper and wider, a line of words under the bar's own, and once
//! opened (`open`) as large as its card. At rest it asks for no frame and no
//! wait.

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::card::ShelfCard;
use super::outline::{NOTCH_REST_WIDTH, REST_HEIGHT};
use super::receive::Tile;
use super::spring::Spring;
use super::words::{ShelfSummary, WIDEST, WORDS_FOOT, Words};
use crate::locale::Catalog;
use crate::render::theme::{GlassBar, Palette};
use crate::render::{LogicalSize, MeasureContext, MotionScale, Stop};

/// How long the pointer rests on the notch before it says what it holds, and
/// how long it may leave it for before it folds again.
pub(super) const RESTS: Duration = Duration::from_millis(120);
pub(super) const LEAVES: Duration = Duration::from_millis(220);
/// How long the words take to come and to go, and to come where nothing moves
/// but fades are kept.
const WORDS_COME: Duration = Duration::from_millis(150);
const WORDS_GO: Duration = Duration::from_millis(70);
const WORDS_FADE: Duration = Duration::from_millis(180);
/// How long until the next frame where no composed frame asks for it.
const NEXT_FRAME: Duration = Duration::from_millis(8);

/// The narrowest notch words make, and how much of the screen stays beside it.
const NARROWEST: f32 = 172.0;
const SCREEN_SIDES: f32 = 40.0;
/// How much past a size its spring may go, of the way there.
pub(super) const OVERSHOOT: f32 = 0.05;
/// As deep as nothing hanging from the line.
pub(super) const FLAT_HEIGHT: f32 = 31.0;

/// What one frame is drawn with.
#[derive(Clone, Copy)]
pub struct NotchFrame<'a> {
    pub palette: &'a Palette,
    /// The look on glass, while the frame is drawn on it.
    pub glass: Option<&'a GlassBar>,
    /// The bar's tint along it, where a lens thins it.
    pub tint: &'a [Stop],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Stage {
    Rest,
    Says,
    Open,
    /// Files are dragged over it, on the card it is open on or on none.
    Receives { on_card: bool },
}

impl Stage {
    pub(super) fn receives(self) -> bool {
        matches!(self, Stage::Receives { .. })
    }
}

/// The notch and how far it has got.
#[derive(Debug)]
pub struct ShelfNotch {
    pub(super) console: bool,
    /// The band it hangs from: how high, and across the whole window.
    pub(super) band: LogicalSize,
    /// How high the screen is under the band's top.
    screen_high: f32,
    pub(super) files: usize,
    pub(super) words: Words,
    /// What it opens into, kept while that goes out of sight.
    pub(super) card: Option<ShelfCard>,
    /// Where files dragged over it land.
    pub(super) tile: Tile,
    pub(super) stage: Stage,
    /// A maximized window lies under it.
    flat: bool,
    /// The stage it goes to once the pointer has rested or been away long
    /// enough.
    pub(super) turns: Option<(Instant, Stage)>,
    pub(super) pointed: bool,
    pub(super) width: Spring,
    pub(super) height: Spring,
    /// The sizes it set out from, or was still on its way to, which its window
    /// holds until it is there.
    pub(super) from: (f32, f32),
    /// How far the words, the card and the tile have come into sight, to 1.
    pub(super) said: f32,
    pub(super) opened: f32,
    pub(super) received: f32,
    /// How far the pointer goes before a pressed file is dragged.
    pub(super) drag_distance: (f32, f32),
    motion: MotionScale,
    stepped: Option<Instant>,
}

impl ShelfNotch {
    pub fn new(console: bool, band: LogicalSize) -> ShelfNotch {
        ShelfNotch {
            console,
            band,
            screen_high: 0.0,
            files: 0,
            words: Words::default(),
            card: None,
            tile: Tile::default(),
            stage: Stage::Rest,
            flat: false,
            turns: None,
            pointed: false,
            width: Spring::at(NOTCH_REST_WIDTH),
            height: Spring::at(REST_HEIGHT),
            from: (NOTCH_REST_WIDTH, REST_HEIGHT),
            said: 0.0,
            opened: 0.0,
            received: 0.0,
            drag_distance: (4.0, 4.0),
            motion: MotionScale::Full,
            stepped: None,
        }
    }

    /// How high its window has to be: as deep as it hangs, and what it goes
    /// past that. Without a card, one height for all it does.
    pub fn window_height(&self) -> f32 {
        let carded = self.card.as_ref().map_or(0.0, |card| card.hangs().1.max(self.from.1));
        ShelfNotch::holding(carded.max(ShelfNotch::closed_depth()))
    }

    /// How high the window of one that is closed is.
    pub fn closed_window_height() -> f32 {
        ShelfNotch::holding(ShelfNotch::closed_depth())
    }

    fn closed_depth() -> f32 {
        Tile::hangs().1.max(WORDS_FOOT)
    }

    fn holding(depth: f32) -> f32 {
        (depth + (depth - FLAT_HEIGHT) * OVERSHOOT).ceil() + 1.0
    }

    /// The screen a card is laid out on.
    pub(super) fn screen(&self) -> LogicalSize {
        LogicalSize { width: self.band.width, height: self.screen_high }
    }

    /// Whether it lies over a maximized window, so that at rest nothing hangs
    /// over it. Returns whether that is new.
    pub fn lie_flat(&mut self, flat: bool, now: Instant) -> bool {
        let changed = std::mem::replace(&mut self.flat, flat) != flat;
        if changed {
            self.set_out(now);
        }
        changed
    }

    /// Take the bar's look and size, and how high the screen is under its top.
    /// Returns whether it draws otherwise.
    pub fn follow_bar(&mut self, console: bool, band: LogicalSize, screen_high: f32) -> bool {
        self.screen_high = screen_high;
        let changed = (self.console, self.band) != (console, band);
        (self.console, self.band) = (console, band);
        if changed {
            self.set_out(Instant::now());
        }
        changed
    }

    pub fn follow_motion(&mut self, motion: MotionScale) {
        self.motion = motion;
    }

    /// Say `summary` in the words of `catalog`, `measure` giving their room.
    /// Returns whether it draws otherwise.
    pub fn say(&mut self, summary: &ShelfSummary, catalog: &Catalog, measure: &MeasureContext<'_>) -> bool {
        let words = Words::of(summary, catalog, measure);
        if (&words, summary.files) == (&self.words, self.files) {
            return false;
        }
        (self.words, self.files) = (words, summary.files);
        self.set_out(Instant::now());
        true
    }

    /// The pointer is on the notch at `now`, or no longer. Returns whether it
    /// draws otherwise.
    pub fn point(&mut self, on: bool, now: Instant) -> bool {
        if self.pointed == on || self.is_open() || self.stage.receives() {
            return false;
        }
        self.pointed = on;
        let (stage, wait) = if on { (Stage::Says, RESTS) } else { (Stage::Rest, LEAVES) };
        self.turns = (stage != self.stage).then_some((now + wait, stage));
        true
    }

    /// Go back to rest at `now`, as when something else opens over it. Returns
    /// whether it was anywhere else, or about to be.
    pub fn fold(&mut self, now: Instant) -> bool {
        let rested = !self.pointed && self.turns.is_none() && self.stage == Stage::Rest;
        (self.pointed, self.turns, self.stage) = (false, None, Stage::Rest);
        self.set_out(now);
        !rested
    }

    pub(super) fn size_of(&self, stage: Stage) -> (f32, f32) {
        match (stage, &self.card) {
            (Stage::Open, Some(card)) => card.hangs(),
            (Stage::Receives { .. }, _) => Tile::hangs(),
            (Stage::Rest | Stage::Open, _) => (NOTCH_REST_WIDTH, if self.flat { FLAT_HEIGHT } else { REST_HEIGHT }),
            (Stage::Says, _) => {
                let widest = WIDEST.min(self.band.width - SCREEN_SIDES);
                (self.words.wide().min(widest).max(NARROWEST), WORDS_FOOT)
            }
        }
    }

    /// Set out for the size of its stage.
    pub(super) fn set_out(&mut self, now: Instant) {
        let (width, height) = self.size_of(self.stage);
        if (self.width.target, self.height.target) != (width, height) {
            self.from = (self.width.farthest(), self.height.farthest());
            (self.width.target, self.height.target) = (width, height);
        }
        if !self.motion.travels() {
            self.width.land();
            self.height.land();
        }
        if self.motion == MotionScale::Off {
            (self.said, self.opened, self.received) = self.shown_at_last();
        }
        if self.moves() {
            self.stepped.get_or_insert(now);
        } else {
            self.forget_hidden_card();
        }
    }

    /// How much of the words, the card and the tile shows once it is there.
    fn shown_at_last(&self) -> (f32, f32, f32) {
        let shown = |shows| if shows { 1.0 } else { 0.0 };
        (shown(self.stage == Stage::Says), shown(self.stage == Stage::Open), shown(self.stage.receives()))
    }

    fn forget_hidden_card(&mut self) {
        if !self.is_open() && self.opened == 0.0 {
            self.card = None;
        }
    }

    /// Whether a frame drawn later shows otherwise than the last.
    pub fn moves(&self) -> bool {
        self.width.moves() || self.height.moves() || (self.said, self.opened, self.received) != self.shown_at_last()
    }

    /// Move on to `now`. Returns whether anything changed.
    pub fn step(&mut self, now: Instant) -> bool {
        let turned = self.turns.take_if(|(at, _)| now >= *at);
        if let Some((_, stage)) = turned {
            self.stage = stage;
            self.set_out(now);
        }
        if !self.moves() {
            self.stepped = None;
            return turned.is_some();
        }
        let time = now.saturating_duration_since(self.stepped.replace(now).unwrap_or(now));
        self.width.step(time);
        self.height.step(time);
        let comes = if self.motion.travels() { WORDS_COME } else { WORDS_FADE };
        let shift = |over: Duration| time.as_secs_f32() / over.as_secs_f32();
        let toward = |shown: f32, last: f32| if last > 0.0 { (shown + shift(comes)).min(1.0) } else { (shown - shift(WORDS_GO)).max(0.0) };
        let (said, opened, received) = self.shown_at_last();
        (self.said, self.opened, self.received) = (toward(self.said, said), toward(self.opened, opened), toward(self.received, received));
        if !self.moves() {
            self.stepped = None;
            self.forget_hidden_card();
        }
        true
    }

    /// How long until it has to be seen to again: the next frame where none is
    /// `composed` for it, or the end of the pointer's rest. `None` at rest.
    pub fn wait(&self, now: Instant, composed: bool) -> Option<Duration> {
        let frame = (self.moves() && !composed).then_some(NEXT_FRAME);
        let turn = self.turns.map(|(at, _)| at.saturating_duration_since(now).max(Duration::from_millis(1)));
        frame.into_iter().chain(turn).min()
    }
}
