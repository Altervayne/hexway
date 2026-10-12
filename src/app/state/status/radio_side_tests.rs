//! The radio tiles and the Bluetooth guard as the status side runs them, on
//! a made-up clock with no worker: a tile turned off asks for the change and
//! starts the guard, Bluetooth's own report arms it, a refusal the worker
//! counts is seen once, the countdown's end sends Bluetooth on whatever
//! Wi-Fi does, and quitting and the session's end turn it back on while the
//! guard holds. Nothing here touches a real radio.

// -- Std Imports --
use std::sync::mpsc::channel;
use std::thread;
use std::time::Duration;

// -- Crate Imports --
use super::network_worker::{NetworkCommand, NetworkInput};
use super::radio_side::{guard_command, restore_at_session_end};
use super::status_side::StatusSide;
use crate::app::loop_worker::LoopInput;
use crate::app::status::{GUARD_TIME, GuardStep, NetworkState};
use crate::platform::PowerReading;
use crate::ui::RadioName::{Bluetooth, WiFi};
use crate::ui::RadioStateShown::{Off, On};
use crate::ui::{LinkShown, NetworkShown, RadioStateShown};

const SECOND: Duration = Duration::from_secs(1);
const WAIT: Duration = Duration::from_secs(2);

/// A status side whose snapshot shows `network` and both radios.
fn side_with(network: NetworkShown, wifi: RadioStateShown, bluetooth: RadioStateShown) -> StatusSide {
    let mut side = StatusSide::new(PowerReading { on_charger: Some(true), battery: None, energy_saver: false }, &Default::default());
    report(&mut side, network, wifi, bluetooth);
    side
}

fn report(side: &mut StatusSide, network: NetworkShown, wifi: RadioStateShown, bluetooth: RadioStateShown) {
    side.shown.network = NetworkState {
        network,
        radios: Some(vec![(WiFi, wifi), (Bluetooth, bluetooth)]),
        radios_settable: true,
        refusals: side.shown.network.refusals,
    };
}

fn online() -> NetworkShown {
    NetworkShown::Connected { link: LinkShown::Wireless, internet: true, name: None }
}

/// A side whose guard armed at `at`: Bluetooth turned off from its tile a
/// second before, and reported off now.
fn armed_at(at: Duration) -> StatusSide {
    let mut side = side_with(online(), On, On);
    let command = side.press_radio(Bluetooth, true, at - SECOND);
    assert!(matches!(command, Some(NetworkCommand::SetRadio(Bluetooth, false))));
    report(&mut side, online(), On, Off);
    assert_eq!(side.observe_radios(at), [GuardStep::Countdown(15)]);
    side
}

#[test]
fn bluetooth_turned_off_from_its_tile_starts_the_guard_and_its_report_arms_it() {
    let side = armed_at(Duration::from_secs(10));
    assert!(side.guard.armed());
    let mut unguarded = side_with(online(), On, On);
    assert!(unguarded.press_radio(Bluetooth, false, SECOND).is_some());
    report(&mut unguarded, online(), On, Off);
    assert_eq!(unguarded.observe_radios(2 * SECOND), [GuardStep::None], "the guard turned off arms nothing");
    let mut wifi = side_with(online(), On, On);
    assert!(matches!(wifi.press_radio(WiFi, true, SECOND), Some(NetworkCommand::SetRadio(WiFi, false))));
    assert!(!wifi.guard.holds(), "Wi-Fi is never guarded");
    assert!(side_with(online(), On, On).press_radio(Bluetooth, true, SECOND).is_some());
    let mut unlisted = StatusSide::new(PowerReading { on_charger: None, battery: None, energy_saver: false }, &Default::default());
    assert!(unlisted.press_radio(Bluetooth, true, SECOND).is_none(), "no radio listed, no click");
}

#[test]
fn a_refusal_the_worker_counts_is_seen_once_and_ends_the_ask() {
    let mut side = side_with(online(), On, On);
    side.press_radio(Bluetooth, true, SECOND);
    side.shown.network.refusals = [0, 1];
    assert_eq!(side.observe_radios(2 * SECOND), [GuardStep::None, GuardStep::None]);
    assert!(!side.guard.holds(), "refused: nothing to guard");
    assert!(side.toggles.refusal_shown(2 * SECOND));
    side.press_radio(Bluetooth, true, 6 * SECOND);
    assert_eq!(side.observe_radios(7 * SECOND), [GuardStep::None], "the same count is no new refusal");
    assert!(side.guard.holds(), "the new ask stands");
    let mut armed = armed_at(Duration::from_secs(20));
    armed.shown.network.refusals = [0, 1];
    armed.observe_radios(Duration::from_secs(21));
    assert!(armed.guard.armed(), "a refusal during the countdown keeps the revert");
}

