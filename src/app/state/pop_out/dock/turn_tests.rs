//! The form of a dock that spreads, run as the app runs it: windows moved by
//! hand and by themselves, snapped and maximized, on a clock of the tests' own,
//! with every motion, and the choice of way changed at any moment.

// -- Std Imports --
use std::collections::BTreeMap;
use std::time::Instant;

// -- Crate Imports --
use super::covers::{Counted, Stillness, Verdict, in_hand};
use super::tests::{after, rect};
use super::turn::{Ground, Turn, Turning, any_stands, stands};
use crate::platform::ScreenRectangle;
use crate::render::MotionScale;
use crate::ui::Bar;

/// The second of two screens, a top bar of 32 and a strip of 71 on it.
const GROUND: Ground = Ground {
    screen: ScreenRectangle { left: 1920, top: 0, right: 3840, bottom: 1080 },
    left: 1920,
    top: 32,
    right: 3840,
    foot: 1009,
    near: 8,
};

#[test]
fn a_maximized_window_a_half_a_bottom_quarter_and_one_from_top_to_strip_stand_on_it() {
    for (name, frame, maximized) in [
        ("maximized", rect(1912, 24, 3848, 1017), true),
        ("maximized over the strip itself", rect(1920, 0, 3840, 1080), true),
        ("left", rect(1920, 32, 2880, 1009), false),
        ("right", rect(2880, 32, 3840, 1009), false),
        ("bottom left", rect(1920, 520, 2880, 1009), false),
        ("bottom right", rect(2880, 520, 3840, 1009), false),
        ("two thirds", rect(1920, 32, 3200, 1009), false),
        ("the middle one of three", rect(2560, 32, 3200, 1009), false),
        ("stretched to full height where it stands", rect(2300, 32, 2900, 1009), false),
        ("the middle one, 8 off both ends", rect(2560, 40, 3200, 1001), false),
        ("a half kept to its lines of text", rect(1920, 32, 2875, 1003), false),
        ("a half too wide for its place", rect(2700, 32, 3900, 1009), false),
    ] {
        assert!(stands(frame, maximized, GROUND), "{name}");
    }
}

#[test]
fn a_plain_window_a_top_quarter_a_film_and_another_screen_s_windows_do_not() {
    for (name, frame, maximized) in [
        ("over the dock's place", rect(2300, 300, 3300, 1050), false),
        ("ending on the strip by chance", rect(2300, 300, 3300, 1009), false),
        ("the middle one, 9 off the top", rect(2560, 41, 3200, 1009), false),
        ("the middle one, 9 short of the strip", rect(2560, 32, 3200, 1000), false),
        ("from the top past the strip", rect(2300, 32, 3300, 1050), false),
        ("in the corner, past the strip", rect(1920, 500, 2700, 1060), false),
        ("along the side, short of the strip", rect(1920, 100, 2700, 980), false),
        ("top left", rect(1920, 32, 2880, 520), false),
        ("the whole screen", rect(1920, 0, 3840, 1080), false),
        ("the half beside it on the first screen", rect(960, 32, 1920, 1009), false),
        ("the middle one on the first screen", rect(640, 32, 1280, 1009), false),
        ("maximized on the first screen", rect(-8, -8, 1928, 1040), true),
    ] {
        assert!(!stands(frame, maximized, GROUND), "{name}");
    }
}

const MIDDLE: ScreenRectangle = ScreenRectangle { left: 2560, top: 32, right: 3200, bottom: 1009 };
const LEFT: ScreenRectangle = ScreenRectangle { left: 1920, top: 32, right: 2880, bottom: 1009 };
const LOOSE: ScreenRectangle = ScreenRectangle { left: 2300, top: 200, right: 3000, bottom: 700 };

/// One dock and the windows of its screen, its timers run by hand.
struct Desk {
    start: Instant,
    windows: BTreeMap<isize, (ScreenRectangle, bool)>,
    stillness: Stillness,
    counted: Counted,
    dragged: Vec<(isize, Instant)>,
    /// When the wait for still windows, and the middle of a fade, are due.
    still_at: Option<u64>,
    turn_at: Option<u64>,
    bar: Bar,
    turning: Turning,
    motion: MotionScale,
    shown: bool,
    visible: bool,
    turns: Vec<Turn>,
}

