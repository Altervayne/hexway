//! Start's inline confirm against input that could run it by accident: a held
//! Enter with or without its repeat flag, a double or slow click, and the
//! keyboard's way through the power menu. A deliberate press after the confirm
//! arms still runs it.

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::start_tests::{opened, press};
use super::{
    Start, StartAction, StartButton, StartKey, StartKeyEvent, StartModifiers, StartOutcome,
    StartPointerEvent, StartRun, Target,
};
use crate::render::{LogicalPoint, LogicalRect};
use crate::ui::widget::QuickAction;

/// The fastest keyboard repeat: 250 ms before the first repeat, then about 30
/// a second.
const FASTEST_REPEAT_DELAY: Duration = Duration::from_millis(250);
const FASTEST_REPEAT_INTERVAL: Duration = Duration::from_millis(33);

/// Past the default double-click time, which a click's confirm waits out.
const PAST_A_DOUBLE_CLICK: Duration = Duration::from_millis(550);

/// Start with "restart" typed and its confirm opened by an Enter still held.
fn confirm_opened_by_enter() -> Start {
    let mut start = opened(Vec::new());
    for character in "restart".chars() {
        start.on_key(StartKeyEvent::Character(character));
    }
    let opening = start.on_key(press(StartKey::Enter, false));
    assert_eq!(opening.action, StartAction::None);
    assert!(start.confirm.is_some());
    start
}

/// Let `elapsed` pass for the open confirm and a press under way.
fn wait(start: &mut Start, elapsed: Duration) {
    if let Some(confirm) = start.confirm.as_mut() {
        confirm.age(elapsed);
    }
    start.press_began = start.press_began.map(|began| began - elapsed);
}

#[test]
fn an_enter_held_through_half_a_second_of_repeats_runs_nothing() {
    let mut start = confirm_opened_by_enter();
    wait(&mut start, Duration::from_millis(500));
    for _ in 0..15 {
        let outcome = start.on_key(press(StartKey::Enter, true));
        assert_eq!(outcome.action, StartAction::None);
        wait(&mut start, FASTEST_REPEAT_INTERVAL);
    }
    // A repeat that arrives unmarked still meets an Enter that never came up.
    let unmarked = start.on_key(press(StartKey::Enter, false));
    assert_eq!(unmarked.action, StartAction::None);
    assert!(start.confirm.is_some());
}

#[test]
fn the_fastest_repeat_setting_runs_nothing() {
    let mut start = confirm_opened_by_enter();
    wait(&mut start, FASTEST_REPEAT_DELAY);
    for _ in 0..30 {
        let outcome = start.on_key(press(StartKey::Enter, true));
        assert_eq!(outcome.action, StartAction::None);
        wait(&mut start, FASTEST_REPEAT_INTERVAL);
    }
}

#[test]
fn a_fresh_enter_after_the_release_and_the_delay_runs_it() {
    let mut start = confirm_opened_by_enter();
    let released = start.on_key(StartKeyEvent::Released(StartKey::Enter));
    assert!(released.redraw);
    // Up again, but too soon.
    let early = start.on_key(press(StartKey::Enter, false));
    assert_eq!(early.action, StartAction::None);
    start.on_key(StartKeyEvent::Released(StartKey::Enter));
    wait(&mut start, Duration::from_millis(300));
    let accepted = start.on_key(press(StartKey::Enter, false));
    assert_eq!(
        accepted.action,
        StartAction::Run(StartRun::Quick(QuickAction::Restart))
    );
}

#[test]
fn an_auto_repeated_enter_never_accepts_even_a_confirm_a_click_opened() {
    let mut start = opened(Vec::new());
    start.toggle_power_menu();
    start.activate_target(Target::MenuRow(1), Instant::now());
    wait(&mut start, Duration::from_millis(500));
    let repeated = start.on_key(press(StartKey::Enter, true));
    assert_eq!(repeated.action, StartAction::None);
    assert!(start.confirm.is_some());
}

