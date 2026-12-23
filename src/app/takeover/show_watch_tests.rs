//! Hearing Explorer show its taskbar, the looks at the hold, and the app's
//! give-back, on the hands that only record: a take listens for shows after
//! the record and before it sets auto-hide, and a refused take stops
//! listening before it gives back; a take and an Explorer restart wait for
//! the strips between setting auto-hide and hiding; a look hides what shows
//! only while the phase holds and the hold stands, and only the held
//! Explorer's windows, so a taskbar the take itself showed again is hidden
//! by the first look after it, a restarted Explorer's waits for its restart
//! to be handled, and a give-back, which takes the hold out before it shows
//! anything, is never fought.

// -- Crate Imports --
use super::hold_look::{HoldLook, bring_back, follows_given_back, look_at_hold};
use super::restore_guard::{Held, HeldSlot};
use super::trial::TakeoverPhase;
use super::way_back::{WayBack, awaits_release, rehide_after_restart, take_over};
use super::recorder_harness::{Recorder, steps};
use crate::config::Hold;

/// A slot holding a hold Hexway set auto-hide on for (from 2 to 3).
fn holding(slot: &HeldSlot) -> &HeldSlot {
    let hold = Hold { owner_id: 1, owner_started: 1, before: 2, applied: 3, taken_at: 0 };
    slot.note(Held { hold, record: "shell-restore.ini".into(), installation: "5d1f0c8a93b7e214".to_owned() });
    slot
}

const KEPT: TakeoverPhase = TakeoverPhase::Kept;

#[test]
fn a_take_listens_for_shows_before_it_changes_anything_and_a_refused_take_stops_listening() {
    let mut hands = Recorder::default();
    take_over(&mut hands, (1, 1), 0).expect("taken");
    let at = |step: &str| hands.steps.iter().position(|taken| taken == step).expect(step);
    assert!(at("hold 2 3") < at("watch") && at("watch") < at("set 3"), "after the record, before auto-hide");
    assert!(hands.watching, "a take that holds keeps listening");
    for mut refused in [Recorder { taskbars: false, ..Recorder::default() }, Recorder { tray_takes: false, ..Recorder::default() }] {
        assert!(take_over(&mut refused, (1, 1), 0).is_err());
        assert!(!refused.watching, "a refused take stops listening");
        let at = |step: &str| refused.steps.iter().position(|taken| taken == step).expect(step);
        assert!(at("unwatch") < at("show"), "before the give-back shows the taskbar");
    }
    for mut unchanged in [Recorder { state: None, ..Recorder::default() }, Recorder { record_writes: false, ..Recorder::default() }] {
        assert!(take_over(&mut unchanged, (1, 1), 0).is_err());
        assert!(!steps(&unchanged).contains(&"watch"), "no record, nothing listened for");
    }
}

#[test]
fn a_take_waits_for_the_strips_between_setting_auto_hide_and_hiding_unless_it_was_already_on() {
    let mut hands = Recorder::default();
    take_over(&mut hands, (1, 1), 0).expect("taken");
    let at = |step: &str| hands.steps.iter().position(|taken| taken == step).expect(step);
    assert!(at("set 3") < at("await") && at("await") < at("hide"));
    let mut already = Recorder { state: Some(3), ..Recorder::default() };
    take_over(&mut already, (1, 1), 0).expect("taken");
    let steps_taken = ["read", "guardian", "hold 3 3", "watch", "set 3", "read", "hide", "await hidden", "bands", "take tray"];
    assert_eq!(steps(&already), steps_taken, "no strips to wait for");
    assert!(awaits_release(0) && awaits_release(2) && !awaits_release(1) && !awaits_release(3));
}

