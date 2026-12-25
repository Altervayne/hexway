//! How a hidden dock's line moves, pure over the clock: it grows for as long as
//! the pointer rests under it, falls back when the pointer goes, and fades as
//! the dock slides in; as the dock slides out it shrinks from the dock's length
//! to its own. A new call hops twice. Under reduced motion the line keeps its
//! length and only its strength follows; with motion off every state is drawn
//! once, at its end.

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Crate Imports --
use crate::render::MotionScale;

/// How long the dock slides, in and out.
pub(super) const SLIDE: Duration = Duration::from_millis(150);
/// How long the line takes to fall back once the pointer stops resting.
const BACK: Duration = Duration::from_millis(120);
/// A hop, and how many a new call makes.
const HOP: Duration = Duration::from_millis(380);
const HOPS: u32 = 2;
/// How strong the line is under reduced motion while nobody asks for the dock.
const QUIET: f32 = 0.7;

/// What is drawn at a moment.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct LineLook {
    /// From the line's own length, 0, to the dock's, 1.
    pub(super) grown: f32,
    pub(super) opacity: f32,
    pub(super) call_opacity: f32,
    /// How high a call hops, 0 to 1.
    pub(super) hop: f32,
}

/// Where the line's motions began.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct LineMotion {
    /// The pointer's rest: since when, and how long it lasts.
    rest: Option<(Instant, Duration)>,
    /// The fall back: since when, and from how grown.
    back: Option<(Instant, f32)>,
    slid: Option<Instant>,
    hopped: Option<Instant>,
}

fn share(since: Instant, now: Instant, whole: Duration) -> f32 {
    if whole.is_zero() {
        return 1.0;
    }
    (now.saturating_duration_since(since).as_secs_f32() / whole.as_secs_f32()).min(1.0)
}

impl LineMotion {
    /// The pointer began a rest that lasts `whole`.
    pub(super) fn rests(&mut self, now: Instant, whole: Duration) {
        self.rest = Some((now, whole));
        self.back = None;
    }

    /// The pointer stopped resting.
    pub(super) fn lets_go(&mut self, now: Instant) {
        if self.rest.is_some() {
            let grown = self.grown(now);
            self.rest = None;
            self.back = (grown > 0.0).then_some((now, grown));
        }
    }

    /// The dock slides in or out from `now`.
    pub(super) fn slides(&mut self, now: Instant) {
        self.slid = Some(now);
        self.lets_go(now);
    }

    /// An app newly calls.
    pub(super) fn calls(&mut self, now: Instant) {
        self.hopped = Some(now);
    }

    /// How far the pointer's rest has the line grown.
    fn grown(&self, now: Instant) -> f32 {
        match (self.rest, self.back) {
            (Some((since, whole)), _) => share(since, now, whole),
            (None, Some((since, from))) => from * (1.0 - share(since, now, BACK)),
            (None, None) => 0.0,
        }
    }

    /// How far the dock is away, 0 to 1, `out` being where it is or goes.
    fn away(&self, now: Instant, out: bool, motion: MotionScale) -> f32 {
        let slid = self.slid.filter(|_| motion != MotionScale::Off).map_or(1.0, |since| share(since, now, SLIDE));
        if out { 1.0 - slid } else { slid }
    }

    /// The line at `now`, the dock being `out` or on its way there.
    pub(super) fn at(&self, now: Instant, out: bool, motion: MotionScale) -> LineLook {
        let away = self.away(now, out, motion);
        let hop = self.hopped.filter(|_| motion.travels()).map_or(0.0, |since| hop_at(now.saturating_duration_since(since)));
        if motion.travels() {
            return LineLook { grown: self.grown(now).max(1.0 - away), opacity: away, call_opacity: away, hop };
        }
        let asked = if motion == MotionScale::Off { f32::from(u8::from(self.rest.is_some())) } else { self.grown(now) };
        LineLook { grown: 0.0, opacity: away * (QUIET + (1.0 - QUIET) * asked), call_opacity: away, hop }
    }

    /// Whether another frame would differ.
    pub(super) fn moves(&self, now: Instant, motion: MotionScale) -> bool {
        if motion == MotionScale::Off {
            return false;
        }
        let runs = |since: Option<Instant>, whole: Duration| since.is_some_and(|since| now.saturating_duration_since(since) < whole);
        self.rest.is_some_and(|(since, whole)| runs(Some(since), whole))
            || runs(self.back.map(|(since, _)| since), BACK)
            || runs(self.slid, SLIDE)
            || (motion.travels() && runs(self.hopped, HOP * HOPS))
    }
}

/// How high a call is `since` it began, the second hop lower than the first.
fn hop_at(since: Duration) -> f32 {
    let turns = since.as_secs_f32() / HOP.as_secs_f32();
    if turns >= HOPS as f32 {
        return 0.0;
    }
    (turns * std::f32::consts::PI).sin().abs() * (1.0 - turns.floor() / (HOPS + 1) as f32)
}
