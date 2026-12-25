//! When a bar on glass takes its next step, apart from what a step does: once
//! per composed frame while something of it moves, the last step included, and
//! never at rest. A bar that draws nothing while it hides only slides, and
//! owes nothing; a dock that is away does draw, for its line, and steps as one
//! that shows. A frame is drawn only when the last one has left room to
//! the timers and the input that wait behind it, and one that failed is not
//! tried again with every composed frame but by the clock's tick.

// -- Std Imports --
use std::time::{Duration, Instant};

/// How long the beat goes on past a frame that has more to come.
const AHEAD: Duration = Duration::from_millis(100);
/// The longest a frame takes that a 60 Hz screen has time to spare after.
const LIGHT: Duration = Duration::from_millis(12);
/// How long a failed frame is left alone: short of the clock's second, whose
/// tick asks for it again.
const REST: Duration = Duration::from_millis(900);

/// Whether the `last` frame, over at an instant after so long, has left room
/// enough by `now`: a third of what a light one took, so every composed frame
/// a screen has is used, and as long as it took after a slow one.
pub(super) fn leaves_room(last: Option<(Instant, Duration)>, now: Instant) -> bool {
    last.is_none_or(|(over, took)| {
        let room = if took <= LIGHT { took / 3 } else { took };
        now.saturating_duration_since(over) >= room
    })
}

/// Whether a frame that `failed` then is left alone at `now`.
pub(super) fn is_failing(failed: Option<Instant>, now: Instant) -> bool {
    failed.is_some_and(|failed| now.saturating_duration_since(failed) < REST)
}

/// How one bar stands at an instant.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Standing {
    /// Its window has glass, and may.
    pub(super) glass: bool,
    /// It hides as a whole, or has, and draws nothing meanwhile: not a dock
    /// that is away, unless a film covers it.
    pub(super) hidden: bool,
    /// Its slide has a step to take still, if only the last.
    pub(super) slides: bool,
    /// A frame drawn now would show otherwise than the last.
    pub(super) lags: bool,
    /// Glass under it has to be composed before it draws on it.
    pub(super) waits: bool,
    /// The last frame is old enough for the next.
    pub(super) due: bool,
    /// The last frame failed only just.
    pub(super) failing: bool,
}

impl Standing {
    fn moves(&self) -> bool {
        self.glass && (self.slides || (self.draws() && (self.lags || self.waits)))
    }

    /// Whether a frame of it is worth drawing at all.
    fn draws(&self) -> bool {
        !self.hidden && !self.failing
    }
}

/// What a step of a bar's slide came to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Slid {
    Set,
    /// Its glass is lost, and it has to be drawn opaque.
    Lost,
    Failed,
}

/// The bars as their steps move them.
pub(super) trait SteppedBars {
    fn count(&self) -> usize;
    fn standing(&self, index: usize, now: Instant) -> Standing;
    /// Set the window of the bar at `index` where its slide is at `now`.
    fn slide(&mut self, index: usize, now: Instant) -> Slid;
    /// Have the bar at `index` draw with the next composed frame.
    fn owe_frame(&mut self, index: usize);
    /// Draw it now, and follow it on.
    fn draw_frame(&mut self, index: usize);
    fn beat_until(&self, end: Instant);
}

/// Have the bar at `index` step on while something of it moves.
pub(super) fn follow(bars: &impl SteppedBars, index: usize, now: Instant) {
    if bars.standing(index, now).moves() {
        bars.beat_until(now + AHEAD);
    }
}

/// The window of the bar at `index` asked to paint: one that moves is drawn
/// with a composed frame, any other now. One whose frame failed only just owes
/// it already.
pub(super) fn paint(bars: &mut impl SteppedBars, index: usize, now: Instant) {
    let standing = bars.standing(index, now);
    if standing.glass && standing.failing && !standing.hidden {
        return;
    }
    if standing.moves() && !standing.hidden {
        bars.owe_frame(index);
        follow(bars, index, now);
    } else {
        bars.draw_frame(index);
    }
}

