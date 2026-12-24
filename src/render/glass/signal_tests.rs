//! What Windows says of glass, printed as it changes, for whoever turns its
//! settings on and off meanwhile. It opens a window and is run by hand as
//! `window_tests` are.

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::test_stage::{area, passes, pump_waiting};
use crate::platform::{
    EffectsReading, EffectsWatch, Window, contrast_theme, create_card_window, enable_per_monitor_dpi_awareness, energy_saver_on,
    read_session_place,
};

/// How long the signals are watched.
const WATCHED: Duration = Duration::from_secs(60);

/// How long the compositor may take to say whether effects are supported and
/// fast.
const ANSWER_LIMIT: Duration = Duration::from_secs(5);

/// `watch` as it stands, with the code of each read Windows refused.
fn told(watch: &EffectsWatch) -> String {
    let refused = watch.refused();
    let codes = [("transparency", refused.transparency), ("supported", refused.supported), ("fast", refused.fast)];
    let codes: String = codes
        .iter()
        .filter_map(|(name, code)| code.map(|code| format!("  {name} refused with 0x{code:08X}")))
        .collect();
    format!("{:?}{codes}", watch.latest())
}

/// A watch of `window` answers everything within the limit.
fn answers(name: &str, window: &Window) -> bool {
    passes(name, || {
        let watch = EffectsWatch::start(window.handle()).expect("a thread");
        let begun = Instant::now();
        while !watch.latest().is_whole() && begun.elapsed() < ANSWER_LIMIT {
            pump_waiting();
            std::thread::sleep(Duration::from_millis(10));
        }
        println!("  after {:.2} s  {}", begun.elapsed().as_secs_f32(), told(&watch));
        assert!(watch.latest().is_whole(), "something did not answer");
    })
}

#[test]
#[ignore = "opens windows and watches Windows' settings for a minute; run by hand"]
fn the_signals_as_windows_changes_them() {
    let _ = enable_per_monitor_dpi_awareness();
    let windows = [area(200, 100), area(400, 300)].map(|area| create_card_window(area).expect("a window"));
    windows.iter().for_each(Window::show);
    let mut all = answers("supported and fast answer for one window", &windows[0]);
    all &= answers("supported and fast answer for another window", &windows[1]);

    let watch = EffectsWatch::start(windows[0].handle()).expect("a thread");
    let begun = Instant::now();
    let read_here = || (contrast_theme(), energy_saver_on(), read_session_place().remote);
    let (mut effects, mut here) = (EffectsReading::default(), read_here());
    println!("read here, looked at five times a second: contrast, energy saver, remote = {here:?}");
    println!("turn transparency effects off and on, then the others, within {} s", WATCHED.as_secs());
    let (mut switches, mut missing_since, mut longest_missing) = (0, Some(begun), Duration::ZERO);
    while begun.elapsed() < WATCHED {
        pump_waiting();
        // The watch reads only when Windows says something changed, so a
        // change seen here is a change event that came.
        if watch.latest() != effects {
            let before = std::mem::replace(&mut effects, watch.latest());
            if before.transparency.is_some() && before.transparency != effects.transparency {
                switches += 1;
            }
            println!("{:6.2} s  event  {}", begun.elapsed().as_secs_f32(), told(&watch));
        }
        if effects.is_whole() {
            missing_since = None;
        } else {
            longest_missing = longest_missing.max(missing_since.get_or_insert_with(Instant::now).elapsed());
        }
        if read_here() != here {
            here = read_here();
            println!("{:6.2} s  read   contrast, energy saver, remote = {here:?}", begun.elapsed().as_secs_f32());
        }
        std::thread::sleep(Duration::from_millis(200));
    }
    all &= passes("the same watch still answers after transparency was switched", || {
        println!("  {switches} switches seen, longest without an answer {:.2} s", longest_missing.as_secs_f32());
        assert!(switches > 0, "transparency was not switched, or its event did not come");
        assert!(watch.latest().is_whole() && longest_missing < ANSWER_LIMIT, "an answer went missing");
    });
    all &= answers("supported and fast answer a new watch after the switch", &windows[1]);
    assert!(all);
}
