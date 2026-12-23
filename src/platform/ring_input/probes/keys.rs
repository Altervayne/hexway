//! Probe c: the shortcut's release is said once, whenever it comes, and the
//! app in front gets no part of a key the ring took and all of any other, even
//! while Hexway stalls. Probe d: the Windows key's hook and the ring's agree.
//! Neither counts anything before the windows have handled all that was sent.

// -- Crate Imports --
use super::actor::{Actor, PATIENCE};
use super::hands::{self, ALT, CONTROL, ENTER, F9, LETTER, THREE, WINDOWS};
use super::stage::Stage;
use super::{Report, pause};

const SHORTCUT: [u16; 3] = [CONTROL, ALT, F9];

/// How many presses and releases of `key` reached `app`.
fn reached(app: &Actor, key: u16) -> (usize, usize) {
    (app.count(&format!("keydown {key}")), app.count(&format!("keyup {key}")))
}

/// Open the ring by its shortcut and wait until its hook is in, which the
/// release it says proves.
fn open_ring(ring: &Actor) {
    let (opened, said) = (ring.count("opened"), ring.count("heard released"));
    hands::hold(&SHORTCUT, 60);
    let _ = ring.wait_for_more("opened", opened, PATIENCE);
    let _ = ring.wait_for_more("heard released", said, PATIENCE);
    ring.settle();
}

pub(super) fn run_releases() {
    let stage = Stage::new();
    let app = stage.cast("app", "app", &[]);
    let mut report = Report::new("c");

    let late = stage.cast("late", "ring", &[("RING_LATE", "300")]);
    hands::click_into(app.window);
    let whole = rounds(&late, 10, |_| 50) == 10;
    report.check(whole, "a key up before the hook is in is said as released, 10 of 10", &[&late, &app]);
    drop(late);

    let ring = stage.cast("ring", "ring", &[]);
    hands::click_into(app.window);
    let whole = rounds(&ring, 40, |round| round) == 40;
    report.check(whole, "a release racing the hook is said once, 40 of 40", &[&ring, &app]);
    let (opened, before) = (ring.count("opened"), ring.count("heard released"));
    hands::press(&SHORTCUT);
    let _ = ring.wait_for_more("opened", opened, PATIENCE);
    pause(1_000);
    let early = ring.count("heard released") - before;
    hands::release(&SHORTCUT);
    let _ = ring.wait_for_more("heard released", before, PATIENCE);
    ring.settle();
    report.check(early == 0, "a held shortcut is not said as released", &[&ring, &app]);
    report.check(ring.count("heard released") == before + 1, "and is said once when it is", &[&ring, &app]);
    drop(ring);

    let ring = stage.cast("closing", "ring", &[("RING_ENTER_CLOSES", "1")]);
    hands::click_into(app.window);
    open_ring(&ring);
    // Enter closes the ring at its first press and stays down.
    hands::press(&[ENTER]);
    let _ = ring.wait_for("closed", PATIENCE);
    for _ in 0..10 {
        hands::press(&[ENTER]);
        pause(60);
    }
    hands::release(&[ENTER]);
    ring.settle();
    app.settle();
    let seen = [&app, &ring];
    report.check(ring.count("heard Enter") == 1 && ring.count("closed") == 1, "Enter is heard once and closes", &seen);
    report.check(reached(&app, ENTER) == (0, 0), "a key held as the ring closes never reaches the app", &seen);
    report.check_front(&app, "after the ring closed", &seen);
    hands::hold(&[ENTER], 60);
    app.settle();
    report.check(reached(&app, ENTER) == (1, 1), "the next one does, whole", &seen);
    open_ring(&ring);
    report.check_front(&app, "under the open ring", &seen);
    hands::hold(&[LETTER], 60);
    let _ = ring.wait_for_more("closed", 1, PATIENCE);
    ring.settle();
    app.settle();
    report.check(reached(&app, LETTER) == (1, 1), "a letter under an open ring reaches the app whole", &seen);
    report.check(ring.count("heard another key") == 1 && ring.count("closed") == 2, "and closes the ring", &seen);
    drop(ring);

    let ring = stage.cast("stalled", "ring", &[("RING_GO", "stall")]);
    hands::click_into(app.window);
    open_ring(&ring);
    let before = reached(&app, ENTER).0;
    ring.go();
    report.check(ring.wait_for("stalls", PATIENCE).is_some(), "the ring's process stalls", &[&app, &ring]);
    hands::hold(&[ENTER], 60);
    pause(1_300);
    let taken = reached(&app, ENTER).0 - before;
    hands::hold(&[ENTER], 60);
    app.settle();
    // Read first: showing what happened outlasts the stall.
    let (now, back) = (reached(&app, ENTER), ring.count("back"));
    report.check(taken == 0, "Enter is still the ring's as a stall begins", &[&app, &ring]);
    let whole = now == (before + 1, before + 1);
    report.check(whole, "a second later Enter is the app's again, whole", &[&app, &ring]);
    report.check(back == 0, "all of it before the stall ended", &[&app, &ring]);
    report.finish("every release is said once, and every key goes whole to the ring or to the app");
}