/// The bar at `index` takes its next step, if it has one to take.
pub(super) fn step(bars: &mut impl SteppedBars, index: usize, now: Instant) {
    if !bars.standing(index, now).moves() {
        return;
    }
    let slid = bars.slide(index, now);
    let standing = bars.standing(index, now);
    match slid {
        Slid::Failed => {}
        Slid::Lost => bars.draw_frame(index),
        Slid::Set if standing.lags && standing.due && standing.draws() => bars.draw_frame(index),
        Slid::Set => follow(bars, index, now),
    }
}

/// A frame was composed: every bar that moves takes its next step.
pub(super) fn step_all(bars: &mut impl SteppedBars, now: impl Fn() -> Instant) {
    for index in 0..bars.count() {
        step(bars, index, now());
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{Slid, Standing, SteppedBars, follow, is_failing, leaves_room, paint, step_all};
    use std::cell::Cell;
    use std::time::{Duration, Instant};

    const SLIDE: Duration = Duration::from_millis(200);
    const FRAME: Duration = Duration::from_micros(16_667);

    fn ms(count: u64) -> Duration {
        Duration::from_millis(count)
    }

    /// One bar and its beat on a clock of the test's own.
    struct Stage {
        now: Instant,
        beats: Cell<Option<Instant>>,
        stepped: usize,
        hidden: bool,
        slide_from: Option<Instant>,
        /// How far along the slide the window was last set.
        set_at: f32,
        owed: bool,
        lags_until: Option<Instant>,
        lost: bool,
        framed: Option<(Instant, Duration)>,
        takes: Duration,
        frame: Duration,
        fails: bool,
        failed: Option<Instant>,
        drawn: Vec<Instant>,
    }

    impl Stage {
        fn new() -> Stage {
            Stage {
                now: Instant::now(),
                beats: Cell::new(None),
                stepped: 0,
                hidden: false,
                slide_from: None,
                set_at: 0.0,
                owed: false,
                lags_until: None,
                lost: false,
                framed: None,
                takes: ms(2),
                frame: FRAME,
                fails: false,
                failed: None,
                drawn: Vec::new(),
            }
        }

        fn slide_off(&mut self, hidden: bool) {
            (self.hidden, self.slide_from, self.set_at) = (hidden, Some(self.now), 0.0);
            follow(self, 0, self.now);
        }

        /// The composed frames of `length`, each beaten while the beat runs
        /// and once after it, as the thread does. One composed while a frame
        /// is drawn is answered when that is over.
        fn run(&mut self, length: Duration) {
            let end = self.now + length;
            let mut composed = self.now;
            while composed < end {
                composed += self.frame;
                self.now = self.now.max(composed);
                let Some(until) = self.beats.get() else {
                    continue;
                };
                if self.now >= until {
                    self.beats.set(None);
                }
                self.stepped += 1;
                let now = self.now;
                step_all(self, || now);
            }
        }
    }

    impl SteppedBars for Stage {
        fn count(&self) -> usize {
            1
        }

        fn standing(&self, _index: usize, now: Instant) -> Standing {
            Standing {
                glass: !self.lost,
                hidden: self.hidden,
                slides: self.slide_from.is_some(),
                lags: self.owed || self.lags_until.is_some_and(|until| now < until),
                waits: false,
                due: leaves_room(self.framed, now),
                failing: is_failing(self.failed, now),
            }
        }

        fn slide(&mut self, _index: usize, now: Instant) -> Slid {
            if let Some(from) = self.slide_from {
                self.set_at = (now.duration_since(from).as_secs_f32() / SLIDE.as_secs_f32()).min(1.0);
                self.slide_from = self.slide_from.filter(|_| self.set_at < 1.0);
            }
            if self.lost { Slid::Lost } else { Slid::Set }
        }

        fn owe_frame(&mut self, _index: usize) {
            self.owed = true;
        }

        /// A bar hidden as a whole draws nothing, and says nothing.
        fn draw_frame(&mut self, index: usize) {
            if !self.hidden {
                self.owed = false;
                self.drawn.push(self.now);
                self.now += self.takes;
                self.framed = Some((self.now, self.takes));
                self.failed = self.fails.then_some(self.now);
                follow(self, index, self.now);
            }
        }

        fn beat_until(&self, end: Instant) {
            self.beats.set(Some(self.beats.get().map_or(end, |until| until.max(end))));
        }
    }

    #[test]
    fn a_slide_is_set_where_it_ends_within_a_frame_of_its_end_and_the_beat_stops() {
        for hidden in [false, true] {
            let mut stage = Stage::new();
            stage.slide_off(hidden);
            stage.run(SLIDE);
            stage.run(FRAME);
            assert_eq!(stage.set_at, 1.0, "hidden {hidden}");
            stage.run(ms(200));
            let stepped = stage.stepped;
            stage.run(ms(2000));
            assert_eq!((stage.stepped, stage.beats.get()), (stepped, None), "hidden {hidden}: nothing beats at rest");
            assert!(stage.drawn.is_empty(), "a slide alone draws nothing");
        }
    }

    #[test]
    fn a_slide_held_up_past_its_end_is_still_set_there() {
        let mut stage = Stage::new();
        stage.slide_off(false);
        stage.run(ms(48));
        // Something else held the thread for longer than the beat goes on.
        stage.now += ms(500);
        stage.run(ms(32));
        assert_eq!(stage.set_at, 1.0);
    }

    #[test]
    fn a_paint_during_a_hide_neither_stalls_the_slide_nor_owes_a_frame_after() {
        let mut stage = Stage::new();
        stage.slide_off(true);
        stage.run(ms(64));
        for _ in 0..3 {
            let now = stage.now;
            paint(&mut stage, 0, now);
            stage.run(FRAME);
        }
        stage.run(ms(200));
        assert_eq!((stage.set_at, stage.owed), (1.0, false));
        stage.run(ms(200));
        let stepped = stage.stepped;
        // And once hidden: a clock's minute, and a growth that never eased out.
        stage.lags_until = Some(stage.now + ms(60_000));
        let now = stage.now;
        paint(&mut stage, 0, now);
        follow(&stage, 0, now);
        stage.run(ms(1000));
        assert_eq!((stage.stepped, stage.beats.get(), stage.owed), (stepped, None, false), "no beat while hidden");
    }

    /// A dock that is away draws where nobody sees, so it stands as one that
    /// shows does: only its slide and what is new give it a beat.
    #[test]
    fn a_dock_that_is_away_draws_what_is_new_and_rests_without_a_beat_a_slide_cut_short_included() {
        let mut stage = Stage::new();
        stage.slide_off(false);
        stage.run(ms(80));
        assert!(stage.set_at < 1.0);
        // Asked back in the middle, then sent away again.
        for _ in 0..2 {
            stage.slide_off(false);
            stage.run(ms(80));
        }
        // Its icons shrink back on the way out, and end there.
        stage.lags_until = Some(stage.now + ms(60));
        stage.run(ms(300));
        assert_eq!((stage.set_at, stage.beats.get()), (1.0, None));
        let (stepped, drawn) = (stage.stepped, stage.drawn.len());
        assert!(drawn > 0);
        let now = stage.now;
        paint(&mut stage, 0, now);
        stage.run(ms(1000));
        assert_eq!((stage.stepped, stage.drawn.len()), (stepped, drawn + 1), "one frame, and no beat for it");
    }

    #[test]
    fn a_paint_of_a_moving_bar_goes_with_the_next_frame_and_one_at_rest_goes_now() {
        let mut stage = Stage::new();
        let now = stage.now;
        paint(&mut stage, 0, now);
        assert_eq!((stage.drawn.len(), stage.beats.get()), (1, None));
        stage.slide_off(false);
        paint(&mut stage, 0, now);
        assert_eq!(stage.drawn.len(), 1, "not between two frames");
        stage.run(FRAME);
        assert_eq!((stage.drawn.len(), stage.owed), (2, false));
    }

    #[test]
    fn frames_that_take_long_leave_as_long_to_what_waits_behind_them_and_the_slide_goes_on() {
        let mut stage = Stage::new();
        stage.takes = ms(40);
        stage.lags_until = Some(stage.now + ms(400));
        stage.slide_off(false);
        stage.run(ms(400));
        assert!(stage.drawn.windows(2).all(|pair| pair[1] - pair[0] >= ms(80)), "{:?}", stage.drawn);
        assert!(stage.drawn.len() >= 4, "and it does go on: {}", stage.drawn.len());
        assert_eq!(stage.set_at, 1.0);
    }

    #[test]
    fn a_frame_that_leaves_time_over_is_followed_by_one_at_every_composed_frame_on_any_screen() {
        for rate in [60_u32, 144, 165, 240] {
            let frame = Duration::from_secs(1) / rate;
            for share in [10, 40, 70] {
                let mut stage = Stage::new();
                (stage.frame, stage.takes) = (frame, frame * share / 100);
                stage.lags_until = Some(stage.now + ms(900));
                follow(&stage, 0, stage.now);
                stage.run(ms(500));
                let (drawn, composed) = (stage.drawn.len(), stage.stepped);
                assert_eq!(drawn, composed, "{rate} Hz, frames of {share} % of its own");
                assert!(drawn >= rate as usize / 2, "{rate} Hz: {drawn}");
            }
            // Longer than the screen has: what waits gets its turn between any
            // two of them.
            let mut stage = Stage::new();
            (stage.frame, stage.takes) = (frame, frame * 3 / 2);
            stage.lags_until = Some(stage.now + ms(900));
            follow(&stage, 0, stage.now);
            stage.run(ms(500));
            let least = stage.takes + stage.takes / 3;
            assert!(stage.drawn.windows(2).all(|pair| pair[1] - pair[0] >= least), "{rate} Hz");
            assert!(stage.drawn.len() >= 10, "{rate} Hz");
        }
    }

    #[test]
    fn a_bar_whose_frames_fail_is_tried_with_the_clock_s_tick_and_not_with_every_composed_frame() {
        let mut stage = Stage::new();
        stage.fails = true;
        stage.lags_until = Some(stage.now + ms(60_000));
        stage.slide_off(false);
        for _ in 0..5 {
            stage.run(ms(1000));
            // The tick asks for the frame still owed, and so does a hover.
            for _ in 0..2 {
                let now = stage.now;
                paint(&mut stage, 0, now);
            }
        }
        stage.run(FRAME);
        assert_eq!(stage.set_at, 1.0, "its slide goes on");
        assert_eq!(stage.drawn.len(), 6, "the first, and one a second");
        stage.fails = false;
        let now = stage.now + ms(1000);
        stage.now = now;
        paint(&mut stage, 0, now);
        stage.run(ms(200));
        assert!(stage.drawn.len() > 12, "and each frame again once one succeeds");
    }

    #[test]
    fn a_bar_whose_glass_goes_mid_step_is_drawn_and_asks_for_no_more() {
        let mut stage = Stage::new();
        stage.slide_off(false);
        stage.run(ms(32));
        // Lost inside the step itself: it stood when the step began.
        struct Losing(Stage);
        impl SteppedBars for Losing {
            fn count(&self) -> usize {
                1
            }
            fn standing(&self, index: usize, now: Instant) -> Standing {
                self.0.standing(index, now)
            }
            fn slide(&mut self, index: usize, now: Instant) -> Slid {
                self.0.lost = true;
                self.0.slide(index, now)
            }
            fn owe_frame(&mut self, index: usize) {
                self.0.owe_frame(index);
            }
            fn draw_frame(&mut self, index: usize) {
                self.0.draw_frame(index);
            }
            fn beat_until(&self, end: Instant) {
                self.0.beat_until(end);
            }
        }
        stage.beats.set(None);
        let mut losing = Losing(stage);
        let now = losing.0.now;
        step_all(&mut losing, || now);
        assert_eq!((losing.0.drawn.len(), losing.0.beats.get()), (1, None));
    }
}