#[test]
fn the_second_click_of_a_double_click_does_not_accept_the_confirm() {
    let mut start = opened(Vec::new());
    start.toggle_power_menu();
    let opened_at = Instant::now();
    start.activate_target(Target::MenuRow(1), opened_at);
    assert!(start.confirm.is_some());
    // The second press began before the confirm armed, wherever it ends.
    let second = start.activate_target(Target::ConfirmYes, opened_at);
    assert_eq!(second.action, StartAction::None);
    // A click opened it: a slow second click, 400 ms on, is still inside
    // Windows' double-click time.
    let slow = start.activate_target(Target::ConfirmYes, opened_at + Duration::from_millis(400));
    assert_eq!(slow.action, StartAction::None);
    let deliberate = opened_at + Duration::from_millis(600);
    let accepted = start.activate_target(Target::ConfirmYes, deliberate);
    assert_eq!(
        accepted.action,
        StartAction::Run(StartRun::Quick(QuickAction::Restart))
    );
}

// ###################
// # Clicks and keys #
// ###################

/// Where the Restart result and the confirm's Yes were drawn.
const ROW: LogicalRect = LogicalRect {
    left: 0.0,
    top: 100.0,
    right: 600.0,
    bottom: 144.0,
};
const YES: LogicalRect = LogicalRect {
    left: 0.0,
    top: 150.0,
    right: 200.0,
    bottom: 180.0,
};
const AT_ROW: LogicalPoint = LogicalPoint { x: 50.0, y: 120.0 };
const AT_YES: LogicalPoint = LogicalPoint { x: 50.0, y: 160.0 };

/// Start with "restart" typed and the result row and Yes drawn. The query
/// finds the Actions header (line 0) and Restart (line 1).
fn restart_found() -> Start {
    let mut start = opened(Vec::new());
    for character in "restart".chars() {
        start.on_key(StartKeyEvent::Character(character));
    }
    start.hits = vec![(ROW, Target::Row(1)), (YES, Target::ConfirmYes)];
    start
}

fn click(start: &mut Start, at: LogicalPoint) -> StartOutcome {
    start.on_pointer(StartPointerEvent::Pressed {
        position: at,
        button: StartButton::Primary,
        modifiers: StartModifiers::default(),
        touch: false,
    });
    release(start, at)
}

fn release(start: &mut Start, at: LogicalPoint) -> StartOutcome {
    start.on_pointer(StartPointerEvent::Released {
        position: at,
        button: StartButton::Primary,
        modifiers: StartModifiers::default(),
    })
}

fn ran(outcome: &StartOutcome) -> bool {
    matches!(outcome.action, StartAction::Run(_))
}

#[test]
fn an_enter_held_since_before_a_click_opened_confirm_armed_never_runs_it() {
    let mut start = restart_found();
    assert!(!ran(&click(&mut start, AT_ROW)));
    assert!(start.confirm.is_some());
    wait(&mut start, Duration::from_millis(50));
    assert!(!ran(&start.on_key(press(StartKey::Enter, false))));
    // Held past the delay, its repeats arriving without the repeat flag.
    wait(&mut start, Duration::from_millis(450));
    for _ in 0..20 {
        assert!(!ran(&start.on_key(press(StartKey::Enter, false))));
        wait(&mut start, FASTEST_REPEAT_INTERVAL);
    }
    start.on_key(StartKeyEvent::Released(StartKey::Enter));
    assert!(ran(&start.on_key(press(StartKey::Enter, false))));
}

#[test]
fn a_slow_click_pressed_before_the_confirm_armed_never_runs_it() {
    let mut start = restart_found();
    click(&mut start, AT_ROW);
    wait(&mut start, Duration::from_millis(150));
    start.on_pointer(StartPointerEvent::Pressed {
        position: AT_YES,
        button: StartButton::Primary,
        modifiers: StartModifiers::default(),
        touch: false,
    });
    // Released well after the confirm armed: the press is what counts.
    wait(&mut start, Duration::from_millis(300));
    assert!(!ran(&release(&mut start, AT_YES)));
    assert!(start.confirm.is_some());
}