impl Desk {
    fn new(motion: MotionScale) -> Desk {
        Desk {
            start: Instant::now(),
            windows: BTreeMap::from([(1, (LOOSE, false))]),
            stillness: Stillness::default(),
            counted: Counted::default(),
            dragged: Vec::new(),
            still_at: None,
            turn_at: None,
            bar: Bar::dock_for_test(5, 1366.0),
            turning: Turning::default(),
            motion,
            shown: true,
            visible: true,
            turns: Vec::new(),
        }
    }

    fn by_hand(&self, now: u64) -> bool {
        in_hand(&self.dragged, after(self.start, now), false, || true)
    }

    /// `window` came to `frame`, by hand while it is dragged.
    fn placed(&mut self, now: u64, window: isize, frame: ScreenRectangle, maximized: bool) {
        self.windows.insert(window, (frame, maximized));
        let verdict = self.stillness.moved(after(self.start, now), self.by_hand(now), &[(window, maximized)]);
        self.follow(now, verdict);
    }

    fn follow(&mut self, now: u64, verdict: Verdict) {
        self.still_at = verdict.wait.map(|wait| now + wait.as_millis() as u64).or(self.still_at);
        if verdict.weigh {
            self.weigh(now);
        }
    }

    fn weigh(&mut self, now: u64) {
        if self.by_hand(now) {
            return;
        }
        let listed: Vec<isize> = self.windows.keys().copied().collect();
        self.counted.read(listed, &self.stillness, |window| self.windows.get(&window).map(|(frame, _)| *frame));
        let wide = any_stands(self.counted.standing(), |window| self.windows[&window].1, GROUND);
        let turn = self.turning.weighed(self.bar.is_spread(), wide, self.shown, self.motion);
        self.take(now, turn);
    }

    fn take(&mut self, now: u64, turn: Turn) {
        if turn != Turn::Stay {
            self.turns.push(turn);
        }
        match turn {
            Turn::Stay => {}
            Turn::FadeOut => (self.visible, self.turn_at) = (false, Some(now + 100)),
            Turn::ComeBack => (self.visible, self.turn_at) = (true, None),
            Turn::Take { wide, travels } => assert!(self.bar.set_spread(wide, travels), "never asked for the form it has"),
        }
    }

    /// Run what is due up to `now`.
    fn run(&mut self, now: u64) {
        if let Some(due) = self.still_at.filter(|due| *due <= now) {
            self.still_at = None;
            let verdict = self.stillness.due(after(self.start, due), self.by_hand(due));
            self.follow(due, verdict);
        }
        if self.turn_at.is_some_and(|due| due <= now) {
            self.turn_at = None;
            let wide = self.turning.gone().expect("a fade under way");
            assert!(!self.visible && self.bar.set_spread(wide, false));
            self.visible = true;
        }
    }

    /// Another way is chosen; `hides` as for `Turning::ended`.
    fn choose_another(&mut self, now: u64, hides: Option<bool>) {
        if hides == Some(false) {
            self.visible = false;
        }
        let turn = self.turning.ended(hides);
        self.turn_at = None;
        self.take(now, turn);
        self.bar.set_spread(false, false);
    }
}

const MOVES: Turn = Turn::Take { wide: true, travels: true };
const BACK: Turn = Turn::Take { wide: false, travels: true };

