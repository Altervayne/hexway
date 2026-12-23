//! Probe b: the ring over a window run as administrator. The probe and the
//! app run with those rights, the ring without. The hooks are expected to hear
//! nothing there; what must work is the hotkey, and the mouse on the ring.

// -- Crate Imports --
use super::actor::PATIENCE;
use super::hands::{self, ALT, BACK, CONTROL, F9, LETTER, THREE};
use super::stage::Stage;
use super::{Report, pause};
use crate::platform::runs_elevated;

pub(super) fn run() {
    assert!(runs_elevated(), "probe b needs this program run as administrator");
    let stage = Stage::new();
    let front = stage.cast("front", "app", &[("HEXWAY_RING_PLACE", "left")]);
    let target = stage.cast("target", "app", &[("HEXWAY_RING_PLACE", "right")]);
    let bits = target.window.to_string();
    let settings = [
        ("RING_PICK", "click"),
        ("RING_REMEDY", "none"),
        ("RING_TARGET", &*bits),
        ("RING_BUTTON", "back"),
        ("RING_MOVES", "1"),
    ];
    let ring = stage.cast_limited("ring", "ring", &settings);
    let seen = [&front, &ring];
    let settle = || {
        for actor in seen {
            actor.settle();
        }
    };
    let mut report = Report::new("b");
    report.check(ring.count("elevated false") == 1, "the ring runs without administrator rights", &seen);
    hands::click_into(front.window);

    // The side button first: a ring it opened would take the hotkey's place.
    hands::side_button(BACK, true);
    pause(100);
    hands::side_button(BACK, false);
    settle();
    let taken = ring.count("heard button down") > 0;
    println!("  the side button reached {}", if taken { "the ring" } else { "the app" });
    let whole = (front.count("sidedown 1"), front.count("sideup 1"));
    report.check(whole == if taken { (0, 0) } else { (1, 1) }, "the side button went whole to one of them", &seen);
    if taken {
        hands::hold(&[LETTER], 40);
        settle();
    }

    let opened = ring.count("opened");
    hands::press(&[CONTROL, ALT, F9]);
    let _ = ring.wait_for_more("opened", opened, PATIENCE);
    pause(700);
    let early = ring.count("heard released");
    hands::release(&[CONTROL, ALT, F9]);
    pause(700);
    settle();
    let hotkey = ring.wait_for("hotkey", PATIENCE);
    let hotkey = hotkey.as_deref().unwrap_or("nothing");
    println!("  while the shortcut was held: {hotkey}");
    println!("  its release was said {early} times too early and {} times in all", ring.count("heard released"));
    report.check(ring.count("opened") > opened, "the hotkey opens the ring", &seen);

    let before = front.count("keydown 51");
    hands::hold(&[THREE], 60);
    settle();
    println!(
        "  a number key: the ring heard {}, the app got {}",
        ring.count("heard Digit(3)"),
        front.count("keydown 51") - before
    );

    // Each place once: showing the ring says a move of its own.
    for dx in [20, 20, -40] {
        hands::nudge(dx);
        pause(50);
    }
    settle();
    let mut places: Vec<_> = ring.lines().into_iter().filter(|line| line.starts_with("moved to")).collect();
    places.sort();
    places.dedup();
    report.check(places.len() >= 3, format!("the ring follows the pointer: {places:?}"), &seen);

    hands::click();
    report.check(ring.wait_for("clicked", PATIENCE).is_some(), "a click reaches the ring", &seen);
    report.check(ring.wait_for("asked", PATIENCE).is_some(), "the click picks", &seen);
    pause(1_000);
    let came = hands::in_front() == target.window;
    report.check(came, "the app picked by the click comes to the front", &[&front, &target, &ring]);
    report.finish("the ring opens over an administrator's window, follows the mouse and is picked by a click");
}