#[test]
fn a_deliberate_click_on_yes_after_the_double_click_time_runs_it() {
    let mut start = restart_found();
    click(&mut start, AT_ROW);
    wait(&mut start, Duration::from_millis(350));
    assert!(!ran(&click(&mut start, AT_YES)), "the second half of a slow double-click");
    wait(&mut start, PAST_A_DOUBLE_CLICK);
    assert_eq!(
        click(&mut start, AT_YES).action,
        StartAction::Run(StartRun::Quick(QuickAction::Restart))
    );
}

#[test]
fn the_power_menu_by_keyboard_never_runs_on_a_held_enter() {
    let mut start = opened(Vec::new());
    start.on_key(StartKeyEvent::Pressed {
        key: StartKey::Tab,
        modifiers: StartModifiers {
            shift: true,
            ..StartModifiers::default()
        },
        repeat: false,
    });
    assert_eq!(start.focus, Some(Target::Power));
    start.on_key(press(StartKey::Enter, false));
    start.on_key(StartKeyEvent::Released(StartKey::Enter));
    assert!(start.power_menu_open);
    start.on_key(press(StartKey::Down, false));
    assert!(!ran(&start.on_key(press(StartKey::Enter, false))));
    assert!(start.confirm.is_some());
    // Held: first with the repeat flag, then without it.
    wait(&mut start, FASTEST_REPEAT_DELAY);
    for repeat in [true, false] {
        for _ in 0..20 {
            assert!(!ran(&start.on_key(press(StartKey::Enter, repeat))));
            wait(&mut start, FASTEST_REPEAT_INTERVAL);
        }
    }
    start.on_key(StartKeyEvent::Released(StartKey::Enter));
    assert!(ran(&start.on_key(press(StartKey::Enter, false))));
}

#[test]
fn an_earlier_enter_does_not_stop_a_click_opened_confirm_from_arming() {
    let mut start = restart_found();
    start.on_key(press(StartKey::Enter, false));
    start.on_key(StartKeyEvent::Released(StartKey::Enter));
    start.on_key(press(StartKey::Escape, false));
    assert!(start.confirm.is_none());
    click(&mut start, AT_ROW);
    wait(&mut start, PAST_A_DOUBLE_CLICK);
    assert!(ran(&click(&mut start, AT_YES)));
}

#[test]
fn a_power_row_confirm_an_enter_opened_waits_for_that_enter_to_come_up() {
    let mut start = opened(Vec::new());
    start.toggle_power_menu();
    // Down to Restart: Sleep, first, asks nothing.
    start.on_key(press(StartKey::Down, false));
    start.on_key(press(StartKey::Down, false));
    start.on_key(press(StartKey::Enter, false));
    assert!(start.confirm.is_some());
    // Long past the delay, a repeat arrives without its flag.
    wait(&mut start, Duration::from_millis(600));
    assert!(!ran(&start.on_key(press(StartKey::Enter, false))));
}

#[test]
fn the_enter_that_opened_the_power_menu_never_runs_sleep() {
    let mut start = opened(Vec::new());
    start.focus = Some(Target::Power);
    start.on_key(press(StartKey::Enter, false));
    assert!(start.power_menu_open);
    assert_eq!(start.focus, Some(Target::MenuRow(0)), "Sleep, which asks nothing");
    // Held: a repeat that arrives without its flag.
    assert_eq!(start.on_key(press(StartKey::Enter, false)).action, StartAction::None);
    assert!(start.power_menu_open);
    start.on_key(StartKeyEvent::Released(StartKey::Enter));
    assert_eq!(
        start.on_key(press(StartKey::Enter, false)).action,
        StartAction::Run(StartRun::Quick(QuickAction::Sleep))
    );
}
