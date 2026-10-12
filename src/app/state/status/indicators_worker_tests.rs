//! The indicators worker against a stand-in consent store: the first pass
//! reads every capability, a change reads only its own, naming the apps
//! reads nothing again, a key that cannot be read is Unknown, and a worker
//! of a stale epoch writes nothing.

use super::indicators_worker::{ConsentSource, IndicatorsInput, IndicatorsLoop, run_loop, serve};
use crate::app::loop_worker::LoopInput;
use crate::app::status::{DeviceUse, StatusSection, newer_than, next_epoch, status_slot};
use crate::platform::{ConsentCapability, ConsentEntry};
use std::cell::Cell;
use std::sync::mpsc::channel;

/// Answers from a table and counts the reads per capability.
#[derive(Default)]
struct Store {
    microphone: Option<Vec<ConsentEntry>>,
    camera: Option<Vec<ConsentEntry>>,
    reads: [u32; 3],
}

impl ConsentSource for Store {
    fn read(&mut self, capability: ConsentCapability) -> Option<Vec<ConsentEntry>> {
        self.reads[capability.index()] += 1;
        match capability {
            ConsentCapability::Microphone => self.microphone.clone(),
            ConsentCapability::Camera => self.camera.clone(),
            ConsentCapability::Location => None,
        }
    }
}

fn recording(name: &str) -> Vec<ConsentEntry> {
    vec![ConsentEntry { name: name.to_owned(), last_start: 42, last_stop: 0 }]
}

#[test]
fn the_first_pass_reads_everything_and_a_change_reads_only_its_own_key() {
    let mut store = Store { microphone: Some(recording("C:#Chat#chat.exe")), camera: Some(Vec::new()), ..Store::default() };
    let mut state = IndicatorsLoop::default();
    let first = serve(&mut store, &mut state, Vec::new());
    assert_eq!(store.reads, [1, 1, 1]);
    assert_eq!(first.devices[0], DeviceUse::InUse { apps: 1, names: Vec::new() });
    assert_eq!(first.devices[1], DeviceUse::Idle);
    assert_eq!(first.devices[2], DeviceUse::Unknown, "a key that cannot be read");
    store.camera = Some(recording("Contoso.Camera_8wekyb3d8bbwe"));
    let changed = serve(&mut store, &mut state, vec![IndicatorsInput::Changed([false, true, false], [false; 3])]);
    assert_eq!(store.reads, [1, 2, 1]);
    assert_eq!(changed.devices[1], DeviceUse::InUse { apps: 1, names: Vec::new() });
    store.microphone = None;
    let stale = serve(&mut store, &mut state, Vec::new());
    assert_eq!(stale.devices[0], first.devices[0], "nothing read again, nothing changed");
}

#[test]
fn naming_the_apps_reads_nothing_again() {
    let mut store = Store { microphone: Some(recording("C:#Chat#chat.exe")), ..Store::default() };
    let mut state = IndicatorsLoop::default();
    serve(&mut store, &mut state, Vec::new());
    let named = serve(&mut store, &mut state, vec![IndicatorsInput::Names(true)]);
    assert_eq!(store.reads, [1, 1, 1]);
    let DeviceUse::InUse { names, .. } = &named.devices[0] else {
        panic!("in use");
    };
    assert_eq!(names.iter().map(|name| name.as_str()).collect::<Vec<_>>(), ["chat"]);
    let unnamed = serve(&mut store, &mut state, vec![IndicatorsInput::Names(false)]);
    assert_eq!(unnamed.devices[0], DeviceUse::InUse { apps: 1, names: Vec::new() });
}

#[test]
fn the_loop_publishes_whole_states_and_wakes_only_on_a_change() {
    let slot = status_slot();
    let epoch = next_epoch(&slot, StatusSection::Indicators);
    let (sender, receiver) = channel();
    sender.send(LoopInput::Work(IndicatorsInput::Changed([true, false, false], [false; 3]))).unwrap();
    sender.send(LoopInput::Work(IndicatorsInput::Changed([false, false, true], [false; 3]))).unwrap();
    sender.send(LoopInput::Stop).unwrap();
    let mut store = Store { microphone: Some(recording("x")), ..Store::default() };
    let wakes = Cell::new(0);
    run_loop(&receiver, &mut store, (&slot, epoch), &|| wakes.set(wakes.get() + 1));
    assert_eq!(wakes.get(), 1, "one change, one wake");
    let seen = newer_than(&slot, 0).expect("published");
    assert_eq!(seen.indicators.devices[0], DeviceUse::InUse { apps: 1, names: Vec::new() });
}

#[test]
fn a_worker_let_go_writes_nothing_its_epoch_no_longer_owns() {
    let slot = status_slot();
    let old = next_epoch(&slot, StatusSection::Indicators);
    next_epoch(&slot, StatusSection::Indicators);
    let (sender, receiver) = channel();
    sender.send(LoopInput::Stop).unwrap();
    drop(sender);
    let mut store = Store { microphone: Some(recording("x")), ..Store::default() };
    let wakes = Cell::new(0);
    run_loop(&receiver, &mut store, (&slot, old), &|| wakes.set(wakes.get() + 1));
    assert_eq!(wakes.get(), 0);
    assert_eq!(newer_than(&slot, 0).map(|seen| seen.indicators.devices[0].clone()), None, "nothing landed");
}

#[test]
fn a_capability_the_watch_is_deaf_to_reads_as_unknown_until_it_hears_again() {
    let mut store = Store { microphone: Some(recording("x")), ..Store::default() };
    let mut state = IndicatorsLoop::default();
    serve(&mut store, &mut state, Vec::new());
    let deaf = serve(&mut store, &mut state, vec![IndicatorsInput::Changed([true, false, false], [true, false, false])]);
    assert_eq!(deaf.devices[0], DeviceUse::Unknown, "never a stale in-use or a silent idle");
    let back = serve(&mut store, &mut state, vec![IndicatorsInput::Changed([true, false, false], [false; 3])]);
    assert_eq!(back.devices[0], DeviceUse::InUse { apps: 1, names: Vec::new() });
}
