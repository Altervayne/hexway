//! The indicators worker: the consent store read on a thread of its own,
//! while a bar shows the status cluster, where Hexway's indicators close the
//! tray group. Its watch arms each capability's key again before the worker
//! reads it and settles a burst before it nudges, so a write during a read
//! is never lost; the worker reads only what changed, and puts the whole
//! state in the status slot, waking the UI through `StatusChanged` only when
//! it changed: a privacy signal never rides on a posted value a nested pump
//! could drop. A key it cannot read is Unknown. Apps are named only while
//! the person asks, from what was read, and never leave the snapshot.

// -- Std Imports --
use std::sync::Arc;
use std::sync::mpsc::Receiver;

// -- Crate Imports --
use super::super::AppState;
use crate::app::loop_worker::{LoopInput, LoopWorker, serve_batches};
use crate::app::status::{IndicatorsState, StatusSection, StatusSlot, device_use, next_epoch, publish_indicators};
use crate::error::Error;
use crate::platform::{ConsentCapability, ConsentEntry, ConsentWatch, SystemEvent, read_consent};

/// What arrives on the indicators worker's channel.
pub(in crate::app) enum IndicatorsInput {
    /// The keys of the capabilities first named changed, and the watch is
    /// deaf to the second named, in `ConsentCapability::index` order.
    Changed([bool; 3], [bool; 3]),
    /// Name the apps, or stop naming them.
    Names(bool),
}

/// The indicators worker.
pub(in crate::app) type IndicatorsWorker = LoopWorker<IndicatorsInput>;

/// What the loop reads a capability's entries from.
pub(super) trait ConsentSource {
    fn read(&mut self, capability: ConsentCapability) -> Option<Vec<ConsentEntry>>;
}

/// The consent store itself.
struct ConsentStore;

impl ConsentSource for ConsentStore {
    fn read(&mut self, capability: ConsentCapability) -> Option<Vec<ConsentEntry>> {
        read_consent(capability)
    }
}

/// What the loop keeps between batches: each capability's last reading,
/// which the watch is deaf to, and whether to name the apps.
#[derive(Default)]
pub(super) struct IndicatorsLoop {
    readings: [Option<Vec<ConsentEntry>>; 3],
    deaf: [bool; 3],
    with_names: bool,
    read_once: bool,
}

/// Serve one batch: read the capabilities that changed (all of them the
/// first time), take the naming asked for, and return the state now. A
/// capability the watch is deaf to is Unknown, whatever it last read.
pub(super) fn serve(source: &mut dyn ConsentSource, state: &mut IndicatorsLoop, inputs: Vec<IndicatorsInput>) -> IndicatorsState {
    let mut changed = [!state.read_once; 3];
    for input in inputs {
        match input {
            IndicatorsInput::Changed(keys, deaf) => {
                for (seen, key) in changed.iter_mut().zip(keys) {
                    *seen |= key;
                }
                state.deaf = deaf;
            }
            IndicatorsInput::Names(on) => state.with_names = on,
        }
    }
    state.read_once = true;
    for capability in ConsentCapability::ALL {
        if changed[capability.index()] {
            state.readings[capability.index()] = source.read(capability);
        }
    }
    let with_names = state.with_names;
    let reading = |index: usize| state.readings[index].as_deref().filter(|_| !state.deaf[index]);
    IndicatorsState { devices: std::array::from_fn(|index| device_use(reading(index), with_names)) }
}

/// The worker's loop, until it is stopped.
pub(super) fn run_loop(
    receiver: &Receiver<LoopInput<IndicatorsInput>>,
    source: &mut dyn ConsentSource,
    (slot, epoch): (&StatusSlot, u64),
    notify: &dyn Fn(),
) {
    let mut state = IndicatorsLoop::default();
    serve_batches(receiver, |batch| {
        let indicators = serve(source, &mut state, batch.inputs);
        if publish_indicators(slot, epoch, indicators) {
            notify();
        }
        None
    });
}

impl AppState {
    /// Start the indicators worker, unless it runs already; it names the
    /// apps when `with_names` says.
    pub(in crate::app::state) fn ensure_indicators_worker(&mut self, with_names: bool) -> Result<(), Error> {
        if let Some(worker) = &self.workers.indicators {
            worker.send(IndicatorsInput::Names(with_names));
            return Ok(());
        }
        let slot = Arc::clone(&self.status.slot);
        let epoch = next_epoch(&slot, StatusSection::Indicators);
        let poster = self.host.handle().worker_poster();
        let worker = LoopWorker::spawn("indicators", move |receiver, callbacks| {
            let watch = ConsentWatch::spawn(move |changed, deaf| {
                let _ = callbacks.send(LoopInput::Work(IndicatorsInput::Changed(changed, deaf)));
            });
            if let Err(error) = &watch {
                eprintln!("hexway: the privacy indicators follow no change ({error})");
            }
            let notify = move || {
                let _ = poster.post_signal(SystemEvent::StatusChanged);
            };
            run_loop(&receiver, &mut ConsentStore, (&slot, epoch), &notify);
            drop(watch);
        })
        .map_err(crate::app::Error::from)?;
        worker.send(IndicatorsInput::Names(with_names));
        self.workers.indicators = Some(worker);
        Ok(())
    }

    /// Start the indicators worker when `wanted`, or let it go: its section
    /// reads as Unknown and nothing it still writes lands.
    pub(super) fn follow_indicators_worker(&mut self, wanted: bool) {
        if wanted {
            let with_names = self.settings.effective.quick_settings.indicator_apps;
            if let Err(error) = self.ensure_indicators_worker(with_names) {
                eprintln!("hexway: the privacy indicators are unavailable: {error}");
            }
        } else if let Some(worker) = self.workers.indicators.take() {
            worker.release();
            next_epoch(&self.status.slot, StatusSection::Indicators);
        }
    }
}
