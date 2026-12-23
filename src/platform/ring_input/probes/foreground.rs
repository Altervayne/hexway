//! Probe a: whether an app picked by a release the hooks heard comes to the
//! front, and which remedy it takes when it does not. Every try uses a fresh
//! ring process with another app in front, brought there by a click. First
//! the ring process switches with no input at all: Windows must refuse that,
//! or a success after a release would prove nothing. The side button is
//! expected to need no remedy: the hook claims the front as it hands the
//! release over.

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::actor::{Actor, PATIENCE};
use super::hands::{self, ALT, BACK, CONTROL, F9, THREE};
use super::stage::Stage;
use super::{Report, pause, show_what_happened};

const ROUNDS: usize = 3;
const REMEDIES: [&str; 3] = ["none", "blank", "chord"];
/// How long a granted switch may take to show.
const SWITCH: Duration = Duration::from_secs(3);

#[derive(Clone, Copy, PartialEq)]
enum Gesture {
    /// No input: the switch Windows must refuse.
    Nothing,
    KeyRelease,
    /// The same, from a person or the machine's own keyboard.
    OutsideKeyRelease,
    SideButton,
    /// The same with the pointer on the move, before and after the release.
    MovingSideButton,
    Number,
    Click,
}

impl Gesture {
    fn name(self) -> &'static str {
        match self {
            Gesture::Nothing => "no input",
            Gesture::KeyRelease => "a held shortcut's release",
            Gesture::OutsideKeyRelease => "a held shortcut's release, from outside",
            Gesture::SideButton => "the side button's release",
            Gesture::MovingSideButton => "the side button's release as the pointer moves",
            Gesture::Number => "a number key the hook took",
            Gesture::Click => "a click on the ring",
        }
    }

    fn pick(self) -> &'static str {
        match self {
            Gesture::Nothing => "go",
            Gesture::KeyRelease | Gesture::OutsideKeyRelease => "released",
            Gesture::SideButton | Gesture::MovingSideButton => "up",
            Gesture::Number => "number",
            Gesture::Click => "click",
        }
    }

    fn play(self, ring: &Actor) {
        let shortcut = [CONTROL, ALT, F9];
        match self {
            Gesture::Nothing => ring.go(),
            Gesture::KeyRelease => {
                hands::press(&shortcut);
                let _ = ring.wait_for("opened", PATIENCE);
                pause(600);
                // The modifiers come up after the pick ran, as fingers do.
                hands::release(&[F9]);
                pause(150);
                hands::release(&[CONTROL, ALT]);
            }
            Gesture::OutsideKeyRelease => println!("  WAITING: hold Ctrl+Alt+F9 for half a second"),
            Gesture::SideButton => {
                hands::side_button(BACK, true);
                pause(600);
                hands::side_button(BACK, false);
            }
            Gesture::MovingSideButton => {
                hands::side_button(BACK, true);
                move_for(300);
                hands::side_button(BACK, false);
                move_for(400);
            }
            Gesture::Number => {
                hands::hold(&shortcut, 60);
                // The release it says proves the hook is in.
                let _ = ring.wait_for("heard released", PATIENCE);
                pause(1_000);
                hands::hold(&[THREE], 60);
            }
            Gesture::Click => {
                hands::hold(&shortcut, 60);
                let _ = ring.wait_for("opened", PATIENCE);
                pause(800);
                hands::click();
            }
        }
    }
}

/// Move the pointer to and fro, a thousand times a second.
fn move_for(milliseconds: u64) {
    let started = Instant::now();
    for step in 0..milliseconds {
        while started.elapsed() < Duration::from_millis(step) {
            std::hint::spin_loop();
        }
        hands::nudge(if step % 2 == 0 { 1 } else { -1 });
    }
}

/// The two apps and the count of rings started. The stage goes last: the
/// actors end by a word in its folder.
struct Scene {
    front: Actor,
    target: Actor,
    rings: usize,
    stage: Stage,
}

impl Scene {
    /// Play `gesture` once. Returns whether the target came to the front, or
    /// `None`, with what happened shown, when the ring never got as far as
    /// asking.
    fn play(&mut self, gesture: Gesture, remedy: &str) -> Option<bool> {
        self.rings += 1;
        let target = self.target.window.to_string();
        let button = if matches!(gesture, Gesture::SideButton | Gesture::MovingSideButton) { "back" } else { "" };
        let settings =
            [("RING_PICK", gesture.pick()), ("RING_REMEDY", remedy), ("RING_TARGET", &target), ("RING_BUTTON", button)];
        let ring = self.stage.cast(&format!("ring{}", self.rings), "ring", &settings);
        hands::click_into(self.front.window);
        gesture.play(&ring);
        let patience = if gesture == Gesture::OutsideKeyRelease { 120_000 } else { PATIENCE };
        if ring.wait_for("asked", patience).is_none() {
            show_what_happened(&[&self.front, &ring]);
            return None;
        }
        let asked = Instant::now();
        while hands::in_front() != self.target.window && asked.elapsed() < SWITCH {
            pause(20);
        }
        Some(hands::in_front() == self.target.window)
    }

    /// Play every round. Returns how many brought the target to the front,
    /// or `None` when one never asked.
    fn rounds(&mut self, gesture: Gesture, remedy: &str) -> Option<usize> {
        let mut came = 0;
        for _ in 0..ROUNDS {
            match self.play(gesture, remedy) {
                Some(front) => came += usize::from(front),
                None => {
                    println!("  {}, remedy {remedy}: the ring never asked", gesture.name());
                    return None;
                }
            }
        }
        println!("  {}, remedy {remedy}: {came} of {ROUNDS} came to the front", gesture.name());
        Some(came)
    }
}

pub(super) fn run(outside: bool) {
    let stage = Stage::new();
    let front = stage.cast("front", "app", &[("HEXWAY_RING_PLACE", "left")]);
    let target = stage.cast("target", "app", &[("HEXWAY_RING_PLACE", "right")]);
    let mut scene = Scene { front, target, rings: 0, stage };
    let mut report = Report::new("a");
    let refused = scene.rounds(Gesture::Nothing, "none") == Some(0);
    let what = "Windows refuses a switch nothing granted, so the rest means something";
    report.check(refused, what, &[&scene.front, &scene.target]);
    let gestures = if outside {
        vec![Gesture::OutsideKeyRelease]
    } else {
        vec![Gesture::KeyRelease, Gesture::SideButton, Gesture::MovingSideButton, Gesture::Number, Gesture::Click]
    };
    let mut found = Vec::new();
    for gesture in gestures {
        let remedy = REMEDIES.into_iter().find(|remedy| scene.rounds(gesture, remedy) == Some(ROUNDS));
        let what = format!("{} brings the app forward", gesture.name());
        report.check(remedy.is_some(), what, &[&scene.front, &scene.target]);
        found.push(format!("{} needs {}", gesture.name(), remedy.unwrap_or("unknown")));
    }
    let found = found.join("; ");
    println!("  FOUND: {found}");
    report.finish(&found);
}