#[test]
fn an_explorer_restart_sets_auto_hide_waits_for_the_strips_then_hides_and_listens() {
    let hold = Hold { owner_id: 1, owner_started: 1, before: 2, applied: 3, taken_at: 0 };
    let mut hands = Recorder::default();
    rehide_after_restart(&mut hands, &hold);
    assert_eq!(steps(&hands), ["set 3", "await", "hide", "watch"]);
    let watch = include_str!("../state/takeover/takeover_watch.rs");
    assert!(watch.contains("rehide_after_restart(self, &hold);"), "the app's restart runs these steps");
}

#[test]
fn a_look_hides_only_while_the_phase_holds_and_the_hold_stands_and_follows_a_hold_given_back() {
    let trial = TakeoverPhase::trial(std::time::Duration::ZERO, false);
    let cases = [
        (TakeoverPhase::Beside, false, HoldLook::Beside),
        (TakeoverPhase::Beside, true, HoldLook::Beside),
        (trial, false, HoldLook::GivenBack),
        (KEPT, false, HoldLook::GivenBack),
    ];
    for (phase, held, look) in cases {
        let slot = HeldSlot::new();
        let slot = if held { holding(&slot) } else { &slot };
        let mut hands = Recorder { secondary_shown: true, ..Recorder::default() };
        assert_eq!(look_at_hold(&mut hands, phase, slot, Some(1), "tick"), look, "{phase:?} {held}");
        assert!(hands.steps.is_empty() && hands.secondary_shown, "{phase:?} {held}");
    }
    for phase in [trial, KEPT] {
        let slot = HeldSlot::new();
        let mut hands = Recorder { hidden: true, secondary_shown: true, ..Recorder::default() };
        assert_eq!(look_at_hold(&mut hands, phase, holding(&slot), Some(1), "tick"), HoldLook::Held { hidden: 1 });
        assert_eq!(steps(&hands), ["hide shown 1 by tick"]);
        assert!(!hands.secondary_shown && slot.holds());
    }
}

#[test]
fn a_secondary_taskbar_the_take_shows_again_is_hidden_by_the_first_look_after_it() {
    let slot = HeldSlot::new();
    let mut hands = Recorder { bands_show_secondary: true, ..Recorder::default() };
    take_over(&mut hands, (1, 1), 0).expect("taken");
    assert!(hands.hidden && hands.secondary_shown, "the bands' settle showed it after the hide");
    assert_eq!(look_at_hold(&mut hands, KEPT, holding(&slot), Some(1), "bands"), HoldLook::Held { hidden: 1 });
    assert!(!hands.secondary_shown && hands.hidden);
    assert_eq!(look_at_hold(&mut hands, KEPT, &slot, Some(1), "tick"), HoldLook::Held { hidden: 0 }, "nothing more");
}

#[test]
fn a_restarted_explorer_s_taskbar_is_left_to_the_restart_until_it_is_handled() {
    let slot = HeldSlot::new();
    let slot = holding(&slot);
    // Explorer restarted as process 9: its taskbar shows, auto-hide not yet back.
    let mut hands = Recorder { explorer: 9, secondary_shown: true, ..Recorder::default() };
    assert_eq!(look_at_hold(&mut hands, KEPT, slot, Some(1), "layout"), HoldLook::Held { hidden: 0 });
    assert_eq!(look_at_hold(&mut hands, KEPT, slot, None, "tick"), HoldLook::Held { hidden: 0 });
    assert!(!hands.hidden && hands.secondary_shown, "still shown for the restart to set auto-hide first");
    // The restart was handled: process 9 is the held Explorer now.
    assert_eq!(look_at_hold(&mut hands, KEPT, slot, Some(9), "tick"), HoldLook::Held { hidden: 2 });
    assert!(hands.hidden && !hands.secondary_shown);
}

