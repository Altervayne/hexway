//! The network worker's loop against a stand-in: a radio's change reaches
//! the radios with an answer that comes back on the worker's channel, a
//! refusal or a change that could not be sent is counted, the network's
//! name is read only while it is wanted, a list that is not there reads as
//! not known, Bluetooth is turned back on with a reply whatever happens, a
//! change sent with the stop is still sent, and a worker let go stops at
//! once and has no say in the slot after. Nothing here touches a real radio
//! or network.

// -- Std Imports --
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::network_worker::{self, NetworkCommand, NetworkInput, NetworkLoop, NetworkSystem};
use crate::app::loop_worker::{LoopInput, LoopWorker};
use crate::app::status::{NetworkState, StatusSection, newer_than, next_epoch, publish_network, status_slot};
use crate::platform::{
    Connectivity, LinkKind, NetworkReading, RadioAnswer, RadioKind, RadioReading, RadioState,
};
use crate::ui::{LinkShown, NetworkShown, RadioName, RadioStateShown};

/// A stand-in network list and radios that records what it is asked, and
/// keeps each change's answer for the test to give.
#[derive(Default)]
struct FakeNetwork {
    opens: usize,
    list_there: bool,
    radios: Option<Vec<RadioReading>>,
    settable: bool,
    refuses_to_send: bool,
    refreshes: usize,
    sent: Vec<(RadioKind, bool)>,
    answers: Vec<RadioAnswer>,
}

impl NetworkSystem for FakeNetwork {
    fn open(&mut self) {
        self.opens += 1;
    }

    fn read_network(&mut self, with_name: bool) -> Option<NetworkReading> {
        self.list_there.then(|| NetworkReading {
            connectivity: Connectivity::Internet,
            kind: Some(LinkKind::Wireless),
            name: with_name.then(|| "Corridor-5G".to_owned()),
        })
    }

    fn read_radios(&self) -> Option<Vec<RadioReading>> {
        self.radios.clone()
    }

    fn radios_settable(&self) -> bool {
        self.settable
    }

    fn refresh_radios(&mut self) {
        self.refreshes += 1;
    }

    fn set_radio(&mut self, kind: RadioKind, on: bool, answer: RadioAnswer) -> bool {
        if self.refuses_to_send {
            return false;
        }
        self.sent.push((kind, on));
        self.answers.push(answer);
        true
    }
}

/// The fake's reads with both radios listed.
fn listed() -> FakeNetwork {
    FakeNetwork {
        list_there: true,
        radios: Some(vec![
            RadioReading { kind: RadioKind::WiFi, state: RadioState::On },
            RadioReading { kind: RadioKind::Bluetooth, state: RadioState::Off },
        ]),
        settable: true,
        ..FakeNetwork::default()
    }
}

/// An answer maker whose answers come back on the returned receiver, as the
/// worker's own channel would carry them.
fn answers() -> (impl Fn(RadioName) -> RadioAnswer, Receiver<NetworkInput>) {
    let (sender, receiver): (Sender<NetworkInput>, _) = channel();
    let sender = Mutex::new(sender);
    let maker = move |name: RadioName| -> RadioAnswer {
        let sender = sender.lock().expect("the sender").clone();
        Box::new(move |allowed| {
            let _ = sender.send(NetworkInput::Answered(name, allowed));
        })
    };
    (maker, receiver)
}

fn command(command: NetworkCommand) -> NetworkInput {
    NetworkInput::Command(command)
}

#[test]
fn a_radio_change_is_sent_and_a_refusal_from_windows_is_counted() {
    let mut system = listed();
    let mut state = NetworkLoop::default();
    let (answer, heard) = answers();
    let first = network_worker::serve(&mut system, &mut state, vec![command(NetworkCommand::SetRadio(RadioName::Bluetooth, false))], &answer);
    assert_eq!(system.sent, [(RadioKind::Bluetooth, false)]);
    assert_eq!(first.refusals, [0, 0], "nothing refused before Windows answers");
    assert_eq!(first.radio(RadioName::WiFi), Some(RadioStateShown::On));
    assert_eq!(first.radio(RadioName::Bluetooth), Some(RadioStateShown::Off));
    assert!(first.radios_settable);
    (system.answers.remove(0))(false);
    let refusal = heard.recv_timeout(Duration::from_secs(1)).expect("the answer comes back on the channel");
    let after = network_worker::serve(&mut system, &mut state, vec![refusal], &answer);
    assert_eq!(after.refusals, [0, 1]);
    let allowed = network_worker::serve(&mut system, &mut state, vec![NetworkInput::Answered(RadioName::WiFi, true)], &answer);
    assert_eq!(allowed.refusals, [0, 1], "an allowed change counts nothing");
    let again = network_worker::serve(&mut system, &mut state, vec![NetworkInput::Answered(RadioName::Bluetooth, false)], &answer);
    assert_eq!(again.refusals, [0, 2], "each refusal is counted, so a merged wakeup cannot lose one");
}

