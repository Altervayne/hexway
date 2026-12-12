//! What happens on the tray thread besides an app's message: the orders
//! the UI leaves, the window's timers (the looks after a foreground change,
//! the retake after Explorer restarted, the next hand-over, the ask after a
//! missed icon), Explorer's own `TaskbarCreated`, what the hold asks, and
//! handing the model to the UI.

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Windows Imports --
use windows::Win32::UI::WindowsAndMessaging::{KillTimer, PostQuitMessage, SetTimer};

// -- Crate Imports --
use super::badge_asks::ask_shown_windows;
use super::badge_events::{badge_owner, replay_badges};
use super::hold_tally::{DemotionTrigger, follow_demotion};
use super::promoted_read::read_promoted_icons;
use super::shell_trays::{broadcast_taskbar_created, look, raise};
use super::tray_facts::SystemFacts;
use super::tray_hooks::{follow_explorer_reorders, look_again_soon};
use super::tray_thread::{BROADCASTING, TrayThread, with_thread};
use super::tray_window::remove_taskband_property;
use super::{TrayOrder, TraySnapshot};
use crate::platform::SystemEvent;
use crate::tray::{FIRST_RECHECK, PaceStep, RefusalTally, RoleAction, SECOND_RECHECK};

/// The tray window's timers: the two looks after a foreground change, the
/// retake after Explorer restarted, and the next hand-over to the UI.
const FIRST_RECHECK_TIMER: usize = 1;
const SECOND_RECHECK_TIMER: usize = 2;
const RETAKE_TIMER: usize = 3;
const PUBLISH_TIMER: usize = 4;
/// The ask that the apps add their icons again, just after an app's message
/// named one the tray never heard added: never inside that message's reply.
const MISSED_ICON_TIMER: usize = 5;
const MISSED_ICON_DELAY: u32 = 50;
/// How often refusals are said on the error stream at most.
const SAY_REFUSALS_EVERY: Duration = Duration::from_secs(60);

/// Read the orders the UI left.
pub(super) fn take_orders() {
    let orders = with_thread(|state| state.shared.orders.lock().map(|mut orders| std::mem::take(&mut *orders)).unwrap_or_default());
    for order in orders.unwrap_or_default() {
        let step = with_thread(|state| {
            let now = state.now();
            match order {
                TrayOrder::Prune => {
                    state.model.prune(&SystemFacts::default());
                    state.badges.book.prune(&badge_owner);
                }
                TrayOrder::SetCalm(calm) => {
                    state.pacer.set_calm(calm);
                    state.badges.pacer.set_calm(calm);
                }
                TrayOrder::ReadPromoted => {
                    state.promoted = read_promoted_icons();
                    return state.pacer.note(crate::tray::Change::Structure, now);
                }
                TrayOrder::LookAgain => {
                    look_again_soon(DemotionTrigger::Layout);
                    return PaceStep::Idle;
                }
                TrayOrder::AskBadges => return ask_shown_windows(state),
                TrayOrder::BadgesOff => {
                    remove_taskband_property(state.windows);
                    state.windows.taskband = false;
                    state.badges.on = false;
                }
                TrayOrder::GiveBack => {
                    state.role.give_back();
                    // SAFETY: ends this thread's own loop.
                    unsafe { PostQuitMessage(0) };
                }
            }
            state.model.take_change().map_or(PaceStep::Idle, |change| state.pacer.note(change, now))
        });
        pace(step.unwrap_or(PaceStep::Idle));
    }
}

/// One of the tray window's timers fired. Each is one shot.
pub(super) fn timer_fired(id: usize) {
    let Some(tray) = with_thread(|state| state.windows.tray) else {
        return;
    };
    // SAFETY: a timer of this thread's own window.
    unsafe {
        let _ = KillTimer(Some(tray), id);
    }
    match id {
        FIRST_RECHECK_TIMER | SECOND_RECHECK_TIMER => {
            let actions = with_thread(|state| {
                let seen = look(state.windows.tray, &mut state.explorer);
                let now = state.now();
                state.role.recheck(seen, now)
            });
            let actions = actions.unwrap_or_default();
            follow_demotion(&actions, DemotionTrigger::Recheck);
            perform(actions);
        }
        RETAKE_TIMER => {
            let actions = with_thread(|state| {
                let seen = look(state.windows.tray, &mut state.explorer);
                let now = state.now();
                state.role.retake_due(seen, now)
            });
            perform(actions.unwrap_or_default());
            follow_explorer_reorders();
        }
        MISSED_ICON_TIMER => {
            let actions = with_thread(|state| {
                let now = state.now();
                state.role.icon_missed(now)
            });
            perform(actions.unwrap_or_default());
        }
        PUBLISH_TIMER => pace(with_thread(|state| state.pacer.step(state.now())).unwrap_or(PaceStep::Idle)),
        _ => {}
    }
}