#[test]
fn the_app_s_give_back_takes_the_hold_out_before_it_shows_anything_and_no_look_hides_after() {
    static SLOT: HeldSlot = HeldSlot::new();
    holding(&SLOT);
    let mut hands = Recorder { slot: Some(&SLOT), hidden: true, ..Recorder::default() };
    let back = bring_back(&mut hands, &SLOT, true, || Some(3), WayBack::TurnedOff).expect("held");
    assert!(back.put_back && back.recorded);
    assert_eq!(hands.held_at_show, [false], "the hold was out when the taskbar showed");
    assert_eq!(steps(&hands), ["unwatch", "show", "tray", "set 2", "read", "release Clean"]);
    hands.steps.clear();
    // During the rest of the give-back the phase still holds: a look follows, never hides.
    assert_eq!(look_at_hold(&mut hands, KEPT, &SLOT, Some(1), "layout"), HoldLook::GivenBack);
    assert_eq!(look_at_hold(&mut hands, TakeoverPhase::Beside, &SLOT, Some(1), "tick"), HoldLook::Beside);
    assert!(hands.steps.is_empty());
    assert!(!hands.hidden && hands.secondary_shown, "the taskbar stays shown on every screen");
}

#[test]
fn a_hold_the_restore_guard_gave_back_is_shown_once_more_and_nothing_held_does_nothing() {
    // A look's hide asked just before the guard's show can land after it.
    let mut hands = Recorder { hidden: true, ..Recorder::default() };
    let back = bring_back(&mut hands, &HeldSlot::new(), true, || panic!("no hold, no read"), WayBack::Panic);
    assert_eq!(back.map(|back| back.put_back && back.recorded), Some(true));
    assert_eq!(steps(&hands), ["unwatch", "show", "tray"]);
    assert!(!hands.hidden);
    let mut beside = Recorder::default();
    assert_eq!(bring_back(&mut beside, &HeldSlot::new(), false, || None, WayBack::Quit), None);
    assert!(beside.steps.is_empty());
}

#[test]
fn the_guard_s_wake_is_followed_once_and_a_stray_wake_follows_nothing() {
    let trial = TakeoverPhase::trial(std::time::Duration::ZERO, false);
    let slot = HeldSlot::new();
    for phase in [trial, KEPT] {
        assert!(follows_given_back(phase, &slot), "{phase:?}: the guard gave the hold back");
        assert!(!follows_given_back(phase, holding(&HeldSlot::new())), "{phase:?}: a hold still stands");
    }
    assert!(!follows_given_back(TakeoverPhase::Beside, &slot), "a wake with no hold follows nothing");
    // The follow is the app's give-back: the phase ends, so a second wake finds nothing.
    let mut hands = Recorder::default();
    assert!(bring_back(&mut hands, &slot, true, || None, WayBack::Panic).is_some());
    assert!(!follows_given_back(TakeoverPhase::Beside, &slot), "acted on once");
    assert!(!slot.wake_given_back(), "no poster kept, no wake posted");
    let watch = include_str!("../state/takeover/takeover_watch.rs");
    assert!(watch.contains("if follows_given_back(self.takeover.phase, &HELD) {"));
    let tick = include_str!("../state/tick_work.rs");
    assert!(tick.contains("SystemEvent::HoldGivenBack => self.on_hold_given_back(),"));
    let guard = include_str!("restore_guard.rs");
    assert!(guard.contains("HELD.wake_given_back();"), "the guard wakes the app after it gave the hold back");
}

#[test]
fn every_look_at_the_hold_and_the_app_s_give_back_go_through_the_pure_steps() {
    let watch = include_str!("../state/takeover/takeover_watch.rs");
    assert!(watch.contains("look_at_hold(self, phase, &HELD, explorer, by)"));
    assert!(watch.contains("self.look_at_taskbar_hold(\"layout\");"));
    assert!(watch.contains("match self.look_at_taskbar_hold(\"tick\") {"));
    assert!(watch.contains("HoldLook::GivenBack => self.bring_taskbar_back(WayBack::Panic),"));
    let bands = include_str!("../state/takeover/takeover_bands.rs");
    assert!(bands.contains("self.look_at_taskbar_hold(\"bands\");"));
    let flow = include_str!("../state/takeover/takeover_flow.rs");
    assert!(flow.contains("bring_back(self, &HELD, holds, taskbar_state, way)"));
}