/// Open and close a ring `count` times, holding the shortcut as `hold` says.
/// Returns how many times it was said as released exactly once.
fn rounds(ring: &Actor, count: u64, hold: impl Fn(u64) -> u64) -> usize {
    let mut whole = 0;
    for round in 0..count {
        let (said, opened, closed) = (ring.count("heard released"), ring.count("opened"), ring.count("closed"));
        hands::hold(&SHORTCUT, hold(round));
        let _ = ring.wait_for_more("opened", opened, PATIENCE);
        let _ = ring.wait_for_more("heard released", said, PATIENCE);
        ring.settle();
        whole += usize::from(ring.count("heard released") == said + 1);
        hands::hold(&SHORTCUT, 30);
        let _ = ring.wait_for_more("closed", closed, PATIENCE);
    }
    whole
}

/// What the Windows key's hook took, as `ring` heard it.
fn chords(ring: &Actor) -> Vec<String> {
    ring.lines().into_iter().filter(|line| line.starts_with("winkey")).collect()
}

fn win_and_three(ring: &Actor) {
    hands::press(&[WINDOWS]);
    pause(150);
    hands::hold(&[THREE], 60);
    hands::release(&[WINDOWS]);
    pause(300);
    ring.settle();
}

pub(super) fn run_with_windows_key() {
    let stage = Stage::new();
    let app = stage.cast("app", "app", &[]);
    let mut report = Report::new("d");
    let ring = stage.cast("ring", "ring", &[("RING_WIN", "hook")]);
    let seen = [&app, &ring];
    hands::click_into(app.window);
    // With no ring first: the Windows key's hook works at all here.
    win_and_three(&ring);
    report.check(chords(&ring).len() == 1, format!("with no ring, Win+3 is the bar's: {:?}", chords(&ring)), &seen);
    report.check_front(&app, "before the ring opens", &seen);
    open_ring(&ring);
    win_and_three(&ring);
    report.check(ring.count("closed") == 1, "the Windows key closes an open ring", &seen);
    report.check(ring.count("heard Digit(3)") == 0, "the number after it is not the ring's", &seen);
    let heard = chords(&ring);
    let numbers = heard.iter().filter(|line| line.starts_with("winkey Number(3")).count();
    let both = heard.len() == 2 && numbers == 2;
    report.check(both, format!("Win+3 over an open ring is the bar's too: {heard:?}"), &seen);
    report.check(ring.broke().is_none(), format!("the ring's process kept running: {:?}", ring.broke()), &seen);
    drop(ring);

    let ring = stage.cast("chord", "ring", &[("RING_WIN", "shortcut")]);
    let seen = [&app, &ring];
    hands::click_into(app.window);
    hands::press(&[WINDOWS]);
    pause(60);
    hands::hold(&[F9], 60);
    let _ = ring.wait_for("heard released", PATIENCE);
    hands::hold(&[THREE], 60);
    pause(100);
    hands::release(&[WINDOWS]);
    pause(500);
    ring.settle();
    let number = ring.count("heard Digit(3)") == 1;
    report.check(number, "with a shortcut that holds the Windows key, a number is the ring's", &seen);
    let heard = chords(&ring);
    report.check(heard.is_empty(), format!("and its release opens nothing: {heard:?}"), &seen);
    report.check(ring.broke().is_none(), format!("the ring's process kept running: {:?}", ring.broke()), &seen);
    report.check(hands::in_front() == app.window, "the app is still in front", &seen);
    report.finish("neither hook takes the other's keys");
}
