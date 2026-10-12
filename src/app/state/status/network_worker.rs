//! The network worker: Windows' network list and the radios on their own
//! thread in the multithreaded apartment, apart from the sound and media
//! workers so a slow radio never holds a volume change behind it. Its loop
//! parks until a command or a nudge arrives, sends the radio changes (never
//! waiting for Windows' answer, which comes back on its channel), reads the
//! network and the radios again and puts the whole state in the status slot,
//! waking the UI thread only when it changed. A refusal is counted, so it
//! reaches the UI as a whole value. The network's name is read only while
//! the person wants it shown, and never leaves the snapshot. What it talks
//! to is a trait, so the loop is tested against a stand-in and never touches
//! a real radio.

// -- Std Imports --
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender};

// -- Crate Imports --
use super::super::AppState;
use super::connectivity::WindowsNetwork;
use crate::app::loop_worker::{LoopInput, LoopWorker, serve_batches};
use crate::app::status::{
    NetworkState, StatusSection, StatusSlot, network_shown, next_epoch, publish_network, radio_kind, radio_shown,
};
use crate::error::Error;
use crate::platform::{NetworkReading, RadioAnswer, RadioKind, RadioReading, SystemEvent};
use crate::ui::RadioName;

/// What arrives on the network worker's channel.
pub(in crate::app) enum NetworkInput {
    Command(NetworkCommand),
    /// The network list or a radio changed.
    Changed,
    /// Windows answered a radio's change: whether it allowed it.
    Answered(RadioName, bool),
}

/// What the UI asks of the network worker.
pub(in crate::app) enum NetworkCommand {
    /// Turn a radio on or off.
    SetRadio(RadioName, bool),
    /// Read the network's name, or stop reading it.
    Name(bool),
    /// List the radios again, for an adapter plugged in since.
    Refresh,
    /// Turn Bluetooth back on, and say on the sender whether Windows allowed
    /// it.
    RestoreBluetooth(Sender<bool>),
}

/// The network worker.
pub(in crate::app) type NetworkWorker = LoopWorker<NetworkInput>;

/// What the loop needs of the network list and the radios.
pub(super) trait NetworkSystem {
    /// Open what is not open yet.
    fn open(&mut self);
    /// The network now, `None` when the network list is not there or did
    /// not answer.
    fn read_network(&mut self, with_name: bool) -> Option<NetworkReading>;
    /// The radios now, `None` before they could be listed.
    fn read_radios(&self) -> Option<Vec<RadioReading>>;
    fn radios_settable(&self) -> bool;
    fn refresh_radios(&mut self);
    /// Send a radio's change. Returns whether it was sent; `answer` hears
    /// Windows' verdict once it comes.
    fn set_radio(&mut self, kind: RadioKind, on: bool, answer: RadioAnswer) -> bool;
}

/// What the loop keeps between batches.
#[derive(Default)]
pub(super) struct NetworkLoop {
    with_name: bool,
    refusals: [u32; 2],
}

/// Serve one batch: open what is not open, send the commands, count the
/// refusals heard, read, and return the state now. `answer` makes the
/// answer a radio's change reports back through.
pub(super) fn serve(
    system: &mut dyn NetworkSystem,
    state: &mut NetworkLoop,
    inputs: Vec<NetworkInput>,
    answer: &dyn Fn(RadioName) -> RadioAnswer,
) -> NetworkState {
    system.open();
    for input in inputs {
        match input {
            NetworkInput::Command(NetworkCommand::Name(on)) => state.with_name = on,
            NetworkInput::Command(NetworkCommand::Refresh) => system.refresh_radios(),
            NetworkInput::Command(NetworkCommand::SetRadio(name, on)) => {
                if !system.set_radio(radio_kind(name), on, answer(name)) {
                    state.refusals[name.index()] += 1;
                }
            }
            NetworkInput::Command(NetworkCommand::RestoreBluetooth(reply)) => {
                let told = reply.clone();
                let sent = system.set_radio(RadioKind::Bluetooth, true, Box::new(move |allowed| {
                    let _ = told.send(allowed);
                }));
                if !sent {
                    let _ = reply.send(false);
                }
            }
            NetworkInput::Answered(name, false) => state.refusals[name.index()] += 1,
            NetworkInput::Answered(_, true) | NetworkInput::Changed => {}
        }
    }
    NetworkState {
        network: network_shown(system.read_network(state.with_name).as_ref()),
        radios: system.read_radios().map(|radios| radios.into_iter().map(radio_shown).collect()),
        radios_settable: system.radios_settable(),
        refusals: state.refusals,
    }
}

impl AppState {
    /// Start the network worker, unless it runs already; it reads the
    /// network's name when `with_name` says.
    pub(in crate::app::state) fn ensure_network_worker(&mut self, with_name: bool) -> Result<(), Error> {
        if self.workers.network.is_some() {
            return Ok(());
        }
        let slot = Arc::clone(&self.status.slot);
        let epoch = next_epoch(&slot, StatusSection::Network);
        let poster = self.host.handle().worker_poster();
        let worker = LoopWorker::spawn("network", move |receiver, callbacks| {
            let changed = callbacks.clone();
            let mut system = WindowsNetwork::new(Arc::new(move || {
                let _ = changed.send(LoopInput::Work(NetworkInput::Changed));
            }));
            let answer = move |name: RadioName| -> RadioAnswer {
                let answers = callbacks.clone();
                Box::new(move |allowed| {
                    let _ = answers.send(LoopInput::Work(NetworkInput::Answered(name, allowed)));
                })
            };
            let notify = move || {
                let _ = poster.post_signal(SystemEvent::StatusChanged);
            };
            run_loop(&receiver, &mut system, (&slot, epoch), (&answer, &notify));
        })
        .map_err(crate::app::Error::from)?;
        worker.send(NetworkInput::Command(NetworkCommand::Name(with_name)));
        self.workers.network = Some(worker);
        Ok(())
    }
}

/// The worker's loop, until it is stopped: the first pass opens and reads
/// with nothing waiting, and what came with the stop is still sent.
pub(super) fn run_loop(
    receiver: &Receiver<LoopInput<NetworkInput>>,
    system: &mut dyn NetworkSystem,
    (slot, epoch): (&StatusSlot, u64),
    (answer, notify): (&dyn Fn(RadioName) -> RadioAnswer, &dyn Fn()),
) {
    let mut state = NetworkLoop::default();
    serve_batches(receiver, |batch| {
        let network = serve(system, &mut state, batch.inputs, answer);
        if publish_network(slot, epoch, network) {
            notify();
        }
        None
    });
}