#[test]
fn a_drag_over_every_place_changes_nothing_and_the_drop_decides_once() {
    let mut desk = Desk::new(MotionScale::Full);
    desk.dragged = vec![(1, desk.start)];
    for (step, frame) in [LEFT, MIDDLE, LOOSE, MIDDLE].into_iter().cycle().take(200).enumerate() {
        let now = step as u64 * 16;
        desk.placed(now, 1, frame, false);
        desk.weigh(now);
        desk.run(now);
    }
    assert!(desk.turns.is_empty() && desk.still_at.is_none(), "{:?}", desk.turns);
    desk.dragged.clear();
    desk.weigh(3200);
    desk.weigh(3210);
    assert_eq!(desk.turns, [MOVES], "dropped as the middle one of three");
    desk.dragged = vec![(1, after(desk.start, 4000))];
    desk.placed(4010, 1, LOOSE, false);
    desk.weigh(4010);
    assert_eq!(desk.turns, [MOVES], "it stays spread while the window is taken off it");
    desk.dragged.clear();
    desk.weigh(4500);
    assert_eq!(desk.turns, [MOVES, BACK]);
}

#[test]
fn a_window_moved_by_itself_counts_after_150_ms_still_and_a_maximized_one_at_once() {
    let mut desk = Desk::new(MotionScale::Full);
    for now in (0..=300).step_by(10) {
        desk.placed(now, 1, LEFT, false);
        desk.run(now);
    }
    assert!(desk.turns.is_empty(), "it still moves");
    desk.run(449);
    assert!(desk.turns.is_empty(), "149 ms after its last move");
    // The wait under way may end first, and ask for what is left of this one.
    desk.run(450);
    desk.run(450);
    assert_eq!(desk.turns, [MOVES]);
    desk.placed(1000, 2, GROUND.screen, true);
    desk.placed(1010, 1, LOOSE, false);
    desk.run(1200);
    assert_eq!(desk.turns, [MOVES], "the maximized one still stands on it");
    desk.windows.remove(&2);
    desk.weigh(1300);
    assert_eq!(desk.turns, [MOVES, BACK], "the last one left");
    desk.placed(1400, 1, GROUND.screen, true);
    assert_eq!(desk.turns, [MOVES, BACK, MOVES], "maximized: no wait");
}

#[test]
fn with_fades_alone_it_takes_its_form_out_of_sight_and_with_none_at_once() {
    let mut desk = Desk::new(MotionScale::Reduced);
    desk.placed(0, 1, GROUND.screen, true);
    assert!(!desk.visible && !desk.bar.is_spread());
    desk.weigh(50);
    assert_eq!(desk.turns, [Turn::FadeOut], "one fade, however often it is weighed");
    desk.run(100);
    assert!(desk.visible && desk.bar.is_spread());
    desk.placed(200, 1, LOOSE, true);
    desk.windows.insert(1, (LOOSE, false));
    desk.weigh(200);
    assert!(!desk.visible && desk.bar.is_spread());
    desk.placed(250, 1, GROUND.screen, true);
    assert!(desk.visible && desk.bar.is_spread() && desk.turn_at.is_none(), "asked back half way: it never changed");
    assert_eq!(desk.turns, [Turn::FadeOut, Turn::FadeOut, Turn::ComeBack]);

    for (motion, shown) in [(MotionScale::Off, true), (MotionScale::Off, false), (MotionScale::Reduced, false), (MotionScale::Full, false)] {
        let mut desk = Desk::new(motion);
        desk.shown = shown;
        desk.placed(0, 1, GROUND.screen, true);
        assert_eq!(desk.turns, [Turn::Take { wide: true, travels: false }], "{motion:?} {shown}");
    }
}

#[test]
fn another_way_chosen_at_any_moment_leaves_a_floating_dock_in_sight() {
    // Stays; hiding, and out over a free place; hiding, and away.
    for (hides, seen) in [(None, true), (Some(true), true), (Some(false), false)] {
        for motion in [MotionScale::Full, MotionScale::Reduced, MotionScale::Off] {
            for (chosen_at, name) in [(50, "fading out"), (100, "just changed"), (900, "at rest")] {
                let mut desk = Desk::new(motion);
                desk.placed(0, 1, GROUND.screen, true);
                desk.run(chosen_at);
                desk.choose_another(chosen_at, hides);
                desk.run(5000);
                assert!(!desk.bar.is_spread() && desk.turning == Turning::default(), "{hides:?} {motion:?} {name}");
                assert_eq!(desk.visible, seen, "{hides:?} {motion:?} {name}");
            }
        }
    }
}