#[test]
fn the_countdown_ends_by_sending_bluetooth_on_and_an_unsent_revert_retries() {
    let start = Duration::from_secs(30);
    let mut side = armed_at(start);
    let step = side.guard.tick(start + GUARD_TIME);
    assert_eq!(step, GuardStep::TurnOn);
    assert!(matches!(guard_command(step), Some(NetworkCommand::SetRadio(Bluetooth, true))));
    assert!(guard_command(GuardStep::Countdown(4)).is_none());
    assert_eq!(side.radio_not_sent(Bluetooth, start + GUARD_TIME), GuardStep::None, "the first failure retries");
    assert!(side.guard.holds());
    assert_eq!(side.radio_not_sent(WiFi, start + GUARD_TIME), GuardStep::None, "Wi-Fi tells the guard nothing");
}

#[test]
fn quitting_turns_bluetooth_back_on_through_the_worker_while_the_guard_holds() {
    let mut asked = side_with(online(), On, On);
    asked.press_radio(Bluetooth, true, SECOND);
    let mut sent = Vec::new();
    let restored = asked.restore_before_quit(
        |command| {
            let NetworkCommand::RestoreBluetooth(reply) = command else {
                return false;
            };
            sent.push(());
            reply.send(true).is_ok()
        },
        WAIT,
    );
    assert_eq!(restored, Some(true));
    assert_eq!(sent.len(), 1, "asked off, not yet armed: still put back");
    assert!(!asked.guard.holds());
    let mut armed = armed_at(Duration::from_secs(40));
    assert_eq!(armed.restore_before_quit(|_| false, WAIT), Some(false), "no worker took it");
    let mut idle = side_with(online(), On, On);
    assert_eq!(idle.restore_before_quit(|_| panic!("nothing to put back"), WAIT), None);
}

/// Whether the session's end, run now, sends the worker `RestoreBluetooth`
/// and hears it allowed.
fn session_end_restores(side: &StatusSide) -> Option<bool> {
    let (sender, receiver) = channel::<LoopInput<NetworkInput>>();
    side.share_with_session_end(Some(sender));
    let answering = thread::spawn(move || match receiver.recv_timeout(WAIT) {
        Ok(LoopInput::Work(NetworkInput::Command(NetworkCommand::RestoreBluetooth(reply)))) => reply.send(true).is_ok(),
        _ => false,
    });
    let restored = restore_at_session_end(&side.session_restore, WAIT);
    let heard = answering.join().expect("the stand-in worker");
    assert_eq!(restored.is_some(), heard, "a restore sent is a restore heard");
    restored
}

#[test]
fn the_sessions_end_turns_bluetooth_back_on_from_the_ask_to_a_failure_and_never_after() {
    let start = Duration::from_secs(50);
    let mut asked = side_with(online(), On, On);
    asked.press_radio(Bluetooth, true, start);
    assert_eq!(session_end_restores(&asked), Some(true), "asked off, not yet armed");
    let mut failed = armed_at(start);
    assert_eq!(failed.guard.tick(start + GUARD_TIME), GuardStep::TurnOn);
    assert_eq!(failed.radio_not_sent(Bluetooth, start + GUARD_TIME), GuardStep::None);
    assert_eq!(failed.guard.tick(start + GUARD_TIME * 2), GuardStep::TurnOn, "the one retry");
    assert_eq!(failed.radio_not_sent(Bluetooth, start + GUARD_TIME * 2), GuardStep::Failed);
    assert_eq!(session_end_restores(&failed), Some(true), "a failed revert still tries at the end");
    let mut kept = armed_at(start);
    assert_eq!(session_end_restores(&kept), Some(true), "armed");
    assert!(kept.guard.keep_off());
    assert_eq!(session_end_restores(&kept), None, "kept off: nothing to put back");
}

#[test]
fn wifi_gone_unavailable_with_no_network_still_reverts_at_the_end() {
    let start = Duration::from_secs(60);
    let mut side = armed_at(start);
    report(&mut side, NetworkShown::NotConnected, RadioStateShown::Unavailable, Off);
    assert_eq!(side.observe_radios(start + SECOND), [GuardStep::None]);
    report(&mut side, NetworkShown::NotConnected, Off, Off);
    assert_eq!(side.observe_radios(start + 2 * SECOND), [GuardStep::None], "airplane mode or not");
    assert!(side.guard.armed());
    let due = side.guard.tick(start + GUARD_TIME);
    assert_eq!(due, GuardStep::TurnOn);
    assert!(matches!(guard_command(due), Some(NetworkCommand::SetRadio(Bluetooth, true))));
}