#[test]
fn a_change_that_cannot_be_sent_counts_as_refused() {
    let mut system = FakeNetwork { refuses_to_send: true, ..listed() };
    let mut state = NetworkLoop::default();
    let (answer, _) = answers();
    let read = network_worker::serve(&mut system, &mut state, vec![command(NetworkCommand::SetRadio(RadioName::WiFi, false))], &answer);
    assert_eq!(read.refusals, [1, 0]);
    assert!(system.sent.is_empty());
}

#[test]
fn the_name_is_read_only_while_wanted_and_a_missing_list_is_not_known() {
    let mut system = listed();
    let mut state = NetworkLoop::default();
    let (answer, _) = answers();
    let plain = network_worker::serve(&mut system, &mut state, Vec::new(), &answer);
    assert_eq!(plain.network, NetworkShown::Connected { link: LinkShown::Wireless, internet: true, name: None });
    let named = network_worker::serve(&mut system, &mut state, vec![command(NetworkCommand::Name(true))], &answer);
    assert!(matches!(named.network, NetworkShown::Connected { name: Some(_), .. }));
    let unnamed = network_worker::serve(&mut system, &mut state, vec![command(NetworkCommand::Name(false))], &answer);
    assert!(matches!(unnamed.network, NetworkShown::Connected { name: None, .. }));
    let mut gone = FakeNetwork::default();
    let unknown = network_worker::serve(&mut gone, &mut NetworkLoop::default(), Vec::new(), &answer);
    assert_eq!(unknown.network, NetworkShown::Unknown);
    assert_eq!(unknown.radios, None, "radios not listed yet are not 'none'");
    assert!(!unknown.radios_settable);
    assert_eq!(gone.opens, 1, "every batch opens what is not open");
    network_worker::serve(&mut system, &mut state, vec![command(NetworkCommand::Refresh)], &answer);
    assert_eq!(system.refreshes, 1);
}

#[test]
fn bluetooth_is_restored_with_a_reply_whether_or_not_it_could_be_sent() {
    let mut system = listed();
    let mut state = NetworkLoop::default();
    let (answer, _) = answers();
    let (reply, told) = channel();
    network_worker::serve(&mut system, &mut state, vec![command(NetworkCommand::RestoreBluetooth(reply))], &answer);
    assert_eq!(system.sent, [(RadioKind::Bluetooth, true)]);
    (system.answers.remove(0))(true);
    assert_eq!(told.recv_timeout(Duration::from_secs(1)), Ok(true));
    let mut stuck = FakeNetwork { refuses_to_send: true, ..listed() };
    let (reply, told) = channel();
    network_worker::serve(&mut stuck, &mut state, vec![command(NetworkCommand::RestoreBluetooth(reply))], &answer);
    assert_eq!(told.recv_timeout(Duration::from_secs(1)), Ok(false), "a restore never sent says so at once");
}

#[test]
fn a_worker_let_go_stops_at_once_and_its_late_writes_never_land() {
    let slot = status_slot();
    let epoch = next_epoch(&slot, StatusSection::Network);
    let worker_slot = Arc::clone(&slot);
    let (published, heard) = channel();
    let worker = LoopWorker::<NetworkInput>::spawn("test-network", move |receiver, _callbacks| {
        let mut system = listed();
        let answer = |_: RadioName| -> RadioAnswer { Box::new(|_| {}) };
        let notify = move || {
            let _ = published.send(());
        };
        network_worker::run_loop(&receiver, &mut system, (&worker_slot, epoch), (&answer, &notify));
    })
    .expect("the worker starts");
    heard.recv_timeout(Duration::from_secs(5)).expect("the first pass publishes");
    let read = newer_than(&slot, 0).expect("a state");
    assert!(read.network.radios.is_some());
    let started = Instant::now();
    worker.release();
    assert!(started.elapsed() < Duration::from_millis(200), "letting go never waits");
    let after = next_epoch(&slot, StatusSection::Network);
    assert!(after > epoch);
    assert!(!publish_network(&slot, epoch, read.network), "the old epoch has no say");
    let cleared = newer_than(&slot, 0).expect("a state");
    assert_eq!(cleared.network, NetworkState::default());
}

#[test]
fn a_change_sent_with_the_stop_is_still_sent() {
    let slot = status_slot();
    let epoch = next_epoch(&slot, StatusSection::Network);
    let (sender, receiver) = channel();
    sender.send(LoopInput::Work(command(NetworkCommand::SetRadio(RadioName::Bluetooth, true)))).unwrap();
    sender.send(LoopInput::Stop).unwrap();
    let mut system = listed();
    let answer = |_: RadioName| -> RadioAnswer { Box::new(|_| {}) };
    network_worker::run_loop(&receiver, &mut system, (&slot, epoch), (&answer, &|| {}));
    assert_eq!(system.sent, [(RadioKind::Bluetooth, true)]);
}