/// A `TaskbarCreated` reached the tray window: Explorer's, unless this
/// thread is broadcasting its own.
pub(super) fn explorer_broadcast() {
    if BROADCASTING.get() {
        return;
    }
    let actions = with_thread(|state| state.role.taskbar_created(state.now()));
    perform(actions.unwrap_or_default());
}

/// Arm the ask that follows an icon the tray never heard added.
pub(super) fn arm_missed_icon() {
    if let Some(tray) = with_thread(|state| state.windows.tray) {
        // SAFETY: a timer on this thread's own window.
        unsafe { SetTimer(Some(tray), MISSED_ICON_TIMER, MISSED_ICON_DELAY, None) };
    }
}

/// Do what the hold asked.
pub(super) fn perform(actions: Vec<RoleAction>) {
    let Some(tray) = with_thread(|state| state.windows.tray) else {
        return;
    };
    let arm = |id: usize, milliseconds: u64| {
        // SAFETY: a timer on this thread's own window.
        unsafe { SetTimer(Some(tray), id, milliseconds.min(u64::from(u32::MAX)) as u32, None) };
    };
    let replay = with_thread(|state| state.badges.replay.after(&actions, state.now())).flatten();
    for action in actions {
        match action {
            RoleAction::Raise => raise(tray),
            RoleAction::Broadcast => {
                with_thread(|state| {
                    state.model.prune(&SystemFacts::default());
                    state.promoted = read_promoted_icons();
                    let now = state.now();
                    state.pacer.settle_from(now);
                });
                BROADCASTING.set(true);
                broadcast_taskbar_created();
                BROADCASTING.set(false);
                pace(with_thread(|state| state.pacer.step(state.now())).unwrap_or(PaceStep::Idle));
            }
            RoleAction::ArmRechecks => {
                arm(FIRST_RECHECK_TIMER, FIRST_RECHECK);
                arm(SECOND_RECHECK_TIMER, SECOND_RECHECK);
            }
            RoleAction::ArmRetake(milliseconds) => arm(RETAKE_TIMER, milliseconds),
        }
    }
    if let Some(replay) = replay {
        replay_badges(replay);
    }
}

/// Hand the model over now, or arm the timer for when it may go.
pub(super) fn pace(step: PaceStep) {
    match step {
        PaceStep::Publish => {
            with_thread(publish);
        }
        PaceStep::WaitFor(milliseconds) => {
            if let Some(tray) = with_thread(|state| state.windows.tray) {
                // SAFETY: a timer on this thread's own window.
                unsafe { SetTimer(Some(tray), PUBLISH_TIMER, milliseconds.clamp(1, 60_000) as u32, None) };
            }
        }
        PaceStep::Idle => {}
    }
}

/// Hand the whole model to the UI and wake it; say refusals, by reason and
/// count only, at most once a minute.
pub(super) fn publish(state: &mut TrayThread) {
    let snapshot = TraySnapshot {
        held: state.role.holds(),
        icons: state.model.icons().to_vec(),
        promoted: state.promoted.clone(),
    };
    if let Ok(mut slot) = state.shared.snapshot.lock() {
        *slot = Some(snapshot);
    }
    if let Err(error) = state.poster.post_signal(SystemEvent::TrayChanged) {
        eprintln!("hexway: the tray could not wake the bar: {error}");
    }
    state.unsaid.absorb(state.model.take_tally());
    state.unsaid.absorb(state.badges.book.take_tally());
    let due = state.said.is_none_or(|said| said.elapsed() >= SAY_REFUSALS_EVERY);
    if !state.unsaid.is_empty() && due {
        let reasons: Vec<String> = state.unsaid.reasons().iter().map(|(reason, count)| format!("{reason} {count}")).collect();
        eprintln!("hexway: the tray refused messages ({})", reasons.join(", "));
        state.unsaid = RefusalTally::default();
        state.said = Some(Instant::now());
    }
}
